// SPDX-License-Identifier: MIT
//! Differences that are known to be audible, in steps down to the threshold: the check that belongs to every listening test. They
//! are done to the music as it comes from the file, so they take the same way through the chain as the music does.

use crate::{Ear, Heard};
use realfft::RealFftPlanner;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    /// Softer.
    Level,
    /// The treble cut off.
    LowPass,
    /// The noise of fewer bits.
    Noise,
}

impl Kind {
    pub const ALL: [Kind; 3] = [Kind::Level, Kind::LowPass, Kind::Noise];
    pub fn id(self) -> &'static str {
        match self {
            Kind::Level => "level",
            Kind::LowPass => "low-pass",
            Kind::Noise => "noise",
        }
    }
    pub fn of(id: &str) -> Option<Kind> {
        Kind::ALL.into_iter().find(|k| k.id() == id)
    }
    /// What there is to choose from, the plainest first: dB softer, Hz, bits.
    fn sizes(self) -> &'static [f64] {
        match self {
            Kind::Level => &[3.0, 2.0, 1.5, 1.0, 0.7, 0.5, 0.4, 0.3, 0.2],
            Kind::LowPass => &[4e3, 5e3, 6e3, 7e3, 8e3, 9e3, 10e3, 11e3, 12e3, 13e3, 14e3, 15e3, 16e3, 17e3, 18e3, 19e3],
            Kind::Noise => &[5.0, 6.0, 7.0, 8.0, 9.0, 10.0, 11.0, 12.0, 13.0, 14.0, 15.0, 16.0],
        }
    }
}

/// One known difference.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Step {
    pub kind: Kind,
    pub size: f64,
    /// What the model says of it on this passage, in dB over the threshold.
    pub over_db: f64,
}

/// Where the steps shall lie over the threshold, by the model: plain, middling, hard. For the level that is about 2, 0.7 and 0.3 dB.
// SOURCE: own | chosen: the first one nobody misses, the last one few hear
const AIMS_DB: [f64; 3] = [20.0, 11.0, 3.5];
/// With less than this the first step would be no fair start.
const PLAIN_DB: f64 = 14.0;

/// The model has ears of eighteen. A low-pass is no harder than this in its three steps, so that the first one is plain to anybody, and the last one
/// to those who hear 15 kHz still.
// SOURCE: common | the highest tone people hear falls by about 1 kHz every ten years, to 12 kHz or so at sixty
const LOW_PASS_MOST_HZ: [f64; 3] = [10e3, 13e3, 16e3];

/// The low-pass falls over this many Hz.
const FALL_HZ: f64 = 1000.0;

/// `samples` (interleaved, `channels`, of `bits` bits) with the difference made, as words of 32 bits. The same input gives the same output.
pub fn made(samples: &[i32], channels: usize, bits: u32, rate: u32, kind: Kind, size: f64) -> Vec<i32> {
    let up = 32 - bits.clamp(1, 32);
    let word = |x: f64| x.round().clamp(i32::MIN as f64, i32::MAX as f64) as i32;
    match kind {
        Kind::Level => {
            let gain = 10f64.powf(-size.abs() / 20.0);
            samples.iter().map(|s| word(((*s as i64) << up) as f64 * gain)).collect()
        }
        Kind::Noise => {
            let step = 2f64.powf(32.0 - size);
            let mut dice = Dice(0x9E37_79B9_7F4A_7C15);
            samples.iter().map(|s| word((((*s as i64) << up) as f64 / step + dice.throw() - dice.throw()).round() * step)).collect()
        }
        Kind::LowPass => {
            let mut out = vec![0; samples.len()];
            for c in 0..channels {
                let own: Vec<f64> = samples.iter().skip(c).step_by(channels).map(|s| ((*s as i64) << up) as f64).collect();
                let cut = low_pass(&own, rate, size);
                out.iter_mut().skip(c).step_by(channels).zip(cut).for_each(|(o, x)| *o = word(x));
            }
            out
        }
    }
}

/// Uniform in 0..1.
struct Dice(u64);
impl Dice {
    // SOURCE: public | xorshift64*, Vigna 2016
    fn throw(&mut self) -> f64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        (self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// A linear-phase low-pass without delay, 80 dB down from `hz` on; -6 dB half of [`FALL_HZ`] before it.
fn low_pass(x: &[f64], rate: u32, hz: f64) -> Vec<f64> {
    let half = (2.6 * rate as f64 / FALL_HZ).ceil() as usize;
    let cut = (hz - FALL_HZ / 2.0) / rate as f64;
    if cut >= 0.5 {
        return x.to_vec();
    }
    let taps: Vec<f64> = (0..=2 * half)
        .map(|i| {
            let t = i as f64 - half as f64;
            let sinc = if t == 0.0 { 2.0 * cut } else { (std::f64::consts::TAU * cut * t).sin() / (std::f64::consts::PI * t) };
            // SOURCE: common | the exact Blackman window
            let u = std::f64::consts::PI * (t / (half as f64 + 1.0));
            sinc * (7938.0 + 9240.0 * u.cos() + 1430.0 * (2.0 * u).cos()) / 18608.0
        })
        .collect();
    let sum: f64 = taps.iter().sum();
    // Overlap and add.
    let size = (8 * half).next_power_of_two();
    let block = size - 2 * half;
    let mut plan = RealFftPlanner::<f64>::new();
    let (forward, back) = (plan.plan_fft_forward(size), plan.plan_fft_inverse(size));
    let mut time = forward.make_input_vec();
    time[..taps.len()].iter_mut().zip(&taps).for_each(|(t, h)| *t = h / sum / size as f64);
    let mut filter = forward.make_output_vec();
    let _ = forward.process(&mut time, &mut filter);
    let mut out = vec![0.0; x.len() + 2 * half + size];
    let mut spectrum = forward.make_output_vec();
    for (i, part) in x.chunks(block).enumerate() {
        time.fill(0.0);
        time[..part.len()].copy_from_slice(part);
        let _ = forward.process(&mut time, &mut spectrum);
        spectrum.iter_mut().zip(&filter).for_each(|(s, f)| *s *= f);
        let _ = back.process(&mut spectrum, &mut time);
        out[i * block..].iter_mut().zip(&time).for_each(|(o, t)| *o += t);
    }
    out[half..half + x.len()].to_vec()
}

/// Which kind of check fits what A and B differ in: treble missing, a level, or noise.
pub fn like(heard: &Heard) -> Kind {
    if heard.level.db > heard.noise.db.max(heard.burst.db) - 12.0 && heard.level.db.is_finite() {
        if heard.level.hz > 9000.0 { Kind::LowPass } else { Kind::Level }
    } else {
        Kind::Noise
    }
}

/// Three steps of this kind on this passage, plain to hard. Where the kind cannot be made plain enough (there is no treble to cut off) they are
/// of level. `None`: the passage is too short or silent.
pub fn steps(ear: &Ear, samples: &[i32], channels: usize, bits: u32, rate: u32, kind: Kind) -> Option<[Step; 3]> {
    // Without its ends, where the low-pass sees the music break off.
    let end = rate as usize / 200 * 2;
    let stereo = |x: Vec<i32>| -> Vec<i32> {
        let x = if channels == 1 { x.into_iter().flat_map(|s| [s, s]).collect() } else { x };
        x.get(end..x.len().saturating_sub(end)).unwrap_or_default().to_vec()
    };
    let plain = stereo(made(samples, channels, bits, rate, Kind::Level, 0.0));
    let over = |i: usize| ear.compare(&plain, &stereo(made(samples, channels, bits, rate, kind, kind.sizes()[i])), 0.0).worst_db();
    // It falls from one size to the next: the place is found by halves.
    let sizes = kind.sizes();
    let mut known = vec![None; sizes.len()];
    let mut look = |i: usize| *known[i].get_or_insert_with(|| over(i));
    let mut from = 0;
    let mut picked = Vec::new();
    for (n, aim) in AIMS_DB.into_iter().enumerate() {
        let last = match kind {
            Kind::LowPass => sizes.iter().rposition(|hz| *hz <= LOW_PASS_MOST_HZ[n]).unwrap_or(n),
            _ => sizes.len() - (AIMS_DB.len() - n),
        };
        let (mut low, mut high) = (from, last);
        while low < high {
            let mid = (low + high).div_ceil(2);
            if look(mid) >= aim { low = mid } else { high = mid - 1 }
        }
        if low < last && (look(low + 1) - aim).abs() < (look(low) - aim).abs() {
            low += 1;
        }
        picked.push(Step { kind, size: sizes[low], over_db: look(low) });
        from = low + 1;
    }
    if picked[0].over_db >= PLAIN_DB {
        return picked.try_into().ok();
    }
    if kind == Kind::Level { None } else { steps(ear, samples, channels, bits, rate, Kind::Level) }
}
