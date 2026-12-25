// SPDX-License-Identifier: MIT
//! Music-like signals and ways to spoil them. Everything comes from a seed. Real music has rooms, vibrato, breath and masters that were limited
//! before; design/kinds.py makes richer ones.
#![allow(dead_code)]

use dsp_api::Process;
use dsp_rebuild_peaks::RebuildPeaks;
use std::f64::consts::PI;

/// SplitMix64. SOURCE: common | Steele, Lea & Flood 2014
pub struct Rng(pub u64);

impl Rng {
    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E3779B97F4A7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
        z ^ (z >> 31)
    }
    /// Even over -1 to 1.
    pub fn even(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 52) as f64 - 1.0
    }
    pub fn gauss(&mut self) -> f64 {
        let (u, v) = ((self.even() + 1.0) / 2.0 + 1e-300, (self.even() + 1.0) * PI);
        (-2.0 * u.ln()).sqrt() * v.cos()
    }
}

/// Notes that ring out over each other: one every `gap` seconds, `voices` at a time, partials that fall off with `dull`.
fn notes(rng: &mut Rng, rate: u32, n: usize, gap: f64, voices: usize, dull: f64, decay: f64, lowest: f64) -> Vec<f64> {
    let mut x = vec![0.0; n];
    let step = (gap * rate as f64) as usize;
    for start in (0..n).step_by(step) {
        for _ in 0..voices {
            let f0 = lowest * 2f64.powf(((rng.even() + 1.0) * 12.0).floor() / 12.0 * 1.5);
            let loud = 0.6 + 0.4 * rng.even();
            let phase = rng.even() * PI;
            for h in 1..40 {
                let f = f0 * h as f64;
                if f > 0.45 * rate as f64 || f > 16_000.0 { break }
                let (a, w) = (loud * (h as f64).powf(-dull), 2.0 * PI * f / rate as f64);
                let fall = (-decay * (1.0 + 0.1 * h as f64) / rate as f64).exp();
                let mut e = a;
                for (i, v) in x[start..].iter_mut().take(4 * step).enumerate() {
                    *v += e * (1.0 - (-(i as f64) / (0.004 * rate as f64)).exp()) * (w * i as f64 + phase * h as f64).sin();
                    e *= fall;
                }
            }
        }
    }
    x
}

/// Noise that rings out, `gap` seconds apart; `dark`: corner of its first-order fall in Hz.
fn hits(rng: &mut Rng, rate: u32, x: &mut [f64], gap: f64, level: f64, dark: f64) {
    let step = (gap * rate as f64) as usize;
    let g = 1.0 - (-2.0 * PI * dark / rate as f64).exp();
    for start in (step / 3..x.len()).step_by(step) {
        let (mut low, a) = (0.0, level * (0.7 + 0.3 * rng.even()));
        for (i, v) in x[start..].iter_mut().take(step).enumerate() {
            low += g * (rng.gauss() - low);
            *v += a * low / g.sqrt() * (-(i as f64) / (0.03 * rate as f64)).exp();
        }
    }
}

pub const KINDS: [&str; 8] = ["chords", "plucked", "bass", "speech", "drums", "rock", "strings", "electronic"];

/// Music with a largest sample of 1.
pub fn music(kind: &str, seed: u64, rate: u32, seconds: f64) -> Vec<f64> {
    let n = (seconds * rate as f64) as usize;
    let rng = &mut Rng(seed * 1000 + kind.len() as u64 * 7 + kind.as_bytes()[0] as u64);
    let mut x = match kind {
        "chords" => notes(rng, rate, n, 0.8, 4, 1.4, 1.5, 110.0),
        "plucked" => notes(rng, rate, n, 0.21, 1, 0.9, 5.0, 147.0),
        "bass" => notes(rng, rate, n, 0.3, 1, 1.8, 2.0, 41.0),
        "strings" => notes(rng, rate, n, 0.6, 5, 1.1, 0.5, 196.0),
        "electronic" => notes(rng, rate, n, 0.25, 2, 1.0, 4.0, 55.0),
        "rock" => notes(rng, rate, n, 0.4, 3, 0.8, 1.0, 82.0),
        "drums" => vec![0.0; n],
        // a train of pulses through three resonances that move, in syllables
        "speech" => {
            let (mut y, mut phase, mut s) = (vec![0.0; n], 0.0, [[0.0f64; 2]; 3]);
            for (i, v) in y.iter_mut().enumerate() {
                let t = i as f64 / rate as f64;
                phase += (120.0 + 25.0 * (2.0 * PI * 0.9 * t).sin()) / rate as f64;
                let mut e = 0.02 * rng.gauss();
                if phase >= 1.0 { (phase, e) = (phase - 1.0, e + (44_100.0 / rate as f64).recip().sqrt()) }
                let voice = (2.0 * PI * 1.7 * t).sin().max(0.0).powf(0.6);
                for (k, (f, w)) in [(500.0 + 250.0 * (2.0 * PI * 1.3 * t).sin(), 80.0), (1500.0 + 500.0 * (2.0 * PI * 0.8 * t).sin(), 120.0), (2600.0, 180.0)].into_iter().enumerate() {
                    let r = (-PI * w / rate as f64).exp();
                    let out = e * voice * [1.0, 0.5, 0.25][k] + 2.0 * r * (2.0 * PI * f / rate as f64).cos() * s[k][0] - r * r * s[k][1];
                    s[k] = [out, s[k][0]];
                    *v += out;
                }
            }
            y
        }
        _ => panic!("{kind}"),
    };
    let top = x.iter().fold(1e-9f64, |a, v| a.max(v.abs()));
    x.iter_mut().for_each(|v| *v /= top);
    match kind {
        "drums" => {
            for start in (0..n).step_by(rate as usize / 2) {
                for (i, v) in x[start..].iter_mut().take(rate as usize / 3).enumerate() {
                    let t = i as f64 / rate as f64;
                    *v += (2.0 * PI * (50.0 * t + 4.0 * (1.0 - (-t / 0.03).exp()))).sin() * (-t / 0.12).exp();
                }
            }
            hits(rng, rate, &mut x, 0.25, 0.35, 5000.0);
        }
        "rock" => hits(rng, rate, &mut x, 0.4, 0.4, 6000.0),
        "electronic" => hits(rng, rate, &mut x, 0.25, 0.25, 9000.0),
        _ => {}
    }
    x.iter_mut().for_each(|v| *v += 3e-5 * rng.gauss());
    let top = x.iter().fold(0.0f64, |a, v| a.max(v.abs()));
    x.iter_mut().for_each(|v| *v /= top);
    x
}

pub fn to_16_bit(x: &mut [f64]) {
    x.iter_mut().for_each(|v| *v = (*v * 32768.0).round() / 32768.0);
}

/// `x` made `over` dB too loud for a ceiling of 0.97: what was meant, and what a `how` of "hard" or "soft" (straight to 0.6, then round) left, in 16 bits.
pub fn spoil(x: &[f64], how: &str, over: f64) -> (Vec<f64>, Vec<f64>) {
    let g = 0.97 * 10f64.powf(over / 20.0);
    let t: Vec<f64> = x.iter().map(|v| v * g).collect();
    let mut y: Vec<f64> = t.iter().map(|v| match how {
        "hard" => v.clamp(-0.97, 0.97),
        "soft" => if v.abs() <= 0.6 { *v } else { (0.6 + 0.37 * ((v.abs() - 0.6) / 0.37).tanh()).copysign(*v) },
        _ => panic!("{how}"),
    }).collect();
    to_16_bit(&mut y);
    (t, y)
}

/// Runs a process over the data and takes its delay out again.
pub fn aligned(p: &mut dyn Process, x: &[f64]) -> Vec<f64> {
    let mut y = x.to_vec();
    y.resize(x.len() + p.delay(), 0.0);
    y.chunks_mut(1764).for_each(|b| p.process(b));
    y.split_off(p.delay())
}

pub fn rebuilt(rate: u32, x: &[f64]) -> Vec<f64> {
    aligned(&mut RebuildPeaks::new(rate), x)
}

/// Error where the file differs from the truth by more than 1 % of full scale, in dB of the truth there.
pub fn error(z: &[f64], t: &[f64], y: &[f64]) -> f64 {
    let (mut e, mut s) = (0.0, 1e-30);
    for i in 0..t.len() {
        if (y[i] - t[i]).abs() > 0.01 {
            e += (z[i] - t[i]).powi(2);
            s += t[i] * t[i];
        }
    }
    10.0 * (e / s + 1e-30).log10()
}

pub fn same(a: &[f64], b: &[f64]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(a, b)| a.to_bits() == b.to_bits())
}
