// SPDX-License-Identifier: MIT
//! From measurements of a headphone to at most ten sections that keep the loudness of music.
//!
//! First the part of the measurements that also holds for another ear, by the same kind of estimate as in [`crate::headphone`], with sizes
//! of its own. Then sections are fitted to it, narrow ones only where measurements agree.
// SOURCE: common | best linear estimate of a random curve (ordinary kriging); matching pursuit
// SOURCE: own | sizes and widths of what varies, limits of Q, the most boost: design/level_kept_fit.py; docs/dsp/stage-notes.md "The correction that keeps the level"
use crate::biquad::Biquad;
use crate::correction::Measured;
use crate::section::{Curve, Kind, Section, Width};
use crate::{Result, err, from_db};
use std::f64::consts::{FRAC_1_SQRT_2, PI, TAU};

const N: usize = 241;
type Grid = [f64; N];

fn check(m: &Measured) -> Result<()> {
    let n = m.hz.len();
    if !(2..=100_000).contains(&n)
        || m.db.len() != n
        || m.db.iter().any(|x| x.abs() > 200.0 || !x.is_finite())
        || m.hz.iter().any(|x| !(0.01..=1e6).contains(x))
        || m.hz.windows(2).any(|p| p[1] <= p[0])
        || m.hz[0] > 100.0 || m.hz[n - 1] < 6000.0
        || m.degrees.as_ref().is_some_and(|p| p.len() != n || p.iter().any(|x| !x.is_finite()))
    {
        return err("this correction needs rising frequencies spanning at least 100 to 6000 Hz, finite levels within +/-200 dB and 2 to 100000 rows");
    }
    Ok(())
}

fn at(m: &Measured, f: f64) -> f64 {
    let j = m.hz.partition_point(|&h| h < f);
    if j == 0 { return m.db[0]; }
    if j == m.hz.len() { return m.db[j - 1]; }
    let t = ((f - m.hz[j - 1]) / m.hz[j - 1]).ln_1p() / ((m.hz[j] - m.hz[j - 1]) / m.hz[j - 1]).ln_1p();
    m.db[j - 1] + t * (m.db[j] - m.db[j - 1])
}

fn dot(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

// Common covariance C, observation covariance V. Solve V for the data
// and for 1 together. The arbitrary microphone offset gets a flat prior.
fn estimate(f: &Grid, curves: &[Measured], target: Option<&Measured>) -> Grid {
    let count = curves.len() as f64;
    let mut v = vec![[0.; N]; N];
    let mut common = vec![[0.; N]; N];
    let mut y: Grid = f.map(|x| curves.iter().map(|m| at(m, x)).sum::<f64>() / count - target.map_or(0., |m| at(m, x)));
    // Missing points are predictions only. Repeating the last row
    // would turn a notch near the edge into a full treble shelf.
    let observed = f.map(|x| curves.iter().chain(target).all(|m| {
        x >= m.hz[0] * (1. - 1e-12) && x <= m.hz[m.hz.len() - 1] * (1. + 1e-12)
    }));
    let mut ones = [1.; N];
    for i in 0..N {
        if !observed[i] {
            y[i] = 0.;
            ones[i] = 0.;
        }
    }
    let fade = |x: f64, lo: f64, hi: f64| {
        let t = ((x / lo).ln() / (hi / lo).ln()).clamp(0., 1.);
        t * t * (3. - 2. * t)
    };
    let fine = f.map(|x| 1. - fade(x, 4000., 7000.));
    let ear = f.map(|x| fade(x, 2300., 8500.));
    let seal = f.map(|x| 1. / (1. + (x / 105.).powi(3)));
    for i in 0..N {
        for j in 0..=i {
            let d = (f[i] / f[j]).log2();
            let k = |scale: f64| (-0.5 * (d / scale).powi(2)).exp();
            let c = 2.5_f64.powi(2) * k(0.87) + (1. + fine[i]) * (1. + fine[j]) * k(0.30)
                  + fine[i] * fine[j] * 0.85_f64.powi(2) * k(0.103);
            common[i][j] = c;
            common[j][i] = c;
            if !observed[i] || !observed[j] {
                if i == j { v[i][j] = 1.; }
                continue;
            }
            let noise = 3. * seal[i] * seal[j] + (0.48 + 1.3 * ear[i]) * (0.48 + 1.3 * ear[j]) * k(0.48)
                        + (0.12 + 3. * ear[i]) * (0.12 + 3. * ear[j]) * k(0.132);
            // Cholesky factor on the lower triangle. The white floor
            // keeps all pivots positive even for identical measurements.
            let a = c + noise / count - dot(&v[i][..j], &v[j][..j]);
            v[i][j] = if i == j { (a + 0.22_f64.powi(2)).sqrt() } else { a / v[j][j] };
        }
    }
    for b in [&mut y, &mut ones] {
        for i in 0..N {
            b[i] = (b[i] - dot(&v[i][..i], &b[..i])) / v[i][i];
        }
        for i in (0..N).rev() {
            b[i] /= v[i][i];
            for j in 0..i { b[j] -= v[i][j] * b[i]; }
        }
    }
    let offset = y.iter().sum::<f64>() / ones.iter().sum::<f64>();
    for i in 0..N { y[i] -= offset * ones[i]; }
    std::array::from_fn(|i| -dot(&common[i], &y))
}

// At a peak z = Q²(t - 1/t)², at a Butterworth low shelf z = t⁴,
// t = ratio of prewarped frequencies. In both cases the EXACT dB
// response is 10 log10((z+A)/(z+1/A)), A = 10^(gain/20).
struct Band {
    kind: Kind, hz: f64, q: f64,
    z: Grid, slope: Grid, norm: f64,
}

/// How much an error counts at a frequency.
// SOURCE: public | threshold in quiet: E. Terhardt 1979; the least step of level: W. Jesteadt and others 1977; both as in
// docs/research/dsp/05-psychoacoustics-audibility/hearing-limits-and-ultrasound.md sections 1 and 8
// SOURCE: own | 50 dB SPL in a third of an octave, as in pink noise of 65 dB SPL
fn sensitivity(hz: f64) -> f64 {
    let x = hz / 1000.;
    let threshold = 3.64 * x.powf(-0.8) - 6.5 * (-0.6 * (x - 3.3).powi(2)).exp() + 0.001 * x.powi(4);
    let sensation = (50. - threshold).max(0.);
    let jnd = 10. * (1. + 0.463 * 10f64.powf(-0.0072 * sensation)).log10();
    (0.8 / jnd).powi(2)
}

fn fit(f: &Grid, goal: &Grid, rate: f64) -> Result<Vec<Biquad>> {
    // Weighted matching pursuit on the zero-gain derivatives.
    // Refit with the actual dB curves after each choice. Limit Q where
    // measurements stop agreeing. A constant is free (level matched later).
    let w = f.map(sensitivity);
    let sum = w.iter().sum::<f64>();
    let center = |y: &mut Grid| {
        let m = dot(y, &w) / sum;
        for v in y { *v -= m; }
    };
    let warp = f.map(|x| (PI * x / rate).tan());
    let mut bands = Vec::new();
    const RIDGE: f64 = 0.035;
    for j in (0..N).step_by(2) {
        let hz = f[j];
        if hz > 12000. { break; }
        for q in [0., 0.65, 1.2, 2.1, 3.4, 5.] {
            if (hz > 5300. && q > 1.2) || (hz > 3500. && q > 2.1) || (hz > 2000. && q > 3.4) { continue; }
            let kind = if q == 0. { Kind::LowShelf } else { Kind::Peak };
            let z = warp.map(|u| {
                let t = u / warp[j];
                if q == 0. { t.powi(4) } else { (q * (t - 1. / t)).powi(2) }
            });
            let mut slope = z.map(|z| 1. / (1. + z));
            center(&mut slope);
            let norm = dot(&slope.map(|v| v * v), &w) + RIDGE;
            bands.push(Band { kind, hz, q: if q == 0. { FRAC_1_SQRT_2 } else { q }, z, slope, norm });
        }
    }
    let mut residual = *goal;
    center(&mut residual);
    let mut selected: Vec<(Band, f64)> = Vec::new();
    for _ in 0..10 {
        let wr: Grid = std::array::from_fn(|i| residual[i] * w[i]);
        let score = |b: &Band| dot(&b.slope, &wr).powi(2) / b.norm;
        let (index, best) = bands.iter().enumerate().map(|(i, b)|(i, score(b))).max_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
        if best < 0.01 { break; }
        selected.push((bands.swap_remove(index), 0.));
        for _ in 0..6 {
            for (b, g) in selected.iter_mut().rev() {
                let old = from_db(*g);
                let delta = (dot(&b.slope, &std::array::from_fn::<_, N, _>(|i| w[i] * residual[i])) - RIDGE * *g) / b.norm;
                *g = (*g + delta).clamp(-10., 10.);
                let new = from_db(*g);
                for (r, &z) in residual.iter_mut().zip(&b.z) {
                    *r -= 10. * (((z + new) * (z + 1. / old)) / ((z + old) * (z + 1. / new))).log10();
                }
                center(&mut residual);
            }
        }
    }
    selected.into_iter().map(|(b, g)| {
        let s = Section::new(b.kind, b.hz, Width::Q(b.q), g)?.design(rate, Curve::Bilinear)?[0];
        if !s.is_minimum_phase() { return err("could not fit a stable headphone filter"); }
        Ok(s)
    }).collect()
}

pub(super) fn design(rate: u32, curves: &[Measured], target: Option<&Measured>) -> Result<Vec<Biquad>> {
    if curves.len() > 16 || (curves.is_empty() && target.is_some()) {
        return err("1 to 16 measurements of the headphone are needed");
    }
    if curves.is_empty() { return Ok(vec![]); }
    for m in curves.iter().chain(target) { check(m)?; }
    let top = (0.46 * rate as f64).min(20000.);
    let f: Grid = std::array::from_fn(|i| 20. * (top / 20.).powf(i as f64 / (N - 1) as f64));
    let y = estimate(&f, curves, target);
    let weights = f.map(super::k_power);
    // Choose the arbitrary offset so that clipping the request itself
    // already gives unity K-weighted pink energy. Monotone in the offset.
    let mut lo = -1000.;
    let mut hi = 1000.;
    for _ in 0..36 {
        let offset = (lo + hi) * 0.5;
        if dot(&weights, &y.map(|v| from_db(2. * (v - offset).clamp(-10., 4.)) - 1.)) > 0. { lo = offset; } else { hi = offset; }
    }
    fit(&f, &y.map(|v| (v - hi).clamp(-10., 4.)), rate as f64)
}

pub(super) fn response(eq: &[Biquad], rate: u32, hz: f64) -> f64 {
    let w = TAU * hz / rate as f64;
    eq.iter().map(|s| s.response(w).norm()).product()
}
