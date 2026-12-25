// SPDX-License-Identifier: MIT
//! From a target to the error filter.
//!
//! Of all filters 1 + h1/z + ... + h16/z^16 whose noise in all, 1 + sum h^2, is at most `most`, find the one with the least mean of
//! noise power over mask. Both are quadratic in h, so the problem is convex and has one answer: the normal equations of linear prediction
//! with a price on the diagonal, as high as the limit needs.
// SOURCE: public | least squares from a masking curve: W. Verhelst, D. De Koning, WASPAA 2001 (abstract, through docs/research/dsp/06-dither-
//         noise-shaping/noise-shaping-theory-and-limits.md section 5.2, where the link to linear prediction is worked out)
// SOURCE: public | the price on noise as such: S. Ohno et al. 2016, Theorem 1, same page section 8
// SOURCE: own | holding the noise in all to a fixed figure at every moment; it bounds the error for any music (`MOST_SUM`)

pub const ORDER: usize = 16;

/// Noise in all over that of white dither, dB, at 44.1 and 48, 88.2 and 96, 176.4 and 192 kHz.
// SOURCE: own | docs/dsp/dither-follow.md "How much noise in all": design/bounds.py part 2
const MOST_DB: [f64; 3] = [10.0, 8.0, 9.0];

/// sqrt(17 * 10): what 1 + sum |h| can reach at most with 10 dB of noise in all (Cauchy and Schwarz), and a little for the last digit.
pub const MOST_SUM: f64 = 13.0385;

/// `class`: 1, 2 or 4 times 44.1 or 48 kHz.
pub fn most(class: usize) -> f64 {
    10f64.powf(MOST_DB[class.ilog2() as usize] / 10.0)
}

/// Noise in all of a filter, dB over white dither.
pub fn noise_db(h: &[f64; ORDER]) -> f64 {
    10.0 * (1.0 + h.iter().map(|h| h * h).sum::<f64>()).log10()
}

/// The error filter for correlations `r` and a price, the first tap (1) included.
// SOURCE: common | the recursion of N. Levinson, 1946, and J. Durbin, 1960
fn levinson(r: &[f64; ORDER + 1], price: f64) -> [f64; ORDER + 1] {
    let mut a = [0.0; ORDER + 1];
    a[0] = 1.0;
    let mut error = r[0] * (1.0 + price);
    for m in 1..=ORDER {
        let k = -(0..m).map(|i| a[i] * r[m - i]).sum::<f64>() / error;
        let before = a;
        for i in 1..=m {
            a[i] += k * before[m - i];
        }
        error *= 1.0 - k * k;
    }
    a
}

/// `r`: the cosine transform of 1 / mask, up to a factor. `None` if it is no such thing.
pub fn filter(r: &[f64; ORDER + 1], most: f64) -> Option<[f64; ORDER]> {
    if !(r[0] > 0.0 && r[0].is_finite()) {
        return None;
    }
    let r = r.map(|v| v / r[0]);
    let mut found = None;
    // SOURCE: own | the noise in all falls as the price rises. 14 halvings of 2^-30 to 2^10 leave it within 0.02 dB of the limit
    let (mut low, mut high) = (2f64.powi(-30), 2f64.powi(10));
    for _ in 0..14 {
        let price = (low * high).sqrt();
        let a = levinson(&r, price);
        if a.iter().map(|a| a * a).sum::<f64>() <= most {
            (high, found) = (price, Some(a));
        } else {
            low = price; // also when it is no number
        }
    }
    let a = found.unwrap_or_else(|| levinson(&r, high));
    let ok = a.iter().map(|a| a * a).sum::<f64>() <= most;
    ok.then(|| std::array::from_fn(|i| a[i + 1]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_solves_the_equations() {
        let r: [f64; ORDER + 1] = std::array::from_fn(|k| 0.8f64.powi(k as i32) + 0.3 * (k as f64).cos());
        let (price, a) = (0.01, levinson(&r, 0.01));
        for row in 1..=ORDER {
            let left: f64 = (0..=ORDER).map(|c| a[c] * (r[row.abs_diff(c)] + if row == c { price * r[0] } else { 0.0 })).sum();
            assert!(left.abs() < 1e-12, "{row}: {left}");
        }
    }

    #[test]
    fn nonsense_has_no_filter() {
        for bad in [0.0, -1.0, f64::NAN, f64::INFINITY] {
            assert!(filter(&[bad; ORDER + 1], 10.0).is_none());
        }
        let mut r = [f64::NAN; ORDER + 1];
        r[0] = 1.0;
        assert!(filter(&r, 10.0).is_none());
    }

    #[test]
    fn white_asks_for_nothing() {
        let mut r = [0.0; ORDER + 1];
        r[0] = 3.0;
        assert_eq!(filter(&r, 10.0), Some([0.0; ORDER]));
    }
}
