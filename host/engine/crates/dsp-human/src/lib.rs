// SPDX-License-Identifier: MIT
//! `human` and `human-hires`: a gentle edge, short ringing, straight phase to 19 kHz. `human-r26` and `human-r26-hires`: the same with
//! the treble back that one DAC loses. What they are good for, what they cost and how they were found: docs/dsp/human.md.

mod tables;

use dsp_api::{About, Cost, Fir, FirDesign, Group, Kind, Phase, Registry, Resampler};
use dsp_convolver::{Options, Plan};
use dsp_fir_tools::exact::{bessel_i0, cos_turn, ratio, sin_turn, sum};
use dsp_fir_tools::stages;
use std::{f64::consts::PI, sync::Arc};

/// The shape of the Kaiser window, as in design/edge.py.
const BETA: f64 = 36.0;

/// Where the output stage of the Gustard R26 has lost 3 dB, taken as one pole, in Hz. **For another DAC, put its own in here.**
// SOURCE: public | read from L7Audiolab's noise graph of the R26, docs/research/dsp/08-dac-architecture/gustard-r26-evidence.md
pub const R26_HZ: f64 = 91_600.0;

struct Edge {
    /// The window on each side of a sound.
    half_ms: f64,
    /// The steps lie evenly from the first to the last.
    first_khz: f64,
    last_khz: f64,
    /// `a + ib` of each step: `a` rings alike on both sides, `b` with opposite signs. The `b` add up to nothing.
    shares: [(f64, f64); 88],
}

/// What a DAC loses towards 20 kHz: one pole, and the steps it holds between two samples at the rate that reaches it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Loss {
    pub pole_hz: f64,
    pub dac_hz: u32,
}

/// One edge for 44.1 and 48 kHz (`Cd`), one for everything from 88.2 kHz up (`Hires`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Human {
    Cd(Option<Loss>),
    Hires(Option<Loss>),
}

impl Human {
    /// Up only, and at least to twice the source's rate: what `human` lets through above half that rate needs the room.
    pub fn offers(self, source: u32, output: u32) -> bool {
        let (mine, loss) = match self {
            Self::Cd(loss) => (matches!(source, 44_100 | 48_000), loss),
            Self::Hires(loss) => (source >= 88_200, loss),
        };
        // Three taps follow a pole well enough from eight times a CD's rate on.
        mine && output / 2 >= source && output <= source.saturating_mul(1024) && loss.is_none_or(|_| output >= 352_800) && stages::offers(source, output)
    }

    fn make(self, source: u32, output: u32, channels: usize) -> Option<Vec<Box<dyn Resampler>>> {
        if !self.offers(source, output) || !(1..=8).contains(&channels) {
            return None;
        }
        // All stages in one plan and in short blocks, so that the host holds little music back.
        let chain = stages::stages(&self, source, output)?;
        let options = Options { max_block: Some(1024), ..Options::default() };
        let plan = Plan::new(&chain.iter().collect::<Vec<_>>(), &options).ok()?;
        Some((0..channels).map(|_| Box::new(plan.channel()) as Box<dyn Resampler>).collect())
    }
}

impl FirDesign for Human {
    fn name(&self) -> &'static str {
        match self {
            Self::Cd(None) => "human",
            Self::Hires(None) => "human-hires",
            Self::Cd(_) => "human-r26",
            Self::Hires(_) => "human-r26-hires",
        }
    }

    fn design(&self, source: u32, output: u32) -> Option<Fir> {
        let (edge, loss) = match (self, source) {
            (Self::Cd(loss), 44_100) => (&tables::CD, loss),
            (Self::Cd(loss), 48_000) => (&tables::DAT, loss),
            (Self::Hires(loss), 88_200..) => (&tables::HIRES, loss),
            _ => return None,
        };
        let (up, down) = ratio(source, output)?;
        if down != 1 || !(2..=1024).contains(&up) {
            return None;
        }
        let mut taps = shape(edge, up, output);
        if let Some(loss) = loss {
            taps = lift(&taps, output, *loss);
        }
        let centre = (taps.len() / 2) as f64;
        Some(Fir { name: self.name(), up, down, taps, centre, phase: Phase::Intermediate })
    }
}

/// The edge alone.
// SOURCE: own | design/edge.py. Every step is a sinc under one Kaiser window: a sine that is alike on both sides, a cosine that is not.
fn shape(edge: &Edge, up: u32, rate: u32) -> Vec<f64> {
    let centre = (edge.half_ms * rate as f64 / 1000.0).ceil() as usize;
    let apart = (edge.last_khz - edge.first_khz) / (edge.shares.len() - 1) as f64;
    let turns: Vec<f64> = (0..edge.shares.len()).map(|j| (edge.first_khz + apart * j as f64) * 1000.0 / rate as f64).collect();
    // As a fraction of 2^64, so that the angle of tap n is exact.
    let angles: Vec<u64> = turns.iter().map(|t| (t * 2f64.powi(64)) as u64).collect();
    let mut taps = vec![0.0; 2 * centre + 1];
    taps[centre] = bessel_i0(BETA) * sum(edge.shares.iter().zip(&turns).map(|((a, _), t)| 2.0 * a * t));
    for n in 1..=centre {
        let (mut even, mut odd) = (0.0, 0.0);
        for ((a, b), angle) in edge.shares.iter().zip(&angles) {
            let angle = angle.wrapping_mul(n as u64);
            even += a * sin_turn(angle);
            odd += b * (cos_turn(angle) - 1.0);
        }
        let place = n as f64 / centre as f64;
        let scale = bessel_i0(BETA * (1.0 - place * place).sqrt()) / (PI * n as f64);
        taps[centre + n] = scale * (even + odd);
        taps[centre - n] = scale * (even - odd);
    }
    let gain = up as f64 / sum(taps.iter().copied());
    taps.iter_mut().for_each(|t| *t *= gain);
    taps
}

/// Three more taps, alike on both sides: their gain is 1 + 2 e (1 - cos w), which is 1 + e w^2 where music is, and that undoes the loss.
fn lift(taps: &[f64], rate: u32, loss: Loss) -> Vec<f64> {
    let e = (rate as f64 / (2.0 * PI * loss.pole_hz)).powi(2) / 2.0 + (rate as f64 / loss.dac_hz as f64).powi(2) / 24.0;
    let tap = |i: usize| i.checked_sub(1).and_then(|i| taps.get(i)).copied().unwrap_or(0.0);
    (0..taps.len() + 2).map(|i| tap(i) + e * (2.0 * tap(i) - tap(i + 1) - if i > 0 { tap(i - 1) } else { 0.0 })).collect()
}

/// Two plain filters and two with the R26's loss given back.
pub fn register(registry: &mut Registry) {
    let texts = [
        (false, false, "Human", "From a CD: flat to 20 kHz, a gentle fall about 22.05, rings 0.25 ms before a click and 0.5 after it. Price: a mirror of the last 3 kHz passes above 22.05."),
        (true, false, "Human, hi-res", "From 88.2 kHz: one edge for every rate, falls from 25 kHz and is closed at 44.1. Rings 0.1 ms. Price: what lies above 25 kHz fades."),
        (false, true, "Human for the Gustard R26", "Human, with the 0.2 dB back that this DAC loses at 20 kHz. For no other DAC."),
        (true, true, "Human for the Gustard R26, hi-res", "Human for hi-res, with the 0.2 dB back that this DAC loses at 20 kHz. For no other DAC."),
    ];
    for (hires, r26, title, text) in texts {
        let filter = move |output: u32| {
            let loss = r26.then_some(Loss { pole_hz: R26_HZ, dac_hz: output });
            if hires { Human::Hires(loss) } else { Human::Cd(loss) }
        };
        let name = filter(705_600).name();
        registry.add_filter(name, Arc::new(move |source, output, channels| filter(output).make(source, output, channels)));
        let about = About::new(title, text, Cost::Low).group(Group::Gentle).measured_ns(if hires { 3.9 } else { 5.2 });
        let about = if hires { about.only_hires() } else { about.only_1x() };
        registry.describe(Kind::Filter, name, about.offers(move |source, output| filter(output).offers(source, output)));
    }
}
