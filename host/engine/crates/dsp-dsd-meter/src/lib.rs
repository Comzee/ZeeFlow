// SPDX-License-Identifier: MIT
//! Measures any one-bit modulator from outside: its bits against its input.
//!
//! The error is `bits - input / 2` (a sample of 1.0 is 50 % modulation), with the modulator's delay taken out. Noise, distortion, the part that repeats
//! and what a converter with uneven edges adds all come from that one signal. [`report`] prints a table for every modulator of a registry.

mod report;
pub mod signals;
pub mod spectrum;

pub use report::report;

use dsp_api::Modulator;
use rustfft::num_complex::Complex64;
use signals::*;
use spectrum::db;
pub use spectrum::{Spectrum, Transform};
use std::f64::consts::{PI, TAU};
use std::time::Instant;

/// Makes a fresh modulator, always the same one.
pub type Make<'a> = &'a dyn Fn() -> Box<dyn Modulator>;

/// Settling time before anything is measured, in samples.
const LEAD: usize = 1 << 16;

pub struct Meter {
    pub rate_hz: f64,
    /// Length of one transform, 0.13 to 0.25 seconds.
    pub n: usize,
}

/// A run: input, bits as +-1, and the delay between them.
pub struct Run {
    x: Vec<f64>,
    y: Vec<f64>,
    delay: usize,
}

impl Run {
    /// Edges per bit.
    pub fn edges(&self) -> f64 {
        self.y[LEAD..].windows(2).filter(|w| w[0] != w[1]).count() as f64 / (self.y.len() - LEAD - 1) as f64
    }
}

/// What a simple one-bit output stage does wrong. Times in seconds.
#[derive(Clone, Copy, Debug, Default)]
pub struct Fault {
    /// Every rising edge comes this much later than a falling one.
    pub late_rise: f64,
    /// Every edge comes at a random time around the right one, this far away on average (rms).
    pub jitter: f64,
    /// Time constants with which the output settles to the upper and to the lower level.
    pub settling: Option<(f64, f64)>,
}

impl Fault {
    /// The mean output voltage during each bit. An edge that comes late by a share `d` of a bit costs that share of the step.
    // SOURCE: common | the area of a late step, and of an exponential approach that starts where the last one ended
    pub fn apply(&self, bits: &[f64], rate_hz: f64) -> Vec<f64> {
        let mut rng = 1u64;
        let mut gauss = || {
            let mut uniform = || {
                rng = rng.wrapping_add(0x9e37_79b9_7f4a_7c15);
                let z = (rng ^ (rng >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
                let z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
                ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
            };
            (-2.0 * (1.0 - uniform()).ln()).sqrt() * (TAU * uniform()).cos()
        };
        let left = self.settling.map(|(up, down)| [up, down].map(|t| (t * rate_hz, (-1.0 / (t * rate_hz)).exp())));
        let (mut last, mut voltage) = (bits[0], bits[0]);
        bits.iter()
            .map(|&y| {
                let mut mean = y;
                if y != last {
                    let late = if y > last { self.late_rise } else { 0.0 } + if self.jitter > 0.0 { self.jitter * gauss() } else { 0.0 };
                    mean -= (y - last) * late * rate_hz;
                }
                if let Some(sides) = left {
                    let (tau, rest) = sides[(y < 0.0) as usize];
                    let step = y - voltage;
                    mean -= step * tau * (1.0 - rest);
                    voltage = y - step * rest;
                }
                last = y;
                mean
            })
            .collect()
    }
}

/// The bits a modulator makes of a signal, fed in blocks.
pub fn bits(m: &mut dyn Modulator, x: &[f64]) -> Vec<f64> {
    let mut out = vec![0u8; x.len() / 8];
    x.chunks(1 << 13).zip(out.chunks_mut(1 << 10)).for_each(|(x, y)| m.process(x, y));
    out.iter().flat_map(|b| (0..8).rev().map(move |i| if b >> i & 1 == 1 { 1.0 } else { -1.0 })).collect()
}

impl Meter {
    pub fn new(rate_hz: u32) -> Meter {
        Meter { rate_hz: rate_hz as f64, n: (rate_hz as usize / 8).next_power_of_two() }
    }

    fn input(&self, signal: Signal, samples: usize) -> Vec<f64> {
        (0..samples).map(|k| signal(k as f64 / self.rate_hz)).collect()
    }

    /// Bits by which the output is late, from the phase of two tones. Up to about 7,000.
    pub fn delay(&self, make: Make) -> usize {
        let (low, high) = (self.rate_hz / 8192.0, self.rate_hz * 3.0 / 2048.0);
        let x = self.input(&|t| 0.2 * (TAU * (low * t).fract()).sin() + 0.2 * (TAU * (high * t).fract()).sin(), 3 * LEAD);
        let y = bits(&mut *make(), &x);
        let (a, b) = (Transform::new(&x[LEAD..], self.rate_hz), Transform::new(&y[LEAD..], self.rate_hz));
        let lag = |hz: f64| (-(b.at(hz) / a.at(hz)).arg() / TAU).rem_euclid(1.0) * self.rate_hz / hz;
        let (period, coarse, fine) = (self.rate_hz / high, lag(low), lag(high));
        // a delay of zero may read as one whole period less a little
        let coarse = if coarse > 7500.0 { coarse - 8192.0 } else { coarse };
        (fine + ((coarse - fine) / period).round() * period).round().max(0.0) as usize
    }

    pub fn run(&self, make: Make, signal: Signal, delay: usize) -> Run {
        let x = self.input(signal, LEAD + self.n + delay.next_multiple_of(8));
        let y = bits(&mut *make(), &x);
        Run { x, y, delay }
    }

    fn residual(&self, r: &Run, extra: impl Fn(usize) -> f64) -> Transform {
        let e: Vec<f64> = (LEAD..LEAD + self.n).map(|k| r.y[k + r.delay] - 0.5 * r.x[k] + extra(k + r.delay)).collect();
        Transform::new(&e, self.rate_hz)
    }

    /// Spectrum of the error.
    pub fn error(&self, r: &Run) -> Spectrum {
        self.residual(r, |_| 0.0).powers()
    }

    /// The same behind a converter with a fault. The steady part of the fault is taken out: a constant voltage is no sound.
    pub fn error_behind(&self, r: &Run, fault: &Fault) -> Spectrum {
        let analogue = fault.apply(&r.y, self.rate_hz);
        let added = |k: usize| analogue[k] - r.y[k];
        let steady = (0..self.n).map(|i| added(LEAD + r.delay + i)).sum::<f64>() / self.n as f64;
        self.residual(r, |k| added(k) - steady).powers()
    }

    /// The audio-band error split into (all of it, the part that is the same in every run, the least such part this many runs can show), dB. `without`: tones to leave out,
    /// with 100 Hz to either side: a level that is off by a hair is an error too, but no distortion.
    /// `make` gets another number for each run and must give it another dither. The common part is the mean product of different runs.
    pub fn repeatable(&self, make: &dyn Fn(u64) -> Box<dyn Modulator>, signal: Signal, without: &[f64], delay: usize, runs: usize) -> (f64, f64, f64) {
        let (mut sum, mut each) = (Vec::<Complex64>::new(), 0.0);
        for seed in 0..runs as u64 {
            let t = self.residual(&self.run(&|| make(seed), signal, delay), |_| 0.0);
            let counts = |i: &usize| without.iter().all(|f| (*i as f64 * t.bin_hz - f).abs() > 100.0);
            let bins: Vec<Complex64> = ((20.0 / t.bin_hz).ceil() as usize..(20e3 / t.bin_hz) as usize).filter(counts).map(|i| t.bins[i]).collect();
            sum.resize(bins.len(), Complex64::ZERO);
            each += bins.iter().map(|b| b.norm_sqr()).sum::<f64>();
            sum.iter_mut().zip(&bins).for_each(|(s, b)| *s += b);
        }
        let n = runs as f64;
        let common = (sum.iter().map(|b| b.norm_sqr()).sum::<f64>() - each) / (n * (n - 1.0));
        (db(each / n), db(common.max(0.0)), db(each / n / ((sum.len() as f64).sqrt() * (n - 1.0))))
    }

    /// The highest line in the audio band above the noise next to it, the worst of eight steady inputs in and near silence: (dB, Hz, input).
    /// Bins of 40 to 60 Hz, 64 spectra averaged. Pure noise gives 1.2 to 1.9 dB (a test of this crate).
    pub fn idle_line(&self, make: Make) -> (f64, f64, f64) {
        const AVERAGES: usize = 64;
        let n = (self.rate_hz as usize / 60).next_power_of_two();
        let at = |offset: f64| {
            let y = bits(&mut *make(), &vec![offset; LEAD + n * AVERAGES]);
            let mut sum = Spectrum { bin_hz: self.rate_hz / n as f64, power: vec![0.0; n / 2] };
            for part in y[LEAD..].chunks_exact(n) {
                let part: Vec<f64> = part.iter().map(|v| v - 0.5 * offset).collect();
                sum.power.iter_mut().zip(Transform::new(&part, self.rate_hz).powers().power).for_each(|(s, p)| *s += p);
            }
            let (height, hz) = sum.highest_line(300.0, 20e3);
            (height, hz, offset)
        };
        [0.0, 1.0 / 32768.0, 1.0 / 4096.0, 1.0 / 1024.0, 1.0 / 256.0, 0.0137, 1.0 / 32.0, 0.1].map(at).into_iter().fold((f64::MIN, 0.0, 0.0), |a, b| if b.0 > a.0 { b } else { a })
    }

    /// The loudest peak, dBFS in steps of 0.5 up to +6, at which music, tones and a steady level keep the audio-band error within 10 dB of that at -6 dBFS.
    /// `None`: not even -3 dBFS, or the modulator does not work at -6 dBFS.
    pub fn highest_level(&self, make: Make, delay: usize) -> Option<f64> {
        // a twentieth of a second is enough, and 100 runs are many
        let short = Meter { rate_hz: self.rate_hz, n: (self.rate_hz as usize / 32).next_power_of_two() };
        let errors = |db: f64| -> [f64; 5] {
            let signals: [Signal; 5] = [&tone(997.0, db), &twin(19e3, 20e3, db), &tone(20.0, db), &programme(db), &dc(level(db))];
            signals.map(|s| short.error(&short.run(make, s, delay)).audio(&[997.0, 19e3, 20e3]))
        };
        let quiet = errors(-6.0);
        if quiet.iter().any(|e| *e > -60.0) {
            return None;
        }
        let holds = |db: &f64| errors(*db).iter().zip(&quiet).all(|(e, q)| *e < q + 10.0);
        (-6..=12).map(|step| step as f64 / 2.0).take_while(holds).last()
    }

    /// Runs `samples` of each hard signal at a peak of `peak` and counts [`Modulator::overloads`]: a steady level, sines of 997 Hz and 20 kHz, a square
    /// wave of 1 kHz, and random jumps from one extreme to the other.
    pub fn stress(&self, make: Make, peak: f64, samples: usize) -> [u64; 5] {
        let signals: [Signal; 5] = [&dc(1.0), &tone(997.0, 0.0), &tone(20e3, 0.0), &square(), &jumps()];
        signals.map(|signal| {
            let (mut m, mut x, mut out) = (make(), vec![0.0; 1 << 15], vec![0u8; 1 << 12]);
            for block in 0..samples >> 15 {
                for (i, x) in x.iter_mut().enumerate() {
                    let t = (block << 15 | i) as f64 / self.rate_hz;
                    // the first millisecond fades in
                    *x = peak * signal(t) * (t * 1e3).min(1.0);
                }
                m.process(&x, &mut out);
            }
            m.overloads()
        })
    }

    /// A millisecond of twice full scale on a quiet tone. The time in microseconds after it until the error up to about 50 kHz stays under three times the largest before, to 2.5.
    pub fn recovery(&self, make: Make, delay: usize) -> f64 {
        let start = 0.05;
        let clean = tone(997.0, -6.0);
        let burst = |t: f64| clean(t) + if (start..start + 0.001).contains(&t) { 2.0 } else { 0.0 };
        let y = bits(&mut *make(), &self.input(&burst, (0.09 * self.rate_hz) as usize / 8 * 8));
        // the mean error over 20 microseconds, softly weighted
        let w = (20e-6 * self.rate_hz) as usize;
        let taps: Vec<f64> = (0..w).map(|i| (PI * (i as f64 + 0.5) / w as f64).sin().powi(6)).collect();
        let total: f64 = taps.iter().sum();
        let error = |k: usize| (0..w).map(|i| taps[i] * (y[k + i + delay] - 0.5 * clean((k + i) as f64 / self.rate_hz))).sum::<f64>().abs() / total;
        let (from, end) = ((start * self.rate_hz) as usize, ((start + 0.001) * self.rate_hz).ceil() as usize);
        let before = (2..400).map(|i| error(from - i * w)).fold(0.0, f64::max);
        (0..1000).rev().find(|i| error(end + i * w / 8) > 3.0 * before).map_or(0.0, |i| (i + 1) as f64 * 2.5)
    }

    /// Nanoseconds per bit on this machine: the best of nine short runs on music.
    pub fn speed(&self, make: Make) -> f64 {
        let x = self.input(&programme(-3.0), 1 << 18);
        let (mut m, mut out) = (make(), vec![0u8; x.len() / 8]);
        let mut once = || {
            let t = Instant::now();
            x.chunks(4096).zip(out.chunks_mut(512)).for_each(|(x, y)| m.process(x, y));
            t.elapsed().as_nanos() as f64 / x.len() as f64
        };
        (0..9).map(|_| once()).fold(f64::MAX, f64::min)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// First-order loop with a delay: its noise rises by 6 dB per octave when the decision is dithered.
    struct First {
        owed: f64,
        rng: u64,
        late: std::collections::VecDeque<bool>,
    }
    fn random(state: &mut u64) -> f64 {
        *state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = *state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        (z ^ (z >> 31)) as i64 as f64 / (1u64 << 63) as f64
    }
    impl Modulator for First {
        fn process(&mut self, input: &[f64], output: &mut [u8]) {
            for (x, byte) in input.chunks_exact(8).zip(output) {
                *byte = 0;
                for x in x {
                    let v = 0.5 * x + self.owed;
                    let bit = v + random(&mut self.rng) >= 0.0;
                    self.owed = v - if bit { 1.0 } else { -1.0 };
                    self.late.push_back(bit);
                    *byte = *byte << 1 | self.late.pop_front().unwrap() as u8;
                }
            }
        }
        fn reset(&mut self) {}
        fn overloads(&self) -> u64 {
            0
        }
    }
    fn first(late: usize) -> Box<dyn Modulator> {
        Box::new(First { owed: 0.123, rng: 1, late: vec![false; late].into() })
    }

    #[test]
    fn a_delay_is_found_to_the_bit() {
        for rate in [2_822_400, 12_288_000] {
            for late in [0, 1, 64, 2047, 4096] {
                assert_eq!(Meter::new(rate).delay(&|| first(late)), late);
            }
        }
    }

    /// Known answers: with one rise per 8 bits a late rise is a steady error; equal settling only blurs.
    #[test]
    fn faults_cost_the_area_they_should() {
        let bits: Vec<f64> = (0..800).map(|k| if k % 8 < 4 { 1.0 } else { -1.0 }).collect();
        let mean = |f: Fault| f.apply(&bits, 1e6)[80..].iter().sum::<f64>() / 720.0;
        assert!((mean(Fault { late_rise: 1e-7, ..Default::default() }) + 2.0 * 0.1 / 8.0).abs() < 1e-12);
        assert!(mean(Fault { settling: Some((3e-7, 3e-7)), ..Default::default() }).abs() < 1e-3);
        // each half period loses (step) x (time constant)
        let uneven = mean(Fault { settling: Some((2e-7, 1e-7)), ..Default::default() });
        assert!((uneven + 2.0 * (0.2 - 0.1) / 8.0).abs() < 1e-6, "{uneven}");
    }

    /// The bits are a known signal plus a known error: a tone of -40 dBFS at 10 kHz that is not in the input.
    #[test]
    fn levels_are_right() {
        let m = Meter::new(2_822_400);
        let x = m.input(&tone(5e3, -6.0), LEAD + m.n);
        let wrong = m.input(&tone(10e3, -40.0), LEAD + m.n);
        let y = x.iter().zip(&wrong).map(|(x, w)| 0.5 * (x + w)).collect();
        let r = Run { x, y, delay: 0 };
        assert!((m.error(&r).audio(&[]) + 40.0).abs() < 0.001);
        assert!(m.error(&r).audio(&[10e3]) < -150.0);
    }

    /// First-order noise: the density follows `4 sin^2(pi f / rate)`, 6 dB per octave.
    #[test]
    fn a_first_order_loop_measures_as_one() {
        let m = Meter::new(2_822_400);
        let e = m.error(&m.run(&|| first(64), &programme(-3.0), 64));
        let slope = e.density(200e3) - e.density(50e3);
        assert!((slope - 12.0).abs() < 1.0, "{slope}");
    }

    #[test]
    fn pure_noise_has_no_idle_line() {
        struct Noise(u64);
        impl Modulator for Noise {
            fn process(&mut self, _: &[f64], output: &mut [u8]) {
                output.iter_mut().for_each(|b| *b = (random(&mut self.0) * 128.0) as i8 as u8);
            }
            fn reset(&mut self) {}
            fn overloads(&self) -> u64 {
                0
            }
        }
        for seed in 1..6 {
            let height = Meter::new(2_822_400).idle_line(&|| Box::new(Noise(seed << 32))).0;
            assert!((0.8..2.3).contains(&height), "{height}");
        }
    }

    #[test]
    fn music_peaks_near_its_level() {
        let peak = (0..1_000_000).map(|k| programme(0.0)(k as f64 / 176_400.0).abs()).fold(0.0, f64::max);
        assert!((0.89..=1.0).contains(&peak), "{peak}");
    }
}
