// SPDX-License-Identifier: MIT
//! How often somebody is right who hears a difference of a given size.

/// The normal distribution's sum up to `x`.
fn below(x: f64) -> f64 {
    if x.abs() > 8.0 {
        return if x > 0.0 { 1.0 } else { 0.0 };
    }
    // x + x^3/3 + x^5/(3 5) + ...
    let (mut term, mut sum, mut n) = (x, x, 1.0);
    while term.abs() > 1e-17 * sum.abs() {
        n += 2.0;
        term *= x * x / n;
        sum += term;
    }
    0.5 + sum * (-0.5 * x * x).exp() / std::f64::consts::TAU.sqrt()
}

/// The share of right answers in ABX for a listener to whom the two lie `d` apart, in units of what their own hearing wavers by (d'): 0.5 for 0,
/// 0.60 for 1, 0.79 for 2.
// SOURCE: public | the rule of independent observations for ABX: Macmillan and Creelman, Detection Theory, 2nd ed. 2005, chapter 9
pub fn expected_share(d: f64) -> f64 {
    let d = if d > 0.0 { d } else { 0.0 };
    let (one, two) = (below(d / 2f64.sqrt()), below(d / 2.0));
    one * two + (1.0 - one) * (1.0 - two)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn as_in_the_tables() {
        // scipy.stats.norm.cdf
        for (x, want) in [(0.0, 0.5), (1.0, 0.8413447460685429), (-1.96, 0.024997895148220435), (4.0, 0.9999683287581669)] {
            assert!((below(x) - want).abs() < 1e-12, "{x}");
        }
        for (d, want) in [(0.0, 0.5), (1.0, 0.599656), (2.0, 0.787651), (100.0, 1.0), (f64::NAN, 0.5)] {
            assert!((expected_share(d) - want).abs() < 1e-5, "{d}: {}", expected_share(d));
        }
    }
}
