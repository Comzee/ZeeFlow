// SPDX-License-Identifier: MIT
//! STUDY: what a one-bit modulator does with the images an interpolator leaves behind.
//! Feeds a STAND-IN modulator from interpolators of rising quality: samples held, lines between samples, more running sums,
//! and this crate's own steps. Results: docs/dsp/dsd-oversampling-notes.md "What a modulator does with images".
//!   cargo run --release --example images -- RATE_INDEX      (0 = DSD64 .. 5 = DSD2048)

use dsp_api::{Fir, Phase, Resampler};
use dsp_convolver::{Options, Plan, Timing};
use dsp_dsd_rate::{Method, steps};
use rustfft::{FftPlanner, num_complex::Complex64};
use std::f64::consts::{PI, TAU};

/// Repeatable noise in -1 ..= 1.
// SOURCE: common | 64-bit linear congruential generator, Knuth's multiplier
fn noise(n: usize, seed: u64) -> impl Iterator<Item = f64> {
    let mut x = seed;
    (0..n).map(move |_| {
        x = x.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (x >> 11) as f64 / (1u64 << 52) as f64 - 1.0
    })
}

/// One channel, delay left in.
fn run(chain: &[Fir]) -> Box<dyn Resampler> {
    let options = Options { timing: Timing::Whole, ..Options::default() };
    Box::new(Plan::new(&chain.iter().collect::<Vec<_>>(), &options).expect("sound filters").channel())
}

/// STAND-IN one-bit modulator: error feedback, so that the music passes with gain one at every frequency.
/// Noise transfer: Butterworth high-pass, all zeros at DC, as a chain of sections `1 + (b1 z^-1 + b2 z^-2) / (1 + a1 z^-1 + a2 z^-2)`.
// SOURCE: public | the error-feedback form with monic second-order sections: docs/research/dsp/07-delta-sigma-dsd/theory-linear-model-and-sqnr.md section 1, structures-and-ntf-design.md section 1; Butterworth poles through the bilinear transform are textbook knowledge
struct Modulator {
    /// zeros b1, b2, poles a1, a2, and the two states of each section
    sections: Vec<[f64; 6]>,
}

impl Modulator {
    fn new(order: usize, corner: f64) -> Self {
        let w = (PI * corner).tan();
        let pole = |k: usize| {
            let s = Complex64::from_polar(1.0, PI * (2 * k + order + 1) as f64 / (2 * order) as f64);
            let p = Complex64::new(w, 0.0) / s;
            (Complex64::new(1.0, 0.0) + p) / (Complex64::new(1.0, 0.0) - p)
        };
        let mut sections: Vec<_> = (0..order / 2).map(|k| pole(k)).map(|z| [-2.0, 1.0, -2.0 * z.re, z.norm_sqr(), 0.0, 0.0]).collect();
        if order % 2 == 1 {
            sections.push([-1.0, 0.0, -pole(order / 2).re, 0.0, 0.0, 0.0]);
        }
        Self { sections }
    }

    fn peak_gain(&self) -> f64 {
        self.sections.iter().map(|[b1, b2, a1, a2, ..]| (1.0 - b1 + b2) / (1.0 - a1 + a2)).product()
    }

    /// The loop whose noise transfer peaks at `gain`.
    fn with_peak_gain(order: usize, gain: f64) -> (Self, f64) {
        let (mut lo, mut hi) = (1e-4, 0.3);
        for _ in 0..60 {
            let mid = 0.5 * (lo + hi);
            if Self::new(order, mid).peak_gain() < gain { lo = mid } else { hi = mid }
        }
        (Self::new(order, lo), lo)
    }

    /// Returns the bits as +-1, or `None` when the loop ran away.
    fn run(&mut self, x: &[f64], dither: f64) -> Option<Vec<f64>> {
        let d = noise(x.len(), 99);
        let mut out = Vec::with_capacity(x.len());
        for (x, d) in x.iter().zip(d) {
            let u = x + self.sections.iter().map(|s| s[4]).sum::<f64>();
            if u.abs() > 50.0 {
                return None;
            }
            let v = if u + dither * d >= 0.0 { 1.0 } else { -1.0 };
            let mut e = v - u;
            for s in &mut self.sections {
                let y = e + s[4];
                s[4] = s[5] + s[0] * e - s[2] * y;
                s[5] = s[1] * e - s[3] * y;
                e = y;
            }
            out.push(v);
        }
        Some(out)
    }
}

/// `order` plain running sums: 1 holds the samples, 2 draws lines between them.
fn plain(up: u32, order: usize) -> Fir {
    let mut taps = vec![1.0];
    for _ in 0..order {
        let mut next = vec![0.0; taps.len() + up as usize - 1];
        for (i, t) in taps.iter().enumerate() {
            (0..up as usize).for_each(|j| next[i + j] += t / up as f64);
        }
        taps = next;
    }
    taps.iter_mut().for_each(|t| *t *= up as f64);
    Fir { name: "plain", up, down: 1, centre: (taps.len() - 1) as f64 / 2.0, taps, phase: Phase::Linear }
}

/// Power spectrum, scaled so that a sine of amplitude `a` sums to `a^2 / 2` over its few bins.
// SOURCE: common | Kaiser window (beta 30, side lobes under -290 dB)
fn spectrum(x: &[f64], fft: &mut FftPlanner<f64>) -> Vec<f64> {
    let n = x.len();
    let i0 = |x: f64| (1..100).fold((1.0, 1.0), |(s, t), k| { let t: f64 = t * (0.5 * x / k as f64).powi(2); (s + t, t) }).0;
    let w: Vec<f64> = (0..n).map(|i| i0(30.0 * (1.0 - (2.0 * (i as f64 + 0.5) / n as f64 - 1.0).powi(2)).sqrt())).collect();
    let energy = w.iter().map(|w| w * w).sum::<f64>();
    let mut b: Vec<Complex64> = x.iter().zip(&w).map(|(x, w)| Complex64::new(x * w, 0.0)).collect();
    fft.plan_fft_forward(n).process(&mut b);
    b[..n / 2].iter().map(|c| 2.0 * c.norm_sqr() / (energy * n as f64)).collect()
}

const FROM: u32 = 705_600;

fn main() {
    let k: u32 = std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or(2);
    let dsd = 2_822_400u32 << k;
    let up = dsd / FROM;
    let n = 1 << (20 + k.min(1));
    let bin = dsd as f64 / n as f64;
    let mut fft = FftPlanner::new();
    let db = |p: f64| 10.0 * (p / 0.125).max(1e-40).log10(); // 0 dB = a sine at 50 % modulation, the 0 dB of SACD
    let ours = |m: Method| steps(m, 44_100, FROM, dsd).expect("every rate is reached");
    let kinds = [
        ("hold", vec![plain(up, 1)]),
        ("lines", vec![plain(up, 2)]),
        ("3 sums", vec![plain(up, 3)]),
        ("5 sums", vec![plain(up, 5)]),
        ("7 sums", vec![plain(up, 7)]),
        ("spread-comb", ours(Method::SpreadComb)),
        ("polynomial", ours(Method::Polynomial)),
    ];
    // Tones on exact bins.
    let on_bin = |hz: f64| (hz / bin).round() * bin;
    let tone = |hz: f64, a: f64, len: usize| -> Vec<f64> { (0..len).map(|i| a * (TAU * on_bin(hz) / FROM as f64 * i as f64).sin()).collect() };
    let settle = 64 * up as usize;
    let len = (n + settle) / up as usize + 64;

    for (order, fixed) in [(5usize, None), (7, Some(200_000.0f64))] {
        let build = || match fixed {
            None => Modulator::with_peak_gain(order, 1.4),
            Some(hz) => (Modulator::new(order, hz / dsd as f64), hz / dsd as f64),
        };
        let (m, corner) = build();
        if m.peak_gain() > 1.45 { continue; }
        println!("\nDSD{} from 705.6 kHz (x{up}); loop of order {order}, corner {:.0} kHz, peak noise gain {:.2}. dB re a sine at 50 %.", 64 << k, corner * dsd as f64 / 1e3, m.peak_gain());
        println!("  step         music-band noise            image near 705.6 kHz    loop's own noise   all images   highest stable");
        println!("               19k 0 dB  19k -60 dB  twin   going in  coming out  there (44 kHz)     in the DSD   19 kHz sine");
        for (name, chain) in &kinds {
            let drive = |x: &[f64], len: usize| {
                let mut y = Vec::new();
                run(chain).process(x, &mut y);
                y.drain(..settle);
                y.truncate(len);
                y
            };
            let range = |s: &[f64], lo: f64, hi: f64, skip: &[f64]| -> f64 {
                let near = |i: usize, f: f64| (i as f64 - f / bin).abs() <= 14.0;
                (((lo / bin).ceil() as usize).max(14)..=((hi / bin) as usize).min(s.len() - 1)).filter(|&i| !skip.iter().any(|&f| near(i, f))).map(|i| s[i]).sum()
            };
            let line = |s: &[f64], f: f64| -> f64 { let c = (f / bin).round() as usize; s[c - 14.min(c)..(c + 15).min(s.len())].iter().sum() };
            let f1 = on_bin(19_000.0);
            let mut noise = vec![];
            let mut row = String::new();
            for (tones, skip) in [(vec![(19_000.0, 0.5)], vec![f1]), (vec![(19_000.0, 0.0005)], vec![f1]), (vec![(18_500.0, 0.25), (19_500.0, 0.25)], vec![on_bin(18_500.0), on_bin(19_500.0)])] {
                let mut x = vec![0.0; len];
                for (hz, a) in &tones {
                    x.iter_mut().zip(tone(*hz, *a, len)).for_each(|(x, t)| *x += t);
                }
                let u = drive(&x, n);
                let Some(v) = build().0.run(&u, 0.1) else { noise.push(f64::NAN); continue };
                let (sv, su) = (spectrum(&v, &mut fft), spectrum(&u, &mut fft));
                noise.push(db(range(&sv, 0.0, 20_000.0, &skip)));
                if row.is_empty() {
                    let (lo, hi) = (FROM as f64 - f1, FROM as f64 + f1);
                    let there = range(&sv, FROM as f64 - 22_050.0, FROM as f64 + 22_050.0, &[lo, hi]);
                    let mut all = 0.0;
                    for j in 1..=up / 2 {
                        for f in [j as f64 * FROM as f64 - f1, j as f64 * FROM as f64 + f1] {
                            if f < dsd as f64 / 2.0 { all += line(&su, f) }
                        }
                    }
                    row = format!("{:9.1} {:9.1}   {:12.1}   {:14.1}", db(line(&su, lo)), db(line(&sv, lo)), db(there), db(all));
                }
            }
            // The slope of the ramp is small: 0.1 per 2^20 samples; the figure is the amplitude just before the loop runs away.
            let ramp_len = 5 << 20;
            let mut most = 0.0;
            {
                let xs: Vec<f64> = (0..ramp_len / up as usize).map(|i| {
                    let a = 0.4 + 0.5 * i as f64 / (ramp_len / up as usize) as f64;
                    a * (TAU * 19_000.0 / FROM as f64 * i as f64).sin()
                }).collect();
                let mut y = Vec::new();
                run(chain).process(&xs, &mut y);
                let mut m = build().0;
                for (i, block) in y.chunks(1 << 14).enumerate() {
                    if m.run(block, 0.1).is_none() { break }
                    most = 0.4 + 0.5 * ((i + 1) << 14) as f64 / ramp_len as f64;
                }
            }
            println!("  {name:11} {:8.1} {:10.1} {:7.1}  {row}   {most:9.2}", noise[0], noise[1], noise[2]);
        }
    }
}
