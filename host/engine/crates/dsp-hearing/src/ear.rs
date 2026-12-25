// SPDX-License-Identifier: MIT
//! The model. Everything is computed offline, in f64; nothing here runs while music plays.

use num_complex::Complex;
use realfft::{RealFftPlanner, RealToComplex};
use std::sync::Arc;

/// Threshold in quiet for pure tones, free field from the front, median of 18 to 25 year olds: Hz, dB SPL.
// SOURCE: public | ISO 389-7:2005 table 1, the figures as in docs/research/dsp/05-psychoacoustics-audibility/scripts/noise_vs_threshold.py
const QUIET: [(f64, f64); 38] = [
    (20.0, 78.5), (25.0, 68.7), (31.5, 59.5), (40.0, 51.1), (50.0, 44.0), (63.0, 37.5), (80.0, 31.5), (100.0, 26.5), (125.0, 22.1), (160.0, 17.9),
    (200.0, 14.4), (250.0, 11.4), (315.0, 8.6), (400.0, 6.2), (500.0, 4.4), (630.0, 3.0), (750.0, 2.4), (800.0, 2.2), (1000.0, 2.4), (1250.0, 3.5),
    (1500.0, 2.4), (1600.0, 1.7), (2000.0, -1.3), (2500.0, -4.2), (3000.0, -5.8), (3150.0, -6.0), (4000.0, -5.4), (5000.0, -1.5), (6000.0, 4.3), (6300.0, 6.0),
    (8000.0, 12.6), (9000.0, 13.9), (10000.0, 13.9), (11200.0, 13.0), (12500.0, 12.3), (14000.0, 18.4), (16000.0, 40.2), (18000.0, 73.2),
];
/// The best ears hear this much less than the median.
// SOURCE: own | cautious: the spread of thresholds among young listeners is about 5 dB (one sigma), docs/research/dsp/05
const BEST_EARS_DB: f64 = 10.0;
/// Music hides what is this far under it in the same auditory filter.
// SOURCE: common | noise under a tone needs 21 to 28 dB, a tone under noise only 4 to 6 (Hellman 1972, Hall 1997); the stricter one for everything
const HIDDEN_DB: f64 = 25.0;
/// The level step in one auditory band that gives d' = 1. Over the 38 bands of broadband sound that makes 0.2 dB.
// SOURCE: common | 1 dB is the textbook step for one band (Zwicker, Fastl); bands add up as independent looks (Green 1958)
const STEP_DB: f64 = 1.23;
/// How long the ear gathers: long frames are averaged over this many (hop = half a frame), 0.2 s in all.
const GATHER: usize = 8;
/// A sound of 6 ms needs this much more level than a long one.
// SOURCE: common | 10 dB for every tenth of the length up to 0.2 s (Plomp and Bouman 1959) would be 15
const SHORT_DB: f64 = 10.0;
const SHORT_FROM_HZ: f64 = 2000.0;
/// Exponent of loudness.
// SOURCE: common | Zwicker's 0.23 of the excitation
const LOUD: f64 = 0.23;
const TOP_HZ: f64 = 20_000.0;

const CHANNELS: usize = 2;

fn erb_number(hz: f64) -> f64 {
    21.4 * (1.0 + 0.00437 * hz).log10()
}
fn hz_of(erb: f64) -> f64 {
    (10f64.powf(erb / 21.4) - 1.0) / 0.00437
}
// SOURCE: public | Glasberg and Moore 1990: ERB = 24.7 (4.37 f/kHz + 1)
fn erb_width(hz: f64) -> f64 {
    24.7 * (0.00437 * hz + 1.0)
}
fn power(db: f64) -> f64 {
    10f64.powf(db / 10.0)
}
fn db(power: f64) -> f64 {
    10.0 * power.log10()
}

/// The median threshold in dB SPL, straight lines over the ERB scale; beyond the table on along its last piece.
fn quiet_db(hz: f64) -> f64 {
    let i = QUIET.iter().position(|q| q.0 > hz).unwrap_or(QUIET.len() - 1).max(1);
    let ((f0, l0), (f1, l1)) = (QUIET[i - 1], QUIET[i]);
    let x = (erb_number(hz) - erb_number(f0)) / (erb_number(f1) - erb_number(f0));
    l0 + x * (l1 - l0)
}

struct Band {
    hz: f64,
    first: usize,
    weights: Vec<f64>,
    /// Threshold in quiet, power relative to a full-scale sine.
    quiet: f64,
}

/// One length of frame.
struct View {
    size: usize,
    hop: usize,
    window: Vec<f64>,
    fft: Arc<dyn RealToComplex<f64>>,
    bands: Vec<Band>,
}

type Spectrum = Vec<Complex<f64>>;

impl View {
    fn new(rate: u32, size: usize, from_hz: f64, full_scale_spl: f64, raised_db: f64) -> View {
        let window: Vec<f64> = (0..size).map(|i| (std::f64::consts::PI * (i as f64 + 0.5) / size as f64).sin().powi(2)).collect();
        // A sine at full scale has 1 in all its bins together.
        let norm = (4.0 / (size as f64 * window.iter().map(|w| w * w).sum::<f64>())).sqrt();
        let step = rate as f64 / size as f64;
        let top = TOP_HZ.min(rate as f64 * 0.49);
        let mut bands = Vec::new();
        let mut e = 1.0;
        while hz_of(e) <= top {
            let hz = hz_of(e);
            e += 0.5;
            if hz < from_hz {
                continue;
            }
            // SOURCE: public | the rounded exponential filter, W(g) = (1 + pg) exp(-pg), p = 4 f / ERB: Patterson et al. 1982, Glasberg and Moore 1990
            let slope = 4.0 / erb_width(hz);
            let weight = |k: usize| {
                let x = slope * (k as f64 * step - hz).abs();
                (1.0 + x) * (-x).exp()
            };
            let reach = 20.0 / slope;
            let first = ((hz - reach) / step).ceil().max(1.0) as usize;
            let last = (((hz + reach).min(TOP_HZ) / step) as usize).min(size / 2 - 1);
            bands.push(Band { hz, first, weights: (first..=last).map(weight).collect(), quiet: power(quiet_db(hz) - BEST_EARS_DB + raised_db - full_scale_spl) });
        }
        View { size, hop: size / 2, window: window.iter().map(|w| w * norm).collect(), fft: RealFftPlanner::new().plan_fft_forward(size), bands }
    }

    fn frames(&self, frames: usize) -> usize {
        if frames < self.size { 0 } else { (frames - self.size) / self.hop + 1 }
    }

    /// One channel's spectrum from frame number `t`, only as far as the bands go.
    fn spectrum(&self, words: &[i32], channel: usize, t: usize, gain: f64, work: &mut Work) {
        let from = t * self.hop * CHANNELS + channel;
        let scale = gain / 2f64.powi(31);
        for (i, x) in work.time.iter_mut().enumerate() {
            *x = words[from + i * CHANNELS] as f64 * scale * self.window[i];
        }
        // It fails only on lengths that do not fit, and these come from the plan.
        let _ = self.fft.process_with_scratch(&mut work.time, &mut work.spectrum, &mut work.scratch);
    }

    fn excite(&self, power_at: impl Fn(usize) -> f64, bins: &mut Vec<f64>, out: &mut [f64]) {
        let last = self.bands.last().map_or(0, |b| b.first + b.weights.len());
        bins.clear();
        bins.extend((0..last).map(power_at));
        for (o, b) in out.iter_mut().zip(&self.bands) {
            *o = b.weights.iter().zip(&bins[b.first..]).map(|(w, p)| w * p).sum();
        }
    }

    fn work(&self) -> Work {
        Work { time: self.fft.make_input_vec(), spectrum: self.fft.make_output_vec(), scratch: self.fft.make_scratch_vec(), bins: Vec::new() }
    }
}

struct Work {
    time: Vec<f64>,
    spectrum: Spectrum,
    scratch: Spectrum,
    bins: Vec<f64>,
}

/// Where a view found the most.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    /// Against the threshold: below 0 it cannot be heard.
    pub db: f64,
    /// The band that gives most of it, and the time from the start of the passage.
    pub hz: f64,
    pub at_s: f64,
}

impl Spot {
    const NONE: Spot = Spot { db: f64::NEG_INFINITY, hz: 0.0, at_s: 0.0 };
    fn take(&mut self, other: Spot) {
        if other.db > self.db {
            *self = other;
        }
    }
}

/// What the model says about a passage.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Heard {
    pub noise: Spot,
    pub burst: Spot,
    pub level: Spot,
    /// The same as `level` for a sound half way between the two, as far as it is louder or softer in a band than both: what a cross-fade would add.
    pub blend: Spot,
}

impl Heard {
    /// The worst of the views, in dB against the threshold. How far the difference would have to grow to be heard, with the sign turned.
    pub fn worst_db(&self) -> f64 {
        self.noise.db.max(self.burst.db).max(self.level.db)
    }
    /// The view that gives [`Heard::worst_db`].
    pub fn worst(&self) -> Spot {
        let mut worst = self.noise;
        worst.take(self.burst);
        worst.take(self.level);
        worst
    }
    /// The same for a passage that begins `seconds` into another one.
    pub fn later(mut self, seconds: f64) -> Heard {
        for spot in [&mut self.noise, &mut self.burst, &mut self.level, &mut self.blend] {
            spot.at_s += seconds;
        }
        self
    }
    /// Two passages as one: the worst of each.
    pub fn or(mut self, other: Heard) -> Heard {
        self.noise.take(other.noise);
        self.burst.take(other.burst);
        self.level.take(other.level);
        self.blend.take(other.blend);
        self
    }
    pub const NONE: Heard = Heard { noise: Spot::NONE, burst: Spot::NONE, level: Spot::NONE, blend: Spot::NONE };
}

/// The excitations of a passage, kept to find a gain with.
pub struct Loudness {
    /// Per frame and channel, one after the other.
    excitation: Vec<f32>,
    quiet: Vec<f64>,
    frames: usize,
}

impl Loudness {
    /// The mean over the passage, both ears together, with this much gain.
    pub fn at(&self, gain_db: f64) -> f64 {
        let g = power(gain_db);
        let floor: Vec<f64> = self.quiet.iter().map(|q| q.powf(LOUD)).collect();
        let sum: f64 = self.excitation.chunks_exact(self.quiet.len()).map(|e| e.iter().zip(&self.quiet).zip(&floor).map(|((e, q), f)| (*e as f64 * g + q).powf(LOUD) - f).sum::<f64>()).sum();
        sum / self.frames.max(1) as f64
    }

    /// Nothing in it reaches the threshold.
    pub fn is_silent(&self) -> bool {
        self.excitation.chunks_exact(self.quiet.len()).all(|e| e.iter().zip(&self.quiet).all(|(e, q)| (*e as f64) < *q))
    }

    /// The gain in dB that makes this one as loud as `other`. `None` where one of them is silent or they are more than 40 dB apart.
    pub fn gain_to(&self, other: &Loudness) -> Option<f64> {
        if self.is_silent() || other.is_silent() {
            return None;
        }
        let want = other.at(0.0);
        if self.excitation == other.excitation {
            return Some(0.0);
        }
        let (mut low, mut high) = (-40.0, 40.0);
        if self.at(low) > want || self.at(high) < want {
            return None;
        }
        for _ in 0..40 {
            let mid = 0.5 * (low + high);
            if self.at(mid) < want { low = mid } else { high = mid }
        }
        Some(0.5 * (low + high))
    }
}

/// The model for one rate and one level of playback. Passages are interleaved stereo words of 32 bits.
pub struct Ear {
    rate: u32,
    long: View,
    short: View,
}

impl Ear {
    /// `full_scale_spl`: how loud a sine at full scale comes out, in dB SPL. `None` for a rate below 32 kHz or above 1 MHz, and a level no one
    /// can mean.
    pub fn new(rate: u32, full_scale_spl: f64) -> Option<Ear> {
        if !(32_000..=1_000_000).contains(&rate) || !(40.0..=200.0).contains(&full_scale_spl) {
            return None;
        }
        // 2048 at 44.1 and 48 kHz: 43 to 46 ms.
        let size = 2048 * (rate as f64 / 46_000.0).log2().round().exp2().max(1.0) as usize;
        Some(Ear { rate, long: View::new(rate, size, 0.0, full_scale_spl, 0.0), short: View::new(rate, size / 8, SHORT_FROM_HZ, full_scale_spl, SHORT_DB) })
    }

    /// The shortest passage it can say something about, in frames.
    pub fn least(&self) -> usize {
        self.long.size
    }

    pub fn loudness(&self, words: &[i32]) -> Loudness {
        let v = &self.long;
        let (n, frames) = (v.bands.len(), v.frames(words.len() / CHANNELS));
        let (mut work, mut out) = (v.work(), vec![0.0; n]);
        let mut excitation = Vec::with_capacity(frames * CHANNELS * n);
        for t in 0..frames {
            for c in 0..CHANNELS {
                v.spectrum(words, c, t, 1.0, &mut work);
                let Work { spectrum, bins, .. } = &mut work;
                v.excite(|k| spectrum[k].norm_sqr(), bins, &mut out);
                excitation.extend(out.iter().map(|e| *e as f32));
            }
        }
        Loudness { excitation, quiet: v.bands.iter().map(|b| b.quiet).collect(), frames }
    }

    /// The difference between `a` and `b` with `gain_b_db` on it, over their common length.
    pub fn compare(&self, a: &[i32], b: &[i32], gain_b_db: f64) -> Heard {
        let len = a.len().min(b.len());
        let (a, b, gain) = (&a[..len], &b[..len], 10f64.powf(gain_b_db / 20.0));
        let mut heard = Heard::NONE;
        for c in 0..CHANNELS {
            self.compare_long(a, b, c, gain, &mut heard);
            self.compare_short(a, b, c, gain, &mut heard);
        }
        heard
    }

    fn compare_long(&self, a: &[i32], b: &[i32], channel: usize, gain: f64, heard: &mut Heard) {
        let v = &self.long;
        let n = v.bands.len();
        let hidden = power(-HIDDEN_DB);
        let (mut wa, mut wb) = (v.work(), v.work());
        // The last GATHER frames of the four excitations, and their sums made anew for each frame, so that no rounding is carried along.
        let mut past = vec![[0.0; 4]; n * GATHER];
        let mut new = [const { Vec::new() }; 4];
        new.iter_mut().for_each(|x: &mut Vec<f64>| x.resize(n, 0.0));
        let frames = v.frames(a.len() / CHANNELS);
        let mut parts = vec![[0.0; 3]; n];
        for t in 0..frames {
            v.spectrum(a, channel, t, 1.0, &mut wa);
            v.spectrum(b, channel, t, gain, &mut wb);
            let (sa, sb, bins) = (&wa.spectrum, &wb.spectrum, &mut wa.bins);
            v.excite(|k| sa[k].norm_sqr(), bins, &mut new[0]);
            v.excite(|k| sb[k].norm_sqr(), bins, &mut new[1]);
            v.excite(|k| (sb[k] - sa[k]).norm_sqr(), bins, &mut new[2]);
            v.excite(|k| ((sa[k] + sb[k]) * 0.5).norm_sqr(), bins, &mut new[3]);
            for i in 0..n {
                past[(t % GATHER) * n + i] = [new[0][i], new[1][i], new[2][i], new[3][i]];
            }
            if t + 1 < GATHER.min(frames) {
                continue;
            }
            let have = GATHER.min(t + 1);
            for (i, part) in parts.iter_mut().enumerate() {
                let mean = |j: usize| (0..have).map(|h| past[h * n + i][j]).sum::<f64>() / have as f64;
                let q = v.bands[i].quiet;
                let (ea, eb, ed, em) = (mean(0), mean(1), mean(2), mean(3));
                let (la, lb, lm) = (db(ea + q), db(eb + q), db(em + q));
                *part = [ed / (ea * hidden + q), (lb - la) / STEP_DB, (la.min(lb) - lm).max(lm - la.max(lb)).max(0.0) / STEP_DB];
            }
            let at_s = ((t + 1) * v.hop) as f64 / self.rate as f64 - 0.5 * ((have - 1) * v.hop) as f64 / self.rate as f64;
            heard.noise.take(gather(&v.bands, &parts, 0, 10.0, at_s));
            heard.level.take(gather(&v.bands, &parts, 1, 20.0, at_s));
            heard.blend.take(gather(&v.bands, &parts, 2, 20.0, at_s));
        }
    }

    fn compare_short(&self, a: &[i32], b: &[i32], channel: usize, gain: f64, heard: &mut Heard) {
        let v = &self.short;
        let n = v.bands.len();
        let hidden = power(-HIDDEN_DB);
        let (mut wa, mut wb) = (v.work(), v.work());
        let (mut ea, mut ed, mut parts) = (vec![0.0; n], vec![0.0; n], vec![[0.0; 3]; n]);
        for t in 0..v.frames(a.len() / CHANNELS) {
            v.spectrum(a, channel, t, 1.0, &mut wa);
            v.spectrum(b, channel, t, gain, &mut wb);
            let (sa, sb, bins) = (&wa.spectrum, &wb.spectrum, &mut wa.bins);
            v.excite(|k| sa[k].norm_sqr(), bins, &mut ea);
            v.excite(|k| (sb[k] - sa[k]).norm_sqr(), bins, &mut ed);
            for (i, p) in parts.iter_mut().enumerate() {
                p[0] = ed[i] / (ea[i] * hidden + v.bands[i].quiet);
            }
            heard.burst.take(gather(&v.bands, &parts, 0, 10.0, ((t + 1) * v.hop) as f64 / self.rate as f64));
        }
    }

    /// By how many frames `b` comes later than `a`, up to 2 ms: where the two fit best up to 8 kHz.
    // SOURCE: common | generalised cross-correlation with phase transform, Knapp and Carter 1976
    pub fn lag(&self, a: &[i32], b: &[i32]) -> i64 {
        let v = &self.long;
        let len = a.len().min(b.len());
        let (a, b) = (&a[..len], &b[..len]);
        let mut cross = vec![Complex::new(0.0, 0.0); v.size / 2 + 1];
        let (mut wa, mut wb) = (v.work(), v.work());
        for t in 0..v.frames(len / CHANNELS) {
            for c in 0..CHANNELS {
                v.spectrum(a, c, t, 1.0, &mut wa);
                v.spectrum(b, c, t, 1.0, &mut wb);
                cross.iter_mut().zip(wa.spectrum.iter().zip(&wb.spectrum)).for_each(|(x, (a, b))| *x += a.conj() * b);
            }
        }
        let step = self.rate as f64 / v.size as f64;
        let used = ((100.0 / step).ceil() as usize)..=((8000.0 / step) as usize);
        let reach = (self.rate as f64 * 0.002) as i64;
        let fit = |lag: i64| {
            used.clone().filter(|k| cross[*k].norm_sqr() > 0.0).map(|k| {
                let turn = std::f64::consts::TAU * ((k as i64 * lag).rem_euclid(v.size as i64)) as f64 / v.size as f64;
                (cross[k] / cross[k].norm() * Complex::from_polar(1.0, turn)).re
            }).sum::<f64>().abs()
        };
        // A coarse look in steps of an eighth of the shortest period, then every frame around the best.
        let coarse = ((self.rate as f64 / 8000.0 / 8.0) as i64).max(1);
        let best = |over: &mut dyn Iterator<Item = i64>| over.map(|l| (l, fit(l))).fold((0, fit(0) * (1.0 + 1e-9)), |x, y| if y.1 > x.1 { y } else { x }).0;
        let near = best(&mut (-reach / coarse..=reach / coarse).map(|i| i * coarse));
        best(&mut (near - coarse..=near + coarse))
    }
}

/// The bands of one moment together: the root of the sum of squares over bands one ERB apart, the larger of the two grids there are.
fn gather(bands: &[Band], parts: &[[f64; 3]], which: usize, factor: f64, at_s: f64) -> Spot {
    let grid = |start: usize| parts.iter().skip(start).step_by(2).map(|p| p[which] * p[which]).sum::<f64>();
    let most = (0..bands.len()).max_by(|i, j| parts[*i][which].abs().total_cmp(&parts[*j][which].abs())).map_or(0.0, |i| bands[i].hz);
    Spot { db: factor * 0.5 * grid(0).max(grid(1)).log10(), hz: most, at_s }
}
