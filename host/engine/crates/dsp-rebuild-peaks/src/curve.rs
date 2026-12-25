// SPDX-License-Identifier: MIT
//! Which curve did the music go through? A clipper without memory bends every sample by one function. Its inverse is y + sum c_j phi_j(|y|) sign(y),
//! c_j >= 0, convex above zero. The likeliest c makes the frames of music most like music with a spectrum: least whitened energy, less the volume the
//! curve opens. For a given spectrum that is a convex problem with one answer; the spectrum is renewed some times.
// SOURCE: public | blind inversion of a curve behind a linear system: A. Taleb, J. Sole, C. Jutten, IEEE Trans. Signal Processing 49(5), 2001
// SOURCE: own | docs/dsp/rebuild-peaks-notes.md "Rounded tops": the convex basis, the frame spectrum as whitener, the longer steps

use crate::dense::{dot, normal};
use crate::tops::STEP;
use num_complex::Complex;
use realfft::{RealFftPlanner, RealToComplex};
use std::f64::consts::PI;
use std::sync::Arc;

const KNOTS: [f64; 7] = [0.0, 0.3, 0.5, 0.6, 0.7, 0.8, 0.9];
const WALLS: [f64; 4] = [0.0, 0.4, 0.6, 0.8];
const NEAR: [f64; 2] = [2e-3, 0.03];
pub const J: usize = KNOTS.len() + WALLS.len() * NEAR.len();
/// Table over u = 1 - (1 - i / GRID)^2, finest at the top.
const GRID: usize = 2048;
const ROUNDS: usize = 4;
/// What a curve costs for lifting by the same part at half and at 0.8 of the top: a voice with sharp peaks would else pay for a curve that raises
/// them (docs/dsp/rebuild-peaks-notes.md "Rounded tops"). In units of the logarithm of the likelihood.
const PRICE: f64 = 2000.0;
/// A broad curve that lifts the loudest peaks by less than this part proves nothing: voices nobody clipped had such curves up to 0.067. Broad is one that
/// lifts at 0.8 of the top by more than this part of what it lifts at 0.95: those voices had 0.38 to 0.65, the knee of a clipper up to 0.13.
// SOURCE: own | docs/dsp/rebuild-peaks-notes.md "Rounded tops", 540 pieces of voice and speech
const SLIGHT: f64 = 0.08;
const BROAD: f64 = 0.2;

fn basis(u: f64) -> ([f64; J], [f64; J]) {
    let (mut f, mut d) = ([0.0; J], [0.0; J]);
    for (j, k) in KNOTS.into_iter().enumerate() {
        let (v, q) = ((u - k).max(0.0), (1.0 - k) * (1.0 - k));
        (f[j], d[j]) = if j == 0 { (v * v * v / q, 3.0 * v * v / q) } else { (v * v / q, 2.0 * v / q) };
    }
    for (a, k) in WALLS.into_iter().enumerate() {
        for (b, e) in NEAR.into_iter().enumerate() {
            let j = KNOTS.len() + a * NEAR.len() + b;
            let g = (1.0 - e) / (1.0 - k);
            let r = ((u - k) * g).max(0.0);
            (f[j], d[j]) = (r.atanh() - r, g * r * r / (1.0 - r * r));
        }
    }
    (f, d)
}

/// Price of each function of the basis.
fn price() -> [f64; J] {
    let (a, b) = (basis(0.5).0, basis(0.8).0);
    std::array::from_fn(|j| PRICE * (a[j] / 0.5 + b[j] / 0.8))
}

/// An expansion found in the music. All of its memory is taken when it is made.
#[derive(Clone)]
pub struct Curve {
    /// Largest magnitude it was found for.
    pub top: f64,
    pub weights: [f64; J],
    /// By how much the logarithm of the likelihood rises.
    pub gain: f64,
    lift: Vec<f64>, // what is added, in parts of `top`, on the grid
    quiet: f64,     // up to here nothing is added; infinite: nowhere
}

impl Default for Curve {
    fn default() -> Self {
        Curve { top: 1.0, weights: [0.0; J], gain: 0.0, lift: vec![0.0; GRID + 1], quiet: f64::INFINITY }
    }
}

impl Curve {
    fn set(&mut self, top: f64, weights: [f64; J], gain: f64, table: &[([f64; J], [f64; J])]) {
        for (l, (f, _)) in self.lift.iter_mut().zip(table) { *l = dot(f, &weights) }
        // under a quarter of a step of 24 bits nothing is touched
        let first = self.lift.iter().position(|v| *v > 3e-8).unwrap_or(GRID).saturating_sub(1);
        let quiet = if first + 1 >= GRID { f64::INFINITY } else { 1.0 - (1.0 - first as f64 / GRID as f64).powi(2) };
        (self.top, self.weights, self.gain, self.quiet) = (top, weights, gain, quiet);
    }

    pub fn copy_from(&mut self, other: &Curve) {
        self.lift.copy_from_slice(&other.lift);
        (self.top, self.weights, self.gain, self.quiet) = (other.top, other.weights, other.gain, other.quiet);
    }

    pub fn clear(&mut self) {
        (self.gain, self.quiet) = (0.0, f64::INFINITY);
    }

    pub fn is_some(&self) -> bool {
        self.quiet.is_finite()
    }

    /// What to add to a sample. Never more than the sample itself, and nothing steeper than the end of the curve above the loudest sample it was found for.
    pub fn lift(&self, y: f64) -> f64 {
        let u = y.abs() / self.top;
        if !(u > self.quiet) { return 0.0 }
        let p = (1.0 - (1.0 - u.min(1.0)).sqrt()) * GRID as f64;
        let i = (p as usize).min(GRID - 1);
        ((self.lift[i] + (p - i as f64) * (self.lift[i + 1] - self.lift[i])) * self.top).min(y.abs()) * y.signum()
    }
}

/// What a fit is worth.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Verdict {
    #[default]
    Nothing,
    /// There is a curve, but it is part of the sound.
    MadeSo,
    /// So slight and broad that a voice may have it by itself: it may go on with a repair, not begin one.
    Mild,
    /// To be believed when the next windows say the same.
    Likely,
    Sure,
}

/// Steps, square waves and distorted guitars were made with their curve: they lie in its steep part most of the time, or stand still. Of the loud
/// samples of clipped music, up to 6 dB, at most 34 % lie in the highest fifth, of those of saturated instruments 37 to 80 %. Also returns the
/// part of the loud samples that the curve lifts by more than 1 %, and their number.
// SOURCE: own | docs/dsp/rebuild-peaks-notes.md "Rounded tops", the table of sounds nobody clipped
pub fn made_so(y: &[f64], c: &Curve) -> (bool, f64, f64) {
    let (mut loud, mut high, mut same, mut much, mut some) = (0, 0, 0, 0, 0);
    for w in y.windows(2) {
        if w[1].abs() < 0.2 * c.top { continue }
        let up = c.lift(w[1]) / w[1];
        loud += 1;
        high += (w[1].abs() > 0.8 * c.top) as usize;
        same += (w[0] == w[1]) as usize;
        much += (up > 0.122) as usize;
        some += (up > 0.01) as usize;
    }
    (same * 5 >= loud || much * 5 > loud * 2 || high * 25 > loud * 9, some as f64 / f64::max(loud as f64, 1.0), some as f64)
}

/// First guess of what is missing over the cut samples `from..to`: an arch between the slopes at both ends, for `add` in the direction of the sample.
pub fn arch(y: &[f64], from: usize, to: usize, mut add: impl FnMut(usize, f64)) {
    let (l, s) = (to - from, y[from].signum());
    let r = (l / 8).clamp(1, 32);
    let slope = |edge: usize, out: Option<usize>| out.and_then(|o| y.get(o)).map_or(0.0, |o| ((y[edge] - o) * s / r as f64).max(0.0));
    let g = 0.35 * (slope(from, from.checked_sub(r)) + slope(to - 1, Some(to - 1 + r)));
    for q in from..to {
        let u = (q - from) as f64 + 0.5;
        add(q, s * (g * u * (l as f64 - u) / l as f64).min(0.5 * y[q].abs()));
    }
}

/// Frames of one length.
struct Size {
    frame: usize,
    most: usize,
    fft: Arc<dyn RealToComplex<f64>>,
    window: Vec<f64>,
}

pub struct Fitter {
    sizes: [Size; 2],
    table: Vec<([f64; J], [f64; J])>,
    starts: Vec<(f64, usize)>,
    scratch: Vec<Complex<f64>>,
    time: Vec<f64>,
    spec: Vec<Complex<f64>>,
    rows: Vec<f64>,     // J + 1 rows of whitened spectra
    slopes: Vec<f64>,   // J rows
    now: Vec<Complex<f64>>, // spectra of all frames with the present curve
    way: Vec<Complex<f64>>, // and of what one step adds
    bend: Vec<(f64, f64, f64)>, // slope now, slope of the step, weight of the sample
    cell: Vec<(u32, f32, f32, bool)>, // place in the table, part of the step, sign, whether it was cut flat: of every sample of every frame
    base: Vec<f64>, // the samples themselves, in parts of the top, with an arch over what is flat
    line: Vec<f64>, // one frame of all functions, function by function
    power: Vec<f64>,
    weight: Vec<f64>,
    sum: Vec<f64>,
    price: [f64; J],
    job: Job,
    pub best: Curve,
    /// Part of the gain that comes from emptier valleys in the spectrum; the rest is what the volume of the curve is worth.
    pub clean: f64,
}

/// Where the fit stands.
struct Job {
    which: usize,
    top: f64,
    c: [f64; J],
    step: [f64; J],
    first: f64,
    cost: f64,
    round: usize,
    solved: bool,
    done: bool,
}

impl Fitter {
    pub fn new(window: usize) -> Self {
        let mut planner = RealFftPlanner::<f64>::new();
        let sizes = [(512, 112), (2048, 36)].map(|(n, most)| Size { frame: n, most, fft: planner.plan_fft_forward(n), window: (0..n).map(|i| (PI * (i as f64 + 0.5) / n as f64).sin()).collect() });
        let bins = sizes.iter().map(|s| s.most * (s.frame / 2 + 1)).max().unwrap_or(0);
        let samples = sizes.iter().map(|s| s.most * s.frame).max().unwrap_or(0);
        let scratch = sizes.iter().map(|s| s.fft.get_scratch_len()).max().unwrap_or(0);
        let zero = Complex::default();
        Fitter {
            starts: Vec::with_capacity(2 * window / 512 + 2),
            table: (0..=GRID).map(|i| basis(1.0 - (1.0 - i as f64 / GRID as f64).powi(2))).collect(),
            scratch: vec![zero; scratch], time: vec![0.0; 2048], spec: vec![zero; 1025], rows: vec![0.0; (J + 1) * 2050], slopes: vec![0.0; J * 2048],
            now: vec![zero; bins], way: vec![zero; bins], bend: vec![(0.0, 0.0, 0.0); samples], cell: vec![(0, 0.0, 0.0, false); samples], base: vec![0.0; samples], line: vec![0.0; J * 2048], power: vec![0.0; 1025], weight: vec![0.0; 1025], sum: vec![0.0; 1026],
            price: price(), job: Job { which: 0, top: 1.0, c: [0.0; J], step: [0.0; J], first: 0.0, cost: 0.0, round: 0, solved: false, done: true }, best: Curve::default(), clean: 0.0,
            sizes,
        }
    }

    /// Begins with the frames of one length, 0 or 1. `y`: the window, `top` its largest magnitude, `c` where to begin. Each [`work`](Fitter::work) goes on for a while.
    pub fn begin(&mut self, which: usize, y: &[f64], top: f64, c: [f64; J]) {
        let Size { frame: n, most, .. } = self.sizes[which];
        // the loudest frames, in an order of their own
        self.starts.clear();
        for s in (0..(y.len() + 1).saturating_sub(n)).step_by(n / 2) {
            let loud = y[s..s + n].iter().fold(0.0f64, |a, v| a.max(v.abs()));
            if loud > 0.3 * top { self.starts.push((loud, s)) }
        }
        self.starts.sort_unstable_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        self.starts.truncate(most);
        for f in 0..self.starts.len() {
            for i in 0..n {
                let at = self.starts[f].1 + i;
                let v = y[at];
                let (g, t) = self.at(v.abs() / top);
                // of a flat top only the ends tell anything: the curve gets no credit for spreading what is equal
                let equal = |k: usize| y.get(k).is_some_and(|w| (w - v).abs() <= 1.5 * STEP);
                let flat = v.abs() > 0.5 * top && ((at > 0 && equal(at - 1) && equal(at + 1)) || (at > 1 && equal(at - 1) && equal(at - 2)) || (equal(at + 1) && equal(at + 2)));
                self.cell[f * n + i] = (g as u32, t as f32, v.signum() as f32, flat);
                self.base[f * n + i] = v / top;
            }
            // and a guess of what is missing there, else the fit would rather keep the corners low than round the shoulders
            let mut i = 0;
            while i < n {
                if !self.cell[f * n + i].3 { i += 1; continue }
                let (from, s) = (i, self.cell[f * n + i].2);
                while i < n && self.cell[f * n + i].3 && self.cell[f * n + i].2 == s { i += 1 }
                let at = self.starts[f].1;
                arch(y, at + from, at + i, |q, v| self.base[f * n + q - at] += v / top);
            }
        }
        self.job = Job { which, top, c: [0.0; J], step: c, first: 0.0, cost: 0.0, round: 0, solved: false, done: self.starts.is_empty() };
        if self.job.done { return }
        self.spectra(which, &[0.0; J], &c);
        self.job.first = self.cost(which, 0.0);
        self.job.cost = self.job.first;
        let e = if c == [0.0; J] { f64::INFINITY } else { self.cost(which, 1.0) };
        if e < self.job.cost {
            (self.job.cost, self.job.c, self.job.step) = (e, c, [0.0; J]);
        }
    }

    /// One unit of work. True when there is nothing more to do; then the likelier of the fits so far stands in `best`.
    pub fn work(&mut self) -> bool {
        if self.job.done { return true }
        let Job { which, top, first, c, .. } = self.job;
        if !self.job.solved {
            if self.job.round == 0 { self.spectra(which, &c, &[0.0; J]) }
            let (mut g, mut b) = ([[0.0; J]; J], [0.0; J]);
            for f in 0..self.starts.len() { self.normals(which, f, &c, &mut g, &mut b) }
            for (b, p) in b.iter_mut().zip(&self.price) { *b -= p }
            let new = least_squares(&g, &b);
            for j in 0..J { self.job.step[j] = new[j] - c[j] }
            self.job.solved = true;
            return false;
        }
        let step = self.job.step;
        self.spectra(which, &c, &step);
        // the spectrum follows only step by step: go further the same way as long as the likelihood rises
        let (mut length, mut found, mut best) = (1.0, 0.0, self.job.cost);
        for _ in 0..7 {
            if step.iter().zip(&c).any(|(s, c)| c + length * s < 0.0) && length > 1.0 { break }
            let e = self.cost(which, length);
            if !(e < best) { break }
            (best, found, length) = (e, length, 2.0 * length);
        }
        if found == 0.0 {
            let e = self.cost(which, 0.3);
            if e < best { (best, found) = (e, 0.3) }
        }
        let gained = self.job.cost - best;
        for j in 0..J { self.job.c[j] = (c[j] + found * step[j]).max(0.0) }
        (self.job.cost, self.job.solved) = (best, false);
        self.job.round += 1;
        // nothing here, or nothing more
        self.job.done = self.job.round == ROUNDS || first - best < 4.0 || gained < 0.01 * (first - best);
        if self.job.done && first - best > self.best.gain {
            self.best.set(top, self.job.c, first - best, &self.table);
            let c = self.job.c;
            self.spectra(which, &c, &[0.0; J]);
            let n = self.sizes[which].frame;
            let volume: f64 = self.bend[..self.starts.len() * n].iter().map(|(s, _, q)| q * s.max(1.0).ln()).sum();
            self.clean = first - best - volume;
        } else if !self.job.done {
            let c = self.job.c;
            self.spectra(which, &c, &[0.0; J]);
        }
        self.job.done
    }

    /// By how much `curve` makes the window likelier: the frames of both lengths, the better.
    pub fn test(&mut self, y: &[f64], curve: &Curve) -> f64 {
        (0..2).map(|which| {
            self.begin(which, y, curve.top, curve.weights);
            let e = self.job.first - self.job.cost;
            self.job.done = true;
            e
        }).fold(0.0, f64::max)
    }

    /// Whether the fit in `best` can be trusted.
    pub fn verdict(&mut self, y: &[f64]) -> Verdict {
        let c = &self.best;
        let rise = |u: f64| c.lift(u * c.top) / (u * c.top);
        if c.gain < 40.0 || rise(0.95) < 0.04 { return Verdict::Nothing } // less than 0.35 dB at the loudest peaks is not heard, and voices of their own have it
        let (made, share, lifted) = made_so(y, c);
        // nor has any clipper a curve that doubles the top and leaves what is just below: that is a wall in front of a square wave
        let wall = rise(0.95) > 0.4 && rise(0.8) < 0.15 * rise(0.95);
        if made || wall || rise(0.8) > 0.6 || rise(0.95) > 0.85 { return Verdict::MadeSo }
        // likelihood won for each sample the curve lifts by more than 1 %
        let each = c.gain / (lifted + 1.0);
        // a limiter leaves the lower half alone; a valve or a loudspeaker bends that too, and it takes more to believe otherwise
        let low = rise(0.5) > 0.2 * rise(0.95);
        if low && rise(0.95) < 0.2 && each < 0.09 { return Verdict::MadeSo }
        let careful = (low && each < 0.25) || c.gain < 150.0;
        // a curve that helped spoil the music filled the valleys of its spectrum: undone, it empties them, or at least does not fill them much. The rest of
        // the likelihood is the volume the curve opens, and a voice with sharp peaks earns that by itself
        if self.clean < c.gain * if rise(0.8) > 0.1 { -1.5 } else { -3.2 } { return Verdict::Nothing }
        let slight = rise(0.95) < SLIGHT && rise(0.8) > BROAD * rise(0.95);
        // noise has no shape a curve could have spoilt
        if each >= (if share > 0.55 { 0.09 } else { 0.016 }) && self.flatness(y) < 0.25 { if slight { Verdict::Mild } else if careful { Verdict::Likely } else { Verdict::Sure } } else { Verdict::Nothing }
    }

    /// Geometric over arithmetic mean of the spectrum of the loudest long frames: 0.56 for white noise.
    fn flatness(&mut self, y: &[f64]) -> f64 {
        let (n, h) = (2048, 1025);
        let (mut log, mut sum, mut count) = (0.0, 0.0, 0.0);
        let top = y.iter().fold(0.0f64, |a, v| a.max(v.abs()));
        for frame in y.chunks_exact(n) {
            if frame.iter().all(|v| v.abs() < 0.8 * top) { continue }
            for (t, (v, w)) in self.time.iter_mut().zip(frame.iter().zip(&self.sizes[1].window)) { *t = v * w }
            self.sizes[1].fft.process_with_scratch(&mut self.time[..n], &mut self.spec[..h], &mut self.scratch).expect("lengths match");
            let (l, s) = self.spec[1..h - 1].iter().fold((0.0, 0.0), |(l, s), z| (l + (z.norm_sqr() + 1e-20).ln(), s + z.norm_sqr() + 1e-20));
            (log, sum, count) = (log + (l / (h - 2) as f64) - (s / (h - 2) as f64).ln(), sum + s, count + 1.0);
        }
        if count == 0.0 { 1.0 } else { (log / count).exp() }
    }

    fn at(&self, u: f64) -> (usize, f64) {
        let p = (1.0 - (1.0 - u.min(1.0)).max(0.0).sqrt()) * GRID as f64;
        let i = (p as usize).min(GRID - 1);
        (i, p - i as f64)
    }

    /// Spectra of every frame with curve `c`, and of what `step` adds to it.
    fn spectra(&mut self, which: usize, c: &[f64; J], step: &[f64; J]) {
        let (n, h) = (self.sizes[which].frame, self.sizes[which].frame / 2 + 1);
        for f in 0..self.starts.len() {
            for part in 0..2 {
                let w = if part == 0 { c } else { step };
                let idle = w.iter().all(|v| *v == 0.0);
                for i in 0..n {
                    let (g, t, sign, flat) = self.cell[f * n + i];
                    let (mut add, mut slope) = (0.0, 0.0);
                    if !idle && g > 0 {
                        let (a, b, t) = (&self.table[g as usize], &self.table[g as usize + 1], t as f64);
                        for j in 0..J {
                            add += w[j] * (a.0[j] + t * (b.0[j] - a.0[j]));
                            slope += w[j] * (a.1[j] + t * (b.1[j] - a.1[j]));
                        }
                    }
                    let window = self.sizes[which].window[i];
                    self.time[i] = window * (if part == 0 { self.base[f * n + i] } else { 0.0 } + add * sign as f64);
                    let bend = &mut self.bend[f * n + i];
                    if part == 0 { bend.0 = 1.0 + slope; bend.2 = if flat { 0.0 } else { window * window } } else { bend.1 = slope }
                }
                self.sizes[which].fft.process_with_scratch(&mut self.time[..n], &mut self.spec[..h], &mut self.scratch).expect("lengths match");
                let to = if part == 0 { &mut self.now } else { &mut self.way };
                to[f * h..(f + 1) * h].copy_from_slice(&self.spec[..h]);
            }
        }
    }

    /// 1 / spectrum of the model for the powers in `power`: a fine view, held down by one smoothed over +-24 bins. Into `weight`.
    fn whiten(&mut self, h: usize) {
        let top = self.power[..h].iter().fold(0.0f64, |a, b| a.max(*b));
        self.sum[0] = 0.0;
        for i in 0..h { self.sum[i + 1] = self.sum[i] + self.power[i] }
        for i in 0..h {
            let (l, r) = (if i == 0 { 1 } else { i - 1 }, if i + 1 == h { h - 2 } else { i + 1 });
            let fine = 0.25 * self.power[l] + 0.5 * self.power[i] + 0.25 * self.power[r];
            let (a, b) = (i.saturating_sub(16), (i + 17).min(h));
            let wide = (self.sum[b] - self.sum[a]) / (b - a) as f64;
            self.weight[i] = 0.7 / (fine + 1e-9 * top + 1e-13) + 0.3 / (wide + 1e-13);
        }
    }

    /// Minus the logarithm of the likelihood, `length` of the step further.
    fn cost(&mut self, which: usize, length: f64) -> f64 {
        let (n, h) = (self.sizes[which].frame, self.sizes[which].frame / 2 + 1);
        let mut e: f64 = (0..J).map(|j| self.price[j] * (self.job.c[j] + length * self.job.step[j])).sum();
        for f in 0..self.starts.len() {
            for i in 0..h {
                self.power[i] = (self.now[f * h + i] + self.way[f * h + i] * length).norm_sqr() / n as f64;
            }
            self.whiten(h);
            e -= self.weight[..h].chunks(4).map(|w| w.iter().product::<f64>().ln()).sum::<f64>(); // each within 1e-9 to 1e13
        }
        for (s, w, q) in &self.bend[..self.starts.len() * n] {
            let slope = s + length * w;
            if slope > 1.0 + 1e-12 { e -= q * slope.ln() }
        }
        e
    }

    /// Adds one frame to the normal equations of the least squares problem.
    fn normals(&mut self, which: usize, f: usize, c: &[f64; J], g: &mut [[f64; J]; J], b: &mut [f64; J]) {
        let (n, h) = (self.sizes[which].frame, self.sizes[which].frame / 2 + 1);
        for i in 0..h { self.power[i] = self.now[f * h + i].norm_sqr() / n as f64 }
        self.whiten(h);
        let norm = 1.0 / (n as f64).sqrt();
        for i in 0..h { self.weight[i] = self.weight[i].sqrt() * norm }
        for i in 0..n {
            let (g, t, sign, _) = self.cell[f * n + i];
            let (a, b, t) = (&self.table[g as usize], &self.table[g as usize + 1], t as f64);
            let (s, _, q) = self.bend[f * n + i];
            // the volume term by Newton's method: half a bin for each sample
            let (w, half) = (self.sizes[which].window[i] * sign as f64, (0.5 * q).sqrt() / s);
            for j in 0..J {
                self.line[j * n + i] = w * (a.0[j] + t * (b.0[j] - a.0[j]));
                self.slopes[j * n + i] = half * (a.1[j] + t * (b.1[j] - a.1[j]));
            }
        }
        for j in 0..=J {
            if j < J {
                self.time[..n].copy_from_slice(&self.line[j * n..(j + 1) * n]);
            } else {
                for i in 0..n { self.time[i] = self.sizes[which].window[i] * self.base[f * n + i] }
            }
            self.sizes[which].fft.process_with_scratch(&mut self.time[..n], &mut self.spec[..h], &mut self.scratch).expect("lengths match");
            let row = &mut self.rows[j * 2 * h..(j + 1) * 2 * h];
            for i in 0..h { (row[2 * i], row[2 * i + 1]) = (self.spec[i].re * self.weight[i], self.spec[i].im * self.weight[i]) }
        }
        normal(&self.rows[..(J + 1) * 2 * h], 2 * h, &self.slopes[..J * n], n, g, b);
        self.time[..n].fill(0.0);
        for k in 0..J {
            if c[k] != 0.0 { for (t, s) in self.time.iter_mut().zip(&self.slopes[k * n..(k + 1) * n]) { *t += c[k] * s } }
        }
        for i in 0..n { self.time[i] += (0.5 * self.bend[f * n + i].2).sqrt() }
        for j in 0..J { b[j] += dot(&self.slopes[j * n..(j + 1) * n], &self.time[..n]) }
    }
}

/// min c'Gc / 2 - b'c for c >= 0, by an active set. SOURCE: public | C. Lawson, R. Hanson, "Solving Least Squares Problems", 1974, chapter 23
fn least_squares(g: &[[f64; J]; J], b: &[f64; J]) -> [f64; J] {
    let mut d = [0.0; J];
    for j in 0..J { d[j] = (g[j][j] + 1e-30).sqrt() }
    let a = |i: usize, j: usize| g[i.max(j)][i.min(j)] / d[i] / d[j] + if i == j { 1e-9 } else { 0.0 };
    let mut x = [0.0; J];
    let mut free = [false; J];
    for _ in 0..3 * J {
        let mut next = None;
        let mut most = 1e-7;
        for j in (0..J).filter(|&j| !free[j]) {
            let slope = b[j] / d[j] - (0..J).map(|k| a(j, k) * x[k]).sum::<f64>();
            if slope > most { (most, next) = (slope, Some(j)) }
        }
        let Some(j) = next else { break };
        free[j] = true;
        for _ in 0..2 * J {
            let set: [usize; J] = { let mut s = [J; J]; let mut n = 0; for k in 0..J { if free[k] { s[n] = k; n += 1 } } s };
            let n = free.iter().filter(|f| **f).count();
            let mut l = [[0.0; J]; J];
            let mut z = [0.0; J];
            let mut sound = true;
            for p in 0..n {
                for q in 0..=p {
                    let s = a(set[p], set[q]) - (0..q).map(|k| l[p][k] * l[q][k]).sum::<f64>();
                    if p == q { sound &= s > 1e-12; l[p][p] = s.max(1e-12).sqrt() } else { l[p][q] = s / l[q][q] }
                }
                z[p] = (b[set[p]] / d[set[p]] - (0..p).map(|k| l[p][k] * z[k]).sum::<f64>()) / l[p][p];
            }
            for p in (0..n).rev() { z[p] = (z[p] - (p + 1..n).map(|k| l[k][p] * z[k]).sum::<f64>()) / l[p][p] }
            if !sound { free[j] = false; x[j] = 0.0; break }
            if (0..n).all(|p| z[p] > 0.0) {
                x = [0.0; J];
                for p in 0..n { x[set[p]] = z[p] }
                break;
            }
            let mut step = 1.0f64;
            for p in 0..n { if z[p] <= 0.0 { step = step.min(x[set[p]] / (x[set[p]] - z[p]).max(1e-300)) } }
            for p in 0..n {
                let k = set[p];
                x[k] += step * (z[p] - x[k]);
                if x[k] <= 1e-14 { x[k] = 0.0; free[k] = false }
            }
        }
    }
    for j in 0..J { x[j] /= d[j] }
    x
}
