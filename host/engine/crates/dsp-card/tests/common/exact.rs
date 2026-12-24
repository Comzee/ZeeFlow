// SPDX-License-Identifier: MIT
//! Convolution sums in about 106 bits, as the truth to measure against.

/// Sum of a[i] * b[i], with every rounding error carried along in a second number.
// SOURCE: public | Ogita, Rump, Oishi, "Accurate Sum and Dot Product", SIAM J. Sci. Comput. 26 (2005), algorithm Dot2
// SOURCE: common | error-free sum (Knuth) and product by fused multiply-add
pub fn dot(pairs: impl Iterator<Item = (f64, f64)>) -> (f64, f64) {
    let (mut sum, mut rest) = (0.0f64, 0.0f64);
    for (a, b) in pairs {
        let p = a * b;
        let p_rest = a.mul_add(b, -p);
        let t = sum + p;
        let z = t - sum;
        rest += ((sum - (t - z)) + (p - z)) + p_rest;
        sum = t;
    }
    (sum, rest)
}

/// Output sample `m` of `x` through `taps` at ratio up/down, as an unevaluated sum of two numbers.
pub fn output(x: &[f64], taps: &[f64], up: usize, down: usize, m: usize) -> (f64, f64) {
    let t = m * down;
    let (first, last) = ((t + 1).saturating_sub(taps.len()).div_ceil(up), (t / up).min(x.len() - 1));
    dot((first..=last).map(|i| (taps[t - i * up], x[i])))
}

/// got - exact, right even when they agree in all 53 bits.
pub fn error(got: f64, exact: (f64, f64)) -> f64 { (got - exact.0) - exact.1 }
