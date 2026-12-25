// SPDX-License-Identifier: MIT
//! Two upsamplers with a flat passband and a short, asymmetric impulse response.
//! Only the edge bends the phase. What it is good for and how it was found: docs/dsp/taper.md.

mod tables;

use dsp_api::{About, Cost, Fir, FirDesign, Group, Kind, Phase, Registry, Resampler};
use dsp_convolver::{Channel, Options, Plan};
use dsp_fir_tools::{
    exact::{bessel_i0, cos_turn, ratio, sin_turn, sum},
    stages,
};
use std::{f64::consts::PI, sync::Arc};

#[derive(Clone, Copy)]
struct Edge {
    half: usize,
    first_khz: f64,
    last_khz: f64,
    weights: &'static [(f64, f64)],
}

/// The lowest rate sets the edge. At rates above 192 kHz scale the four-times design.
fn edge(low: u32) -> Option<(Edge, u32)> {
    use tables::*;
    Some(match low {
        44_100 => (RATE_44100, 44_100),
        48_000 => (RATE_48000, 48_000),
        88_200 => (RATE_88200, 88_200),
        96_000 => (RATE_96000, 96_000),
        176_400 | 352_800 | 705_600 => (RATE_176400, 176_400),
        192_000 | 384_000 | 768_000 => (RATE_192000, 192_000),
        _ => return None,
    })
}

/// Choose according to the file's rate. When going down to CD rate both use the CD edge.
#[derive(Clone, Copy, Debug)]
pub enum Taper {
    Cd,
    Hires,
}

impl Taper {
    fn accepts(self, source: u32, output: u32) -> bool {
        let base = matches!(source, 44_100 | 48_000);
        base == matches!(self, Self::Cd)
            && edge(source).is_some()
            && edge(source.min(output)).is_some()
    }

    /// The registry uses a short bridge for large or non-doubling ratios.
    pub fn offers(self, source: u32, output: u32) -> bool {
        // Bound the output a single input block can demand, even for a bad rate.
        self.accepts(source, output)
            && output <= source.saturating_mul(1024)
            && stages::offers(source, output)
    }

    fn make(self, source: u32, output: u32, channels: usize) -> Option<Vec<Box<dyn Resampler>>> {
        if !self.offers(source, output) || !(1..=8).contains(&channels) {
            return None;
        }
        let chain = stages::stages(&self, source, output)?;
        // One plan aligns the entire cascade and rounds the output length only once.
        // Limit input collection to keep the wait small even for a long CD filter.
        let options = Options { max_block: Some(1024), ..Options::default() };
        let plan = Plan::new(&chain.iter().collect::<Vec<_>>(), &options).ok()?;
        Some((0..channels).map(|_| Box::new(Input(plan.channel())) as Box<dyn Resampler>).collect())
    }
}

impl FirDesign for Taper {
    fn name(&self) -> &'static str {
        match self {
            Self::Cd => "taper-20",
            Self::Hires => "taper-hires",
        }
    }

    fn design(&self, source: u32, output: u32) -> Option<Fir> {
        let (up, down) = ratio(source, output)?;
        let (shape, rate) = edge(source.min(output))?;
        // The first stage when going down may start at an intermediate rate.
        let name = self.name();
        if up == down {
            return Some(Fir { name, up, down, taps: vec![1.0], centre: 0.0, phase: Phase::Linear });
        }
        let density = up.max(down);
        // Cap single dense tables. Registered conversions only need up to 16x here.
        if density > 1024 {
            return None;
        }
        let centre = shape.half * density as usize;
        let mut taps = vec![0.0; 2 * centre + 1];
        let freq = |j: usize| {
            let span = shape.last_khz - shape.first_khz;
            (shape.first_khz + span * j as f64 / (shape.weights.len() - 1) as f64) * 1000.0 / rate as f64
        };
        let turns: Vec<u64> = (0..shape.weights.len())
            .map(|j| (freq(j) / density as f64 * 2f64.powi(64)) as u64)
            .collect();

        // SOURCE: own | design/edge.py. Integrate each complex step and its
        // conjugate at negative frequency. The imaginary weights sum to zero.
        // The sine part is symmetric, the cosine difference antisymmetric.
        const BETA: f64 = 36.0;
        taps[centre] = bessel_i0(BETA) * sum(shape.weights.iter().enumerate().map(|(j, &(a, _))| 2.0 * a * freq(j)));
        for n in 1..=centre {
            let (mut even, mut odd) = (0., 0.);
            for (&(a, b), &turn) in shape.weights.iter().zip(&turns) {
                let angle = turn.wrapping_mul(n as u64);
                even += a * sin_turn(angle);
                odd += b * (cos_turn(angle) - 1.0);
            }
            let u = n as f64 / centre as f64;
            let scale = bessel_i0(BETA * (1.0 - u * u).sqrt()) * density as f64 / (PI * n as f64);
            taps[centre + n] = scale * (even + odd);
            taps[centre - n] = scale * (even - odd);
        }
        let gain = up as f64 / sum(taps.iter().copied());
        taps.iter_mut().for_each(|t| *t *= gain);
        Some(Fir { name, up, down, taps, centre: centre as f64, phase: Phase::Intermediate })
    }
}

// Preserve floating-point headroom for source processing and intersample peaks.
// Far outside PCM levels, replace the broken input before it can excite the FIR.
struct Input(Channel);

impl Resampler for Input {
    fn process(&mut self, input: &[f64], output: &mut Vec<f64>) {
        let mut clean = [0.; 1024];
        for piece in input.chunks(clean.len()) {
            for (dst, &x) in clean.iter_mut().zip(piece) {
                *dst = if x.abs() <= 16. { x } else { 0. };
            }
            self.0.process(&clean[..piece.len()], output);
        }
    }
    fn reset(&mut self) { self.0.reset(); }
    fn flush(&mut self, output: &mut Vec<f64>) { self.0.flush(output); }
    fn max_output(&self, n: usize) -> usize { self.0.max_output(n) }
    fn delay(&self) -> f64 { self.0.delay() }
}

/// Both are alternatives. Neither changes a default or a limiter setting.
pub fn register(registry: &mut Registry) {
    let cd = About::new("Taper, 20 kHz", "From a CD, ringing before a click 19 dB fainter than Clear's, after it 2 dB. From 48 kHz, 28 and 21 dB. Price: treble fades from 20.4 or 20.9 kHz.", Cost::Low)
        .group(Group::SharpEdge).only_1x().measured_ns(6.4);
    let hires = About::new("Taper, hi-res", "From 88.2 kHz: rings a quarter of a millisecond, waits 8 ms. Price: treble fades from 28 kHz (88.2) to 36 (192), and a step overshoots more after it.", Cost::Low)
        .group(Group::Gentle).only_hires().measured_ns(4.6);
    for (design, about) in [(Taper::Cd, cd), (Taper::Hires, hires)] {
        registry.add_filter(design.name(), Arc::new(move |s, o, c| design.make(s, o, c)));
        registry.describe(Kind::Filter, design.name(), about.offers(move |s, o| design.offers(s, o)));
    }
}
