// SPDX-License-Identifier: MIT
//! From a short description of a loop to its coefficients: zeros, poles, strength, and the integrator chain that realises them.
//!
//! Everything is worked out in `delta = z - 1`, where the poles and zeros of a heavily oversampled loop are small numbers instead of
//! numbers close to one, so that nothing cancels. SOURCE: common | delta-operator form (Middleton and Goodwin, 1986)

use std::f64::consts::PI;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Complex { re: f64, im: f64 }
impl Complex {
    fn new(re: f64, im: f64) -> Self { Complex { re, im } }
    fn mul(self, o: Self) -> Self { Complex::new(self.re * o.re - self.im * o.im, self.re * o.im + self.im * o.re) }
    fn sub(self, o: Self) -> Self { Complex::new(self.re - o.re, self.im - o.im) }
    fn add(self, o: Self) -> Self { Complex::new(self.re + o.re, self.im + o.im) }
    fn scale(self, k: f64) -> Self { Complex::new(self.re * k, self.im * k) }
    fn norm2(self) -> f64 { self.re * self.re + self.im * self.im }
    fn div(self, o: Self) -> Self { self.mul(Complex::new(o.re, -o.im)).scale(1.0 / o.norm2()) }
}

/// A finished loop filter for order `n` (5 or 7), a chain of one integrator and `n / 2` resonators:
/// `weights` sum the states into the quantiser input, `gains` tune the resonators.
#[derive(Clone, Debug, PartialEq)]
pub struct Loop {
    pub order: usize,
    pub weights: Vec<f64>,
    pub gains: Vec<f64>,
    /// Highest gain of the noise transfer function (at half the sampling rate).
    pub peak_gain: f64,
}

/// Angles (radians per sample) of the zeros that are not at DC, for a quiet band from DC to `band` (cycles per sample).
/// SOURCE: public | R. Schreier, "The Delta-Sigma Toolbox" manual 7.3 (2009), synthesizeNTF with optimised zeros; docs/research/dsp/07-delta-sigma-dsd/theory-linear-model-and-sqnr.md section 3:
/// the noise power in the band is least with the zeros at the roots of the Legendre polynomial of the loop's order
pub fn zero_angles(order: usize, band: f64) -> Vec<f64> {
    // SOURCE: common | Legendre polynomial and its derivative by recurrence, for Newton's method
    let p = |x: f64| {
        let (mut a, mut b) = (1.0, x);
        for k in 2..=order { let c = ((2 * k - 1) as f64 * x * b - (k - 1) as f64 * a) / k as f64; a = b; b = c; }
        (b, order as f64 * (x * b - a) / (x * x - 1.0))
    };
    (0..order / 2).rev().map(|i| {
        // SOURCE: common | Tricomi's first guess for Legendre roots
        let mut x = (PI * (i as f64 + 0.75) / (order as f64 + 0.5)).cos();
        for _ in 0..8 { let (v, d) = p(x); x -= v / d; }
        2.0 * PI * band * x
    }).collect()
}

/// Poles as `z - 1`: those of a Butterworth filter with the given corner (cycles per sample), their angles drawn towards the real axis by `damping`:
/// 1 is Butterworth, 0 puts all poles in one place. SOURCE: own | docs/dsp/dsd-compensated-notes.md "Pole damping"
fn poles(order: usize, corner: f64, damping: f64) -> Vec<Complex> {
    // SOURCE: common | Butterworth prototype, high-pass by 1/s, bilinear transform with pre-warping
    let wc = (PI * corner).tan();
    (0..order).map(|k| {
        let away = PI * (2 * k + order + 1) as f64 / (2 * order) as f64 - PI;
        let s = Complex::new(-(away * damping).cos(), (away * damping).sin()).scale(wc);
        s.scale(2.0).div(Complex::new(1.0, 0.0).sub(s))
    }).collect()
}

/// Noise transfer function at `f` cycles per sample.
fn ntf(f: f64, zeros: &[f64], poles: &[Complex]) -> Complex {
    let (s, c) = (PI * f).sin_cos();
    let d = Complex::new(-2.0 * s * s, 2.0 * s * c); // z - 1 on the unit circle, without cancellation
    let one_plus = d.add(Complex::new(1.0, 0.0));
    let num = zeros.iter().fold(d, |a, t| a.mul(d.mul(d).add(one_plus.scale(resonator(*t)))));
    poles.iter().fold(num, |a, p| a.div(d.sub(*p)))
}

/// `2 - 2 cos(angle)`: the feedback that puts a resonator's poles exactly on the unit circle.
/// SOURCE: public | R. Schreier, lecture slides "Higher-order delta-sigma modulators"; docs/research/dsp/07-delta-sigma-dsd/theory-linear-model-and-sqnr.md section 3: one delaying and one non-delaying integrator, cos(angle) = 1 - g/2
fn resonator(angle: f64) -> f64 { let s = (angle / 2.0).sin(); 4.0 * s * s }

/// Risbo's `A_min`: the least power gain of the noise transfer function over all quantiser gains `K` for which the loop is stable. Infinite if there is none.
/// SOURCE: public | L. Risbo, "Sigma-Delta Modulators: Stability Analysis and Optimization", PhD thesis, DTU 1994, eqs 6.3 and 6.9, https://orbit.dtu.dk/files/5274022/Binder1.pdf ; docs/research/dsp/07-delta-sigma-dsd/stability-prediction.md section 1
fn least_noise_gain(zeros: &[f64], poles: &[Complex]) -> f64 {
    const POINTS: usize = 1500;
    let n: Vec<Complex> = (0..POINTS).map(|i| ntf((i as f64 + 0.5) / (2 * POINTS) as f64, zeros, poles)).collect();
    let mut best = f64::INFINITY;
    // SOURCE: own | docs/dsp/dsd-compensated-notes.md "Stability": the minimum lies between K = 0.67 and 0.87 for every loop in the catalogue; ten times finer steps and four times the points change it by 0.0003
    let mut k = 0.5;
    while k < 1.6 {
        let (mut log, mut power) = (0.0, 0.0);
        for v in &n {
            let d = Complex::new(k, 0.0).add(v.scale(1.0 - k)).norm2();
            log += d.ln();
            power += v.norm2() / d;
        }
        // SOURCE: common | Jensen's formula: the mean log magnitude is zero when every root lies inside the unit circle, i.e. when the loop is stable at this gain
        if (log / POINTS as f64).abs() < 0.004 { best = best.min(power / POINTS as f64); }
        k *= 1.02;
    }
    best
}

impl Loop {
    /// `zeros`: where the noise is nil, radians per sample, two or three of them ([`zero_angles`]); one more lies at 0 Hz. `strength`: the noise gain
    /// `A_min` to run at; larger is quieter in the band and stable over a smaller range. `damping`: 1 for Butterworth poles; less forgets errors sooner
    /// and is quieter from 100 to 200 kHz.
    pub fn design(zeros: &[f64], strength: f64, damping: f64) -> Loop {
        assert!(zeros.len() == 2 || zeros.len() == 3, "orders 5 and 7 only");
        let order = 2 * zeros.len() + 1;
        let highest = zeros.iter().fold(0.0, |a: f64, b| a.max(*b)) / (2.0 * PI);
        // SOURCE: own | docs/dsp/dsd-compensated-notes.md "Stability": strength, not peak gain, fixes the stable range whatever the order and band
        // SOURCE: common | bisection on the corner frequency, to 1 part in 10^7
        let (mut lo, mut hi) = (highest * 0.5, 0.2f64);
        for _ in 0..26 {
            let mid = (lo * hi).sqrt();
            if least_noise_gain(zeros, &poles(order, mid, damping)) < strength { lo = mid } else { hi = mid }
        }
        Loop::from_poles(zeros, &poles(order, (lo * hi).sqrt(), damping))
    }

    /// The loop with these zeros (as in [`design`](Loop::design)) and poles: one on the real axis, the others in pairs, each a radius and an angle in radians per sample.
    pub fn placed(zeros: &[f64], real: f64, pairs: &[(f64, f64)]) -> Loop {
        assert!((zeros.len() == 2 || zeros.len() == 3) && pairs.len() == zeros.len(), "orders 5 and 7 only");
        // z - 1 of a pole at `radius` and `angle`, without cancellation
        let pole = |radius: f64, angle: f64| { let s = (angle / 2.0).sin(); Complex::new((radius - 1.0) - 2.0 * radius * s * s, radius * angle.sin()) };
        let p: Vec<Complex> = std::iter::once(Complex::new(real - 1.0, 0.0)).chain(pairs.iter().flat_map(|&(r, a)| [pole(r, a), pole(r, -a)])).collect();
        Loop::from_poles(zeros, &p)
    }

    fn from_poles(zeros: &[f64], poles: &[Complex]) -> Loop {
        let (weights, gains) = chain(zeros, poles);
        Loop { order: poles.len(), weights, gains, peak_gain: ntf(0.5, zeros, poles).norm2().sqrt() }
    }

    /// Gain in dB from the quantiser's error to the output at `f` cycles per sample, worked out from the finished coefficients: `1 / (1 + H)` with `H` the chain's response.
    pub fn noise_db(&self, f: f64) -> f64 {
        let (s, c) = (PI * f).sin_cos();
        let d = Complex::new(-2.0 * s * s, 2.0 * s * c);
        let z = d.add(Complex::new(1.0, 0.0));
        let mut feed = Complex::new(1.0, 0.0).div(d);
        let mut sum = feed.scale(self.weights[0]).add(Complex::new(1.0, 0.0));
        for (w, g) in self.weights[1..].chunks_exact(2).zip(&self.gains) {
            let into = feed.div(d.mul(d).add(z.scale(*g)));
            feed = into.mul(z);
            sum = sum.add(into.mul(d).scale(w[0])).add(feed.scale(w[1]));
        }
        -10.0 * sum.norm2().log10()
    }
}

/// Coefficients of the chain whose transfer function is `1 / NTF - 1`.
///
/// SOURCE: public | the feed-forward chain of integrators with local resonators (CIFF/CRFF) is the standard form: R. Schreier, "The Delta-Sigma Toolbox" manual 7.3 (2009), realizeNTF
/// SOURCE: own | docs/dsp/dsd-compensated.md "The loop": the weights by comparing coefficients in `delta`
fn chain(zeros: &[f64], poles: &[Complex]) -> (Vec<f64>, Vec<f64>) {
    let n = poles.len();
    let gains: Vec<f64> = zeros.iter().map(|t| resonator(*t)).collect();
    let e = poles.iter().map(|p| p.norm2().sqrt()).fold(0.0, f64::max); // delta = e * s keeps all numbers near one
    let times = |a: &[f64], b: &[f64]| { let mut r = vec![0.0; a.len() + b.len() - 1]; for (i, x) in a.iter().enumerate() { for (j, y) in b.iter().enumerate() { r[i + j] += x * y; } } r };
    let resonances: Vec<[f64; 3]> = gains.iter().map(|g| [g / (e * e), g / e, 1.0]).collect();
    let all_from = |j: usize| resonances[j..].iter().fold(vec![1.0], |a, d| times(&a, d));
    // numerator wanted: poles' polynomial minus zeros' polynomial
    let p = poles.iter().fold(vec![Complex::new(1.0, 0.0)], |a, p| {
        let mut r = vec![Complex::new(0.0, 0.0); a.len() + 1];
        for (i, x) in a.iter().enumerate() { r[i + 1] = r[i + 1].add(*x); r[i] = r[i].sub(x.mul(p.scale(1.0 / e))); }
        r
    });
    let z = times(&[0.0, 1.0], &all_from(0));
    let mut rows: Vec<Vec<f64>> = (0..n).map(|i| { let mut r = vec![0.0; n + 1]; r[n] = p[i].re - z[i]; r }).collect();
    // numerator each state adds, over the common denominator: the integrator, then (delta, 1 + delta) of every resonator
    let mut columns = vec![all_from(0)];
    let mut lead = vec![1.0];
    for j in 0..gains.len() {
        let rest = times(&lead, &all_from(j + 1));
        columns.push(times(&rest, &[0.0, 1.0]));
        lead = times(&lead, &[1.0, e]);
        columns.push(times(&rest, &[1.0, e]));
    }
    for (c, col) in columns.iter().enumerate() { for (r, v) in col.iter().take(n).enumerate() { rows[r][c] = *v; } }
    let s = solve(rows);
    (s.iter().enumerate().map(|(i, v)| v * e.powi(i as i32 + 1)).collect(), gains)
}

/// Solves a linear system given as rows with the right-hand side last. SOURCE: common | Gaussian elimination with row pivoting
pub fn solve(mut m: Vec<Vec<f64>>) -> Vec<f64> {
    let n = m.len();
    for c in 0..n {
        let best = (c..n).fold(c, |b, r| if m[r][c].abs() > m[b][c].abs() { r } else { b });
        m.swap(c, best);
        for r in c + 1..n {
            let f = m[r][c] / m[c][c];
            for k in c..=n { let v = m[c][k]; m[r][k] -= f * v; }
        }
    }
    let mut x = vec![0.0; n];
    for r in (0..n).rev() { x[r] = (m[r][n] - (r + 1..n).map(|k| m[r][k] * x[k]).sum::<f64>()) / m[r][r]; }
    x
}
