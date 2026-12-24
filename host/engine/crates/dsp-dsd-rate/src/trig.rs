// SPDX-License-Identifier: MIT
//! Sine and cosine for the design routines, from additions and multiplications only.
//!
//! The system's `sin` may differ in the last bit from one C library to the next; these cannot, so every machine
//! builds the same tables, bit for bit.

/// sin(x) for |x| <= pi/2, good to about one unit in the last place.
// SOURCE: common | Taylor series of the sine, summed by Horner's rule; the first term left out is x^27/27! < 2e-23
pub(crate) fn sin(x: f64) -> f64 {
    debug_assert!(x.abs() <= 1.5708);
    let x2 = x * x;
    let mut tail = 0.0;
    for k in (1..=12).rev() {
        let n = 2.0 * k as f64;
        tail = -(1.0 + tail) * x2 / (n * (n + 1.0));
    }
    x + x * tail
}

/// cos(x) for |x| <= pi, within 1e-15.
// SOURCE: common | half-angle identity cos x = 1 - 2 sin^2(x/2)
pub(crate) fn cos(x: f64) -> f64 {
    let s = sin(0.5 * x);
    1.0 - 2.0 * s * s
}

#[cfg(test)]
mod tests {
    #[test]
    fn agrees_with_the_system() {
        for i in -1000..=1000 {
            let x = i as f64 * 1.57e-3;
            assert!((super::sin(x) - x.sin()).abs() <= 2.3e-16, "sin {x}");
            assert!((super::cos(2.0 * x) - (2.0 * x).cos()).abs() <= 1e-15, "cos {}", 2.0 * x);
        }
    }
}
