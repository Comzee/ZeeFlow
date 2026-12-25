// SPDX-License-Identifier: MIT
//! One frame: the cut samples as a Gaussian model of the music expects them, given all others and that they were at least so large.

use crate::dense::{dot, invert};
use crate::normal::Hazard;
use num_complex::Complex;
use realfft::{ComplexToReal, RealFftPlanner, RealToComplex};
use std::sync::Arc;

/// Largest group of cut samples solved together, exactly.
pub const GROUP: usize = 256;
pub const ORDER: usize = 32;

/// What can be chosen; the study turns every knob.
#[derive(Clone, Copy, Debug)]
pub struct Knobs {
    pub frame: usize,
    pub hop: usize,
    pub rounds: usize,
    pub steps: usize,
    pub smooth: usize,
    pub envelope: f64,
    pub floor: f64,
    pub mean: bool,
    pub sweeps: usize,
    pub work: f64,
    pub shrink: f64,
    pub rise: f64,
}

impl Default for Knobs {
    fn default() -> Self {
        Knobs { frame: 4096, hop: 1024, rounds: 2, steps: 12, smooth: 1, envelope: 0.2, floor: 1e-10, mean: true, sweeps: 1, work: 4e6, shrink: 0.7, rise: 2.0 }
    }
}

pub struct Solver {
    k: Knobs,
    forward: Arc<dyn RealToComplex<f64>>,
    back: Arc<dyn ComplexToReal<f64>>,
    scratch: Vec<Complex<f64>>,
    spec: Vec<Complex<f64>>,
    kept: Vec<Complex<f64>>, // spectrum of the kept samples alone
    time: Vec<f64>,
    power: Vec<f64>,   // of each bin, expected
    weight: Vec<f64>,  // 1 / spectrum of the model
    lag: Vec<f64>,     // precision between samples so far apart
    spread: Vec<f64>,  // covariance of the answer, summed over equal distances
    pub index: Vec<usize>,
    pub sign: Vec<f64>,
    pub low: Vec<f64>,
    pub value: Vec<f64>, // the answer, on the side of the bound
    pub width: Vec<f64>, // its standard deviation
    info: Vec<f64>,
    tau: Vec<f64>,
    nu: Vec<f64>,
    res: Vec<f64>,
    dir: Vec<f64>,
    pre: Vec<f64>,
    prod: Vec<f64>,
    groups: Vec<(usize, usize)>,
    mat: Vec<f64>,
    inv: Vec<f64>,
    tri: Vec<f64>,
    view: Vec<f64>,
    all: Vec<f64>, // inverses of all groups, one after the other: with groups of sqrt(work / m) or 16 samples no more than so many
    hazard: Hazard,
}

impl Solver {
    pub fn new(k: Knobs) -> Self {
        let n = k.frame;
        let mut planner = RealFftPlanner::<f64>::new();
        let (forward, back) = (planner.plan_fft_forward(n), planner.plan_fft_inverse(n));
        let scratch = vec![Complex::default(); forward.get_scratch_len().max(back.get_scratch_len())];
        let (z, r, h) = (vec![Complex::default(); n / 2 + 1], vec![0.0; n], vec![0.0; n / 2 + 1]);
        let list = || Vec::with_capacity(n);
        Solver {
            k, forward, back, scratch, spec: z.clone(), kept: z, time: r.clone(), power: h.clone(), weight: h, lag: r.clone(), spread: r,
            index: Vec::with_capacity(n), sign: list(), low: list(), value: list(), width: list(), info: list(), tau: list(), nu: list(), res: list(), dir: list(), pre: list(), prod: list(),
            groups: Vec::with_capacity(n), mat: vec![0.0; GROUP * GROUP], inv: vec![0.0; GROUP * GROUP], tri: vec![0.0; GROUP * GROUP], view: vec![0.0; GROUP], all: vec![0.0; (k.work * n as f64).sqrt() as usize + 16 * n + GROUP * GROUP], hazard: Hazard::default(),
        }
    }

    fn fft(&mut self) {
        self.forward.process_with_scratch(&mut self.time, &mut self.spec, &mut self.scratch).expect("lengths match");
    }
    fn ifft(&mut self) {
        let n = self.spec.len() - 1;
        self.spec[0].im = 0.0;
        self.spec[n].im = 0.0;
        self.back.process_with_scratch(&mut self.spec, &mut self.time, &mut self.scratch).expect("lengths match");
    }

    /// `u`: the windowed frame. `index`, `sign`, `low` say which samples were cut, on which side and at what (windowed) size; `value` holds a first
    /// guess. Afterwards `value` holds the answer.
    pub fn solve(&mut self, u: &[f64]) {
        let (n, m) = (self.k.frame, self.index.len());
        self.groups.clear();
        // exact as long as that is cheap; many cut samples are split into groups, best where there is a gap
        let size = ((self.k.work / m.max(1) as f64).sqrt() as usize).clamp(16, GROUP);
        let mut a = 0;
        while a < m {
            let mut b = m.min(a + size);
            if b < m {
                b = (a + size / 2..b).max_by_key(|&i| (self.index[i] - self.index[i - 1], i)).unwrap_or(b);
            }
            self.groups.push((a, b));
            a = b;
        }
        for v in [&mut self.info, &mut self.tau, &mut self.nu, &mut self.res, &mut self.dir, &mut self.pre, &mut self.prod, &mut self.width] {
            v.clear();
            v.resize(m, 0.0);
        }
        self.time.copy_from_slice(u);
        for &i in &self.index {
            self.time[i] = 0.0;
        }
        self.fft();
        std::mem::swap(&mut self.kept, &mut self.spec);
        self.spread.fill(0.0);
        for round in 0..self.k.rounds {
            self.expect(u);
            self.model(n);
            // information from the kept samples: - P u, on the side of the bound
            for ((s, k), w) in self.spec.iter_mut().zip(&self.kept).zip(&self.weight) {
                *s = k * w;
            }
            self.ifft();
            for j in 0..m {
                self.info[j] = -self.time[self.index[j]] / n as f64 * self.sign[j];
            }
            self.answer(round + 1 == self.k.rounds);
        }
    }

    /// Expected power of every bin: of the present answer, and of its uncertainty.
    fn expect(&mut self, u: &[f64]) {
        let n = self.k.frame;
        self.time.copy_from_slice(u);
        for ((&i, s), v) in self.index.iter().zip(&self.sign).zip(&self.value) {
            self.time[i] = s * v;
        }
        self.fft();
        for (p, s) in self.power.iter_mut().zip(&self.spec) {
            *p = s.norm_sqr() / n as f64 * self.k.shrink;
        }
        self.time.copy_from_slice(&self.spread);
        self.fft();
        for (p, s) in self.power.iter_mut().zip(&self.spec) {
            *p += s.re.max(0.0) / n as f64 * self.k.shrink;
        }
    }

    /// Spectrum of the model from the expected powers: a fine view, held down by a smooth one. Then its precision by distance.
    fn model(&mut self, n: usize) {
        let h = self.power.len();
        let top = self.power.iter().fold(0.0f64, |a, b| a.max(*b));
        let floor = self.k.floor * top + 1e-22;
        // smooth: an all-pole envelope
        let mut a = [0.0; ORDER + 1];
        let mut err = 1.0;
        if self.k.envelope > 0.0 {
            for (s, p) in self.spec.iter_mut().zip(&self.power) {
                *s = Complex::new(*p, 0.0);
            }
            self.ifft();
            let mut r = [0.0; ORDER + 1];
            r.copy_from_slice(&self.time[..=ORDER]);
            r.iter_mut().for_each(|v| *v /= n as f64);
            err = levinson(&mut r, &mut a);
            self.time.fill(0.0);
            self.time[..=ORDER].copy_from_slice(&a);
            self.fft();
        }
        let w = self.k.smooth as i64;
        let total = ((w + 1) * (w + 1)) as f64;
        for i in 0..h {
            let mut fine = 0.0;
            for d in -w..=w {
                let mut j = i as i64 + d;
                if j < 0 { j = -j }
                if j >= h as i64 { j = 2 * (h as i64 - 1) - j }
                fine += (w + 1 - d.abs()) as f64 * self.power[j as usize];
            }
            let mut inv = 1.0 / (fine / total + floor);
            if self.k.envelope > 0.0 {
                inv = (1.0 - self.k.envelope) * inv + self.k.envelope * self.spec[i].norm_sqr() / (err + floor);
            }
            self.weight[i] = inv;
        }
        for (s, p) in self.spec.iter_mut().zip(&self.weight) {
            *s = Complex::new(*p, 0.0);
        }
        self.ifft();
        for (l, t) in self.lag.iter_mut().zip(&self.time) {
            *l = t / n as f64;
        }
    }

    /// `prod` = (P + T) `x`, for one of the lists.
    fn apply(&mut self, dir: bool) {
        let (n, m) = (self.k.frame, self.index.len());
        let x = if dir { &self.dir } else { &self.value };
        if m * m < 60_000 {
            for i in 0..m {
                let mut s = 0.0;
                for j in 0..m {
                    s += self.lag[self.index[i].abs_diff(self.index[j])] * self.sign[j] * x[j];
                }
                self.prod[i] = s * self.sign[i] + self.tau[i] * x[i];
            }
            return;
        }
        self.time.fill(0.0);
        for j in 0..m {
            self.time[self.index[j]] = self.sign[j] * x[j];
        }
        self.fft();
        for (s, w) in self.spec.iter_mut().zip(&self.weight) {
            *s *= *w;
        }
        self.ifft();
        let x = if dir { &self.dir } else { &self.value };
        for i in 0..m {
            self.prod[i] = self.time[self.index[i]] / n as f64 * self.sign[i] + self.tau[i] * x[i];
        }
    }

    /// Mean of the cut samples under the model and their bounds.
    fn answer(&mut self, last: bool) {
        let m = self.index.len();
        let sweeps = if last { 2 * self.k.sweeps + 1 } else { self.k.sweeps };
        for sweep in 0..sweeps {
            // what every group sees of the others
            self.apply(false);
            self.spread.fill(0.0);
            let mut at = 0;
            for g in 0..self.groups.len() {
                self.group(g, at, sweep + 1 == sweeps);
                at += (self.groups[g].1 - self.groups[g].0).pow(2);
            }
            if self.groups.len() > 1 {
                self.join(m);
            }
            for i in 0..m {
                if !self.value[i].is_finite() { self.value[i] = self.low[i] }
                self.value[i] = self.value[i].clamp(self.low[i], self.k.rise * self.low[i]);
            }
        }
    }

    /// The whole system, bounds as pseudo-observations: conjugate gradients, with the groups' own inverses to help.
    // SOURCE: common | preconditioned conjugate gradients
    fn join(&mut self, m: usize) {
        self.apply(false);
        for i in 0..m {
            self.res[i] = self.info[i] + self.nu[i] - self.prod[i];
        }
        self.ease();
        self.dir.copy_from_slice(&self.pre);
        let mut rho = dot(&self.res, &self.pre);
        let start = rho;
        for _ in 0..self.k.steps {
            if !(rho > 1e-8 * start) || !(rho > 1e-30) { break }
            self.apply(true);
            let q = dot(&self.dir, &self.prod);
            if !(q > 0.0) { break }
            let alpha = rho / q;
            for i in 0..m {
                self.value[i] += alpha * self.dir[i];
                self.res[i] -= alpha * self.prod[i];
            }
            self.ease();
            let next = dot(&self.res, &self.pre);
            for i in 0..m {
                self.dir[i] = self.pre[i] + next / rho * self.dir[i];
            }
            rho = next;
        }
    }

    /// `pre` = the groups' inverses times `res`.
    fn ease(&mut self) {
        let mut at = 0;
        for &(a, b) in &self.groups {
            let l = b - a;
            for i in 0..l {
                self.pre[a + i] = dot(&self.all[at + i * l..at + (i + 1) * l], &self.res[a..b]);
            }
            at += l * l;
        }
    }

    /// Bounds of one group by expectation propagation, the other groups held at their means.
    // SOURCE: public | T. Minka, "Expectation propagation for approximate Bayesian inference", UAI 2001; for bounds on a normal: J. Cunningham, P. Hennig, S. Lacoste-Julien, arXiv 1111.6832
    fn group(&mut self, g: usize, at: usize, last: bool) {
        let (a, b) = self.groups[g];
        let l = b - a;
        for i in 0..l {
            let row = &mut self.mat[i * l..(i + 1) * l];
            let (me, side) = (self.index[a + i], self.sign[a + i]);
            for j in 0..=i {
                row[j] = self.lag[me - self.index[a + j]] * (side * self.sign[a + j]);
            }
        }
        for i in 0..l {
            let own: f64 = (0..l).map(|j| self.mat[i.max(j) * l + i.min(j)] * self.value[a + j]).sum();
            self.view[i] = self.info[a + i] - (self.prod[a + i] - self.tau[a + i] * self.value[a + i]) + own;
        }
        for i in 0..l {
            self.mat[i * l + i] += self.tau[a + i] + 1e-12 * self.lag[0];
        }
        if !invert(&mut self.mat, &mut self.tri, &mut self.inv, l) { return }
        self.all[at..at + l * l].copy_from_slice(&self.inv[..l * l]);
        for i in 0..l {
            self.view[i] += self.nu[a + i];
        }
        for i in 0..l {
            let row = &self.inv[i * l..(i + 1) * l];
            let (d, mu) = (row[i], dot(row, &self.view[..l]));
            self.width[a + i] = d.max(0.0).sqrt();
            let low = self.low[a + i];
            self.value[a + i] = mu.clamp(low, self.k.rise * low);
            if self.k.mean && !last {
                let (t, v) = (self.tau[a + i], self.nu[a + i]);
                let cv = 1.0 / (1.0 / d - t).max(1e-9 / d);
                let cm = cv * (mu / d - v);
                let sd = cv.sqrt();
                let al = (low - cm) / sd;
                let z = self.hazard.at(al);
                let var = cv * (1.0 - z * (z - al)).clamp(1e-6, 1.0);
                self.tau[a + i] += 0.9 * ((1.0 / var - 1.0 / cv).max(0.0) - t);
                self.nu[a + i] += 0.9 * ((cm + sd * z) / var - cm / cv - v);
            }
            let n = self.k.frame;
            for j in 0..=i {
                let (d, v) = (self.index[a + i] - self.index[a + j], row[j] * self.sign[a + i] * self.sign[a + j]);
                self.spread[d] += v;
                if d != 0 { self.spread[n - d] += v }
            }
        }
    }
}

/// Prediction-error filter from autocorrelation; returns the error's power. SOURCE: common | Levinson-Durbin recursion
pub fn levinson(r: &mut [f64; ORDER + 1], a: &mut [f64; ORDER + 1]) -> f64 {
    r[0] = r[0] * (1.0 + 1e-9) + 1e-22;
    *a = [0.0; ORDER + 1];
    a[0] = 1.0;
    let mut err = r[0];
    for m in 1..=ORDER {
        let k = -(0..m).map(|i| a[i] * r[m - i]).sum::<f64>() / err;
        let old = *a;
        for i in 1..=m {
            a[i] = old[i] + k * old[m - i];
        }
        err *= 1.0 - k * k;
    }
    err
}
