// SPDX-License-Identifier: MIT
//! Roots of unity, correct to the last bit of a double and nearly so in double-double.
//!
//! Inaccurate roots are the one way to spoil a transform by orders of magnitude, so none here comes from a recurrence.
// SOURCE: public | M. Frigo, S. G. Johnson, "FFT accuracy benchmark comments", fftw.org/accuracy/comments.html

use crate::num::{Cx, Dd};

const ONE: Dd<f64> = Dd { hi: 1.0, lo: 0.0 };
/// 2 pi as a double-double.
// SOURCE: common | 2 pi rounded to 53 bits, and the rest rounded to 53 bits; checked with mpmath in design/constants.py
const TWO_PI: Dd<f64> = Dd { hi: 6.283185307179586, lo: 2.4492935982947064e-16 };

fn div(a: Dd<f64>, d: f64) -> Dd<f64> {
    // One step of long division: the second quotient digit comes from the exact remainder.
    // SOURCE: public | Joldes, Muller, Popescu 2017, Algorithm 15 (DWDivFP3), with fused multiply-add
    let q = a.hi / d;
    let rest = (-q).mul_add(d, a.hi) + a.lo;
    let r = rest / d;
    Dd { hi: q + r, lo: r - ((q + r) - q) }
}

/// `exp(2 pi i t)` for a fraction of a turn `t = turn / 2^64`. `turn` must have at most 53 significant bits.
fn unit(turn: u64) -> Cx<Dd<f64>> {
    // Fold into the first eighth of a turn, then sum the Taylor series.
    // SOURCE: common | octant symmetry and Taylor series of sine and cosine, Horner form
    let (octant, rest) = (turn >> 61, turn & ((1 << 61) - 1));
    let r = if octant % 2 == 1 { (1 << 61) - rest } else { rest };
    let x = TWO_PI * Dd { hi: r as f64 / 2f64.powi(64), lo: 0.0 };
    let xx = x * x;
    let (mut cos, mut sin) = (ONE, ONE);
    // The first term left out is below (pi/4)^32 / 32!, or 2^-129.
    // SOURCE: own | docs/dsp/convolver-notes.md "Roots of unity"
    for k in (1..16).rev() {
        let k = 2.0 * k as f64;
        cos = ONE - div(xx * cos, (k - 1.0) * k);
        sin = ONE - div(xx * sin, k * (k + 1.0));
    }
    let (c, s) = (cos, x * sin);
    let (re, im) = match octant {
        0 => (c, s),
        1 => (s, c),
        2 => (-s, c),
        3 => (-c, s),
        4 => (-c, -s),
        5 => (-s, -c),
        6 => (s, -c),
        _ => (c, -s),
    };
    Cx { re, im }
}

/// Makes any root whose angle is a multiple of 2^-32 turns, as a product of at most four table entries.
pub struct Roots {
    tables: Vec<Cx<Dd<f64>>>,
}

impl Default for Roots {
    fn default() -> Self {
        Self::new()
    }
}

impl Roots {
    pub fn new() -> Self {
        // Four tables of 256: one per byte of the angle.
        // SOURCE: public | S. G. Johnson, M. Frigo, "Implementing FFTs in practice", 2008, section 6 (large tables from products of small ones)
        Roots { tables: (0..4).flat_map(|byte| (0..256u64).map(move |i| unit(i << (56 - 8 * byte)))).collect() }
    }

    /// `exp(2 pi i turn / 2^64)`; the low 32 bits of `turn` must be zero.
    pub fn get(&self, turn: u64) -> Cx<Dd<f64>> {
        debug_assert_eq!(turn as u32, 0);
        let mut w: Option<Cx<Dd<f64>>> = None;
        for byte in 0..4 {
            let i = (turn >> (56 - 8 * byte)) as usize & 255;
            if i != 0 {
                let t = self.tables[256 * byte + i];
                w = Some(w.map_or(t, |w| w.mul(t)));
            }
        }
        w.unwrap_or(Cx { re: ONE, im: Dd::default() })
    }
}
