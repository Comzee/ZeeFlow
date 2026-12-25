// SPDX-License-Identifier: MIT
//! The part of a normal distribution above a bound: how high and how wide it is.

/// Mean of a standard normal cut to values above `a`: phi(a) / (1 - Phi(a)). From a table with its exact slope, error under 1e-7.
// SOURCE: common | truncated normal moments; slope of the hazard h' = h (h - a); Hermite interpolation
pub struct Hazard {
    table: Vec<f64>,
}

const LOW: f64 = -9.0;
const HIGH: f64 = 12.0;
const STEP: f64 = 1.0 / 32.0;

impl Default for Hazard {
    fn default() -> Self {
        let n = ((HIGH - LOW) / STEP) as usize + 2;
        Hazard { table: (0..n).map(|i| exact(LOW + i as f64 * STEP)).collect() }
    }
}

impl Hazard {
    pub fn at(&self, a: f64) -> f64 {
        if a <= LOW {
            return 0.0;
        }
        if !(a < HIGH) {
            let q = 1.0 / (a * a);
            return a * (1.0 + q * (1.0 - q * (2.0 - 10.0 * q)));
        }
        let p = (a - LOW) / STEP;
        let i = p as usize;
        let (t, at) = (p - i as f64, LOW + i as f64 * STEP);
        let (h0, h1) = (self.table[i], self.table[i + 1]);
        let (d0, d1) = (STEP * h0 * (h0 - at), STEP * h1 * (h1 - at - STEP));
        let (c, d) = (3.0 * (h1 - h0) - 2.0 * d0 - d1, 2.0 * (h0 - h1) + d0 + d1);
        h0 + t * (d0 + t * (c + t * d))
    }
}

/// SOURCE: common | series of the normal integral for small a, continued fraction of Mills' ratio for large, Abramowitz & Stegun 26.2.11, 26.2.14
fn exact(a: f64) -> f64 {
    if a > 2.0 {
        return 1.0 / (1..200).rev().fold(0.0, |tail, k| 1.0 / (a + k as f64 * tail)).max(1e-300);
    }
    let phi = (-0.5 * a * a).exp() / (2.0 * std::f64::consts::PI).sqrt();
    let (mut term, mut sum, mut k) = (a, a, 1.0);
    while term.abs() > 1e-18 * sum.abs() && k < 400.0 {
        k += 2.0;
        term *= a * a / k;
        sum += term;
    }
    phi / (0.5 - phi * sum)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_agrees_with_integration() {
        let h = Hazard::default();
        for a in [-8.7, -3.0, -1.01, 0.0, 0.33, 1.999, 2.001, 4.44, 11.9, 12.1, 30.0f64] {
            // direct sum of the density over 40 / max(a, 1) above a, relative to its value at a
            let (n, reach) = (400_000, 40.0 / a.max(1.0) + (-a).max(0.0));
            let d = reach / n as f64;
            let w = |t: f64| (-(a * t + 0.5 * t * t)).exp();
            let sum: f64 = d * ((1..n).map(|i| w(i as f64 * d)).sum::<f64>() + 0.5 * (1.0 + w(reach)));
            assert!((h.at(a) * sum - 1.0).abs() < 1e-6 || h.at(a) < 1e-15, "{a}: {} {}", h.at(a), 1.0 / sum);
        }
        assert!(h.at(1e200).is_finite() && h.at(f64::NEG_INFINITY) == 0.0);
    }
}
