// SPDX-License-Identifier: MIT
//! Test the *passage* for a common ceiling or transfer curve. A large sample
//! alone is never evidence for a repair.
// SOURCE: own | docs/dsp/adaptive-declip.md, design/adaptive_check.py

use crate::dsp::dot;

#[derive(Clone, Copy, Debug)]
pub(super) enum Model {
    None,
    Partial { peak: f64 },
    Hard { min: f64, score: f32 },
    Ring { min: f64, max: f64 },
    Soft { knee: f64, radius: f64, score: f32 },
}

impl Model {
    pub fn confidence(self) -> f32 {
        match self {
            Self::None => 0.0,
            Self::Partial { .. } => 1.0,
            Self::Hard { score, .. } | Self::Soft { score, .. } => score,
            Self::Ring { .. } => 0.65,
        }
    }

    pub fn missing(self, amplitude: f64) -> bool {
        match self {
            Self::Partial { peak } => amplitude == peak,
            Self::Hard { min, .. } => amplitude >= min,
            Self::Ring { min, max } => (min..=max).contains(&amplitude),
            _ => false,
        }
    }
}

pub(super) fn find(x: &[f64], base: &[f64], stride: usize) -> Model {
    let peak = x.iter().fold(0.0_f64, |m, a| m.max(a.abs()));
    if peak < 0.01 { return Model::None; }
    let mut exact = 0;
    let mut close = 0;
    let mut body = 0;
    let mut near = [0usize; 256];
    let mut levels = [0u64; 16];
    let mut held = 0;
    let mut top_band = 0;
    let mut interior = 0;
    let mut straight = 0;
    for triple in x.windows(3).step_by(stride) {
        if (0.1*peak..0.8*peak).contains(&triple[1].abs()) {
            interior += 1;
            held += (triple[0] == triple[1]) as usize;
            straight += ((triple[0] - 2.0*triple[1] + triple[2]).abs() < 1e-10 * peak) as usize;
        }
    }
    for &v in x {
        let a = v.abs();
        if a > 0.1 * peak {
            body += 1;
            let bin = ((a / peak) * 1023.0) as usize;
            levels[bin / 64] |= 1 << (bin % 64);
        }
        if a >= 0.8 * peak {
            top_band += 1;
            exact += (a == peak) as usize;
            close += (a >= peak - 2.01 / 32768.0) as usize;
            near[((peak - a) * (1024.0 / peak)) as usize] += 1;
        }
    }
    // Coarse quantisation, square waves, sustained severe saturation.
    // A deeply cut single sinusoid can fail these tests too. In that
    // case permit only a recurrence that predicts the entire frame.
    let partial = if exact >= 3 { Model::Partial { peak } } else { Model::None };
    let distinct: u32 = levels.iter().map(|v| v.count_ones()).sum();
    if distinct < 144 || 100 * close > 42 * body || 100 * top_band > 57 * body
        || 3 * straight > 2 * interior || 3 * held > interior {
        return partial;
    }
    // Dither can put a majority on one code and the rest on its
    // neighbours. First look for corners across the whole cluster.
    let edge = peak - 2.01 / 32768.0;
    if close >= 8 && 10 * exact < 9 * close && hard(x, peak, edge, stride, false) {
        return Model::Hard { min: edge, score: 0.85 };
    }
    if exact >= 3 && exact * 4 >= near[0] && hard(x, peak, peak, stride, true) {
        return Model::Hard { min: peak, score: if exact >= 8 { 1.0 } else { 0.8 } };
    }
    if exact >= 2 { return partial; }
    if let Some(m) = ringing(x, peak, &near, stride) { return m; }
    if top_band < 16 * stride { return Model::None; }
    rounded(base, peak)
}

fn hard(x: &[f64], peak: f64, edge: f64, stride: usize, exact: bool) -> bool {
    let mut corners = 0;
    let mut singles = 0;
    let mut first = None;
    let mut diverse = false;
    let mut i = 0;
    let mut longest = 0;
    while i < x.len() {
        if x[i].abs() < edge { i += 1; continue; }
        let sign = x[i].signum();
        let begin = i;
        while i < x.len() && sign * x[i] >= edge { i += 1; }
        if begin == 0 || i == x.len() { continue; }
        let width = i - begin;
        let left = peak - sign * x[begin - 1];
        let right = peak - sign * x[i];
        if left.min(right) > 0.95 * peak || left.max(right) > 1.8 * peak { continue; }
        let steep = left.max(right) > if exact { 1e-6 * peak } else { 24.0 / 32768.0 };
        if !steep { continue; }
        let shape = (width, left, right);
        let (n, l, r) = *first.get_or_insert(shape);
        diverse |= n.abs_diff(width) > stride || (left - l).abs() + (right - r).abs() > 0.0005 * peak;
        longest = longest.max(width);
        singles += 1;
        corners += (width >= 3) as usize;
    }
    if exact {
        (diverse && (corners >= 1 || singles >= 3)) || (singles == 1 && (4..=200 * stride).contains(&longest))
    } else {
        corners >= 2 && diverse
    }
}

/// Short low-pass filters leave small oscillations around the old plateau.
/// Demand a narrow mode *below* the peak and repeated crossings near it.
fn ringing(x: &[f64], peak: f64, near: &[usize; 256], stride: usize) -> Option<Model> {
    let count = |i: usize| near[i - 1] + near[i] + near[i + 1];
    let i = (2..160).max_by_key(|&j| count(j))?;
    if count(i) < 10 * stride || count(i) < 3 * count(i + 6) { return None; }
    let shoulders: usize = (4..=18).map(|j| near[i+j] + if i >= j { near[i-j] } else { 0 }).sum();
    if 10 * count(i) < 7 * shoulders { return None; }
    let top = peak * (1.0 - (i as f64 + 0.5) / 1024.0);
    let mut crosses = 0;
    let mut run = 0;
    let mut before = 0.0;
    let mut local = 0;
    let mut longest = 0;
    for &a in x {
        let d = a.abs() - top;
        if d.abs() < 0.02 * top {
            if run > 0 && d * before < 0.0 {
                crosses += 1;
                local += 1;
                longest = longest.max(local);
            }
            run += 1;
        } else {
            run = 0;
            local = 0;
        }
        before = d;
    }
    (crosses >= 6 && longest >= 4).then_some(Model::Ring { min: top * 0.986, max: top * 1.04 })
}

const M: usize = 1024;
const ORDER: usize = 12;
const KNEES: [f64; 11] = [0.0, 0.30, 0.45, 0.54, 0.61, 0.67, 0.73, 0.79, 0.85, 0.90, 0.94];
const FRACTIONS: [f64; 8] = [0.9998, 0.998, 0.99, 0.97, 0.93, 0.86, 0.76, 0.61];

/// Fit an AR error filter once per frame. Return the autocorrelation of that
/// filter, i.e. one row of the normal matrix for the prediction error.
// SOURCE: common | Yule-Walker equations, Levinson-Durbin recursion
fn precision(v: &[f64]) -> [f64; ORDER + 1] {
    let mut r = [0.0; ORDER + 1];
    for (k, x) in r.iter_mut().enumerate() {
        *x = dot(&v[k..], &v[..M-k]);
    }
    let mut err = r[0] * (1.0 + 1e-9) + 1e-12;
    let mut a = [0.0; ORDER + 1];
    a[0] = 1.0;
    for m in 1..=ORDER {
        let coeff = -(0..m).map(|k| a[k] * r[m-k]).sum::<f64>() / err;
        let prev = a;
        for k in 1..=m { a[k] += coeff * prev[m-k]; }
        err *= 1.0 - coeff * coeff;
    }
    std::array::from_fn(|k| dot(&a[k..], &a[..ORDER+1-k]))
}

fn rounded(x: &[f64], peak: f64) -> Model {
    // Score the strongest frames, with a fixed work limit even on a whole side
    // cut at one level. Rank by peak in the middle half of each window.
    const LIMIT: usize = 12;
    let mut best = [(0.0, 0); LIMIT];
    for p in (0..=x.len()-M).step_by(M/2) {
        let v = &x[p+M/4..p+3*M/4];
        let hi = v.iter().fold(0.0_f64, |m, a| m.max(a.abs()));
        if hi < 0.80 * peak || hi <= best[0].0 { continue; }
        best[0] = (hi, p);
        for j in 1..LIMIT {
            if best[j].0 >= best[j-1].0 { break; }
            best.swap(j, j-1);
        }
    }
    if best[LIMIT-1].0 < peak * 0.98 { return Model::None; }
    let mut scores = [[0.0; FRACTIONS.len()]; KNEES.len()];
    let mut mass = 0.0;
    let window: [f64; M] = std::array::from_fn(|i| {
        let a = std::f64::consts::PI * (i as f64 + 0.5) / M as f64;
        a.sin().powi(2)
    });
    for (hi, p) in best {
        if hi == 0.0 { continue; }
        let f = &x[p..p+M];
        let y: [f64; M] = std::array::from_fn(|i| f[i] / peak);
        let z: [f64; M] = std::array::from_fn(|i| y[i] * window[i]);
        let q = precision(&z);
        let mut gradient = [0.0; M];
        let mut energy = 0.0;
        let mut hits = [0; M];
        let mut used = 0;
        for i in 0..M {
            let mut g = q[0] * z[i];
            for d in 1..=ORDER {
                g += q[d] * (if i >= d { z[i-d] } else { 0.0 } + if i+d < M { z[i+d] } else { 0.0 });
            }
            gradient[i] = g;
            energy += z[i] * g;
            if y[i].abs() > 0.30 {
                hits[used] = i;
                used += 1;
                if y[i].abs() > 0.9 { mass += window[i].powi(2); }
            }
        }
        let floor = M as f64 * 1e-11 * q[0];
        if energy <= floor { continue; }
        // For a candidate inverse d = restored - observed, the new prediction
        // energy is E + 2 d'Qz + d'Qd. Only the changed positions contribute.
        for (row, &k) in scores.iter_mut().zip(&KNEES) {
            for (s, &fraction) in row.iter_mut().zip(&FRACTIONS) {
                let radius = (1.0 - k) / fraction;
                let mut jac = 0.0;
                let mut delta = 0.0;
                let mut change = [0.0; M + ORDER];
                for &i in &hits[..used] {
                    let u = (y[i].abs() - k) / radius;
                    if u <= 0.0 { continue; }
                    let d = (u.atanh() - u) * radius * window[i] * y[i].signum();
                    change[i + ORDER] = d;
                    let mut g = gradient[i];
                    for j in 1..=ORDER { g += q[j] * change[i + ORDER - j]; }
                    delta += d * (2.0 * g + q[0] * d);
                    jac -= window[i].powi(2) * (-u*u).ln_1p();
                }
                let ratio = (energy + delta + floor) / (energy + floor);
                *s += jac - (3.0 * M as f64 / 16.0) * ratio.max(1e-8).ln();
            }
        }
    }
    let mut fit = (0.0, 0.0, 0.0);
    for (&k, row) in KNEES.iter().zip(scores) {
        for (&frac, score) in FRACTIONS.iter().zip(row) {
            if score > fit.0 { fit = (score, k, frac); }
        }
    }
    let (evidence, k, frac) = fit;
    if evidence < 28.0 + 0.12 * mass || !(0.45..=0.90).contains(&k) || frac < 0.76 || mass < 2.5 {
        return Model::None;
    }
    Model::Soft {
        knee: k * peak,
        radius: (1.0 - k) * peak / frac,
        score: (0.55 + 0.4 * evidence / (evidence + 100.0)) as f32,
    }
}
