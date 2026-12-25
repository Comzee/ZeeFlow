// SPDX-License-Identifier: MIT
//! The second-order section that runs during playback.
//!
//! It is written in the variable d = z - 1 instead of z ("delta operator"). At a high rate all poles and zeros of an
//! audio filter crowd around z = 1; measured from there, each keeps its full relative precision, and the round-off
//! noise no longer grows with the rate.

use dsp_api::Process;
use num_complex::Complex64 as C;

/// A frequency, with what all sections need of it.
pub(crate) struct Point {
    d: C,
    back: C,
}

impl Point {
    /// `w` in radians per sample.
    pub(crate) fn new(w: f64) -> Point {
        let half = (0.5 * w).sin();
        let d = C::new(-2.0 * half * half, w.sin()); // e^{jw} - 1 without cancellation
        Point { d, back: C::from_polar(1.0, -2.0 * w) }
    }
}

/// H = (b0 d^2 + b1 d + b2) / (d^2 + a1 d + a2), with d = z - 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Biquad {
    pub b0: f64,
    pub b1: f64,
    pub b2: f64,
    pub a1: f64,
    pub a2: f64,
}

impl Biquad {
    pub const IDENTITY: Biquad = Biquad { b0: 1.0, b1: 0.0, b2: 0.0, a1: 0.0, a2: 0.0 };

    /// From the usual coefficients b0 + b1/z + b2/z^2 over a0 + a1/z + a2/z^2.
    // SOURCE: common | substitution z = 1 + d in a polynomial
    pub fn from_z(b: [f64; 3], a: [f64; 3]) -> Biquad {
        let n = 1.0 / a[0];
        Biquad {
            b0: b[0] * n,
            b1: (2.0 * b[0] + b[1]) * n,
            b2: (b[0] + b[1] + b[2]) * n,
            a1: (2.0 * a[0] + a[1]) * n,
            a2: (a[0] + a[1] + a[2]) * n,
        }
    }

    /// Numerator and denominator, each as a polynomial in 1/z.
    fn parts(&self, &Point { d, back }: &Point) -> (C, C) {
        let num = (d * d * self.b0 + d * self.b1 + self.b2) * back;
        let den = (d * d + d * self.a1 + self.a2) * back;
        (num, den)
    }

    /// Complex gain at `w` radians per sample.
    pub fn response(&self, w: f64) -> C {
        self.at(&Point::new(w))
    }
    pub(crate) fn at(&self, point: &Point) -> C {
        if *self == Self::IDENTITY {
            return C::new(1.0, 0.0);
        }
        let (n, d) = self.parts(point);
        n / d
    }

    /// Phase of a minimum-phase section, continuous over the band. Each quadratic in 1/z whose roots lie inside the
    /// unit circle keeps its argument within +-pi, so nothing has to be unwrapped.
    // SOURCE: common | argument of a factor 1 - r/z with |r| <= 1 stays within +-pi/2
    pub(crate) fn minimum_phase_angle(&self, point: &Point) -> f64 {
        if *self == Self::IDENTITY {
            return 0.0;
        }
        let (n, d) = self.parts(point);
        n.arg() - d.arg()
    }

    /// Both roots of d^2 + p d + q strictly inside the unit circle of z, or on it within `slack`.
    // SOURCE: common | stability triangle |a1| < 1 + a2, a2 < 1, rewritten for d = z - 1
    fn inside(p: f64, q: f64, slack: f64) -> bool {
        q > -slack && p - q > -slack && 4.0 - 2.0 * p + q > -slack
    }
    pub fn is_stable(&self) -> bool {
        *self == Self::IDENTITY || Self::inside(self.a1, self.a2, 0.0)
    }
    pub fn is_minimum_phase(&self) -> bool {
        self.is_stable() && self.b0 > 0.0 && (*self == Self::IDENTITY || Self::inside(self.b1 / self.b0, self.b2 / self.b0, 1e-12))
    }

    /// Angle of a complex pole pair, radians per sample: where a narrow section is loudest or softest.
    pub(crate) fn resonance(&self) -> Option<f64> {
        let left = self.a2 - 0.25 * self.a1 * self.a1;
        (left > 0.0).then(|| left.sqrt().atan2(1.0 - 0.5 * self.a1))
    }

    /// Samples the response needs to fall by the factor e.
    // SOURCE: common | decay of a pole of radius r: r^n; the radius follows from the roots of d^2 + a1 d + a2
    pub(crate) fn time_constant(&self) -> f64 {
        if *self == Self::IDENTITY {
            return 0.0;
        }
        let disc = 0.25 * self.a1 * self.a1 - self.a2;
        let ln_radius = if disc < 0.0 {
            0.5 * (self.a2 - self.a1).ln_1p()
        } else {
            let far = 0.5 * self.a1 + disc.sqrt(); // the root closest to 0 is -a2 / far
            let near = (-self.a2 / far).ln_1p();
            near.max(if far < 2.0 { (1.0 - far).abs().ln() } else { 0.0 })
        };
        -1.0 / ln_radius
    }

    /// Transposed direct form II with accumulators instead of delays.
    // SOURCE: public | J. Kauraniemi, T. I. Laakso, I. Hartimo, S. J. Ovaska, "Delta operator realizations of direct-form IIR
    // filters", IEEE TCAS-II 45(1), 1998 (seen as abstract, through docs/research/dsp/11-level-headroom-eq-convolution/sources.md)
    // SOURCE: research | docs/research/dsp/11-level-headroom-eq-convolution/iir-eq-design-and-numerics.md section 3.4 (lowest noise of the forms swept)
    #[inline(always)]
    pub(crate) fn run(&self, state: &mut [f64; 2], block: &mut [f64]) {
        let Biquad { b0, b1, b2, a1, a2 } = *self;
        let [mut u, mut v] = *state;
        for x in block {
            let y = b0 * *x + u;
            u += b1 * *x - a1 * y + v;
            v += b2 * *x - a2 * y;
            *x = y;
        }
        *state = [u, v];
    }
}

/// Clears a state that has decayed to nothing (slow denormal arithmetic) or, against all odds, run away.
// SOURCE: own | docs/dsp/tone-notes.md "Safety while running" (limits far outside the range of any signal)
pub(crate) fn tidy(state: &mut [f64; 2]) {
    let size = state[0].abs() + state[1].abs();
    if !(crate::NOTHING..=1e200).contains(&size) {
        *state = [0.0; 2];
    }
}

/// States are tidied every this many samples, counted from the reset, so the result does not depend on block sizes.
// SOURCE: own | docs/dsp/tone-notes.md "Safety while running"
pub(crate) const TIDY_EVERY: usize = 64;

/// Sections one after the other, for one channel.
#[derive(Clone, Debug, Default)]
pub struct Cascade {
    sections: Vec<(Biquad, [f64; 2])>,
    count: usize,
}

impl Cascade {
    pub fn new(sections: impl IntoIterator<Item = Biquad>) -> Cascade {
        Cascade { sections: sections.into_iter().filter(|s| *s != Biquad::IDENTITY).map(|s| (s, [0.0; 2])).collect(), count: 0 }
    }
    pub fn response(&self, w: f64) -> C {
        self.sections.iter().map(|(s, _)| s.response(w)).product()
    }

    /// The same as [`Process::process`], bit for bit, with all sections in one loop. A section waits for its own last sample; side by side
    /// the processor works on the others in that time.
    // SOURCE: common | loop interchange; docs/dsp/stage-notes.md "Speed"
    pub(crate) fn process_side_by_side(&mut self, block: &mut [f64]) {
        let mut rest = block;
        while !rest.is_empty() {
            let n = rest.len().min(TIDY_EVERY - self.count);
            let (head, tail) = rest.split_at_mut(n);
            for x in head.iter_mut() {
                *x = crate::clean(*x);
            }
            for some in self.sections.chunks_mut(6) {
                match some.len() {
                    1 => side_by_side::<1>(some, head),
                    2 => side_by_side::<2>(some, head),
                    3 => side_by_side::<3>(some, head),
                    4 => side_by_side::<4>(some, head),
                    5 => side_by_side::<5>(some, head),
                    _ => side_by_side::<6>(some, head),
                }
            }
            self.count += n;
            if self.count == TIDY_EVERY {
                self.count = 0;
                self.sections.iter_mut().for_each(|(_, state)| tidy(state));
            }
            rest = tail;
        }
    }
}

/// `N` sections, one sample through all of them after the other. The same sums as in [`Biquad::run`].
#[inline(always)]
fn side_by_side<const N: usize>(sections: &mut [(Biquad, [f64; 2])], block: &mut [f64]) {
    let c: [Biquad; N] = std::array::from_fn(|k| sections[k].0);
    let mut u: [f64; N] = std::array::from_fn(|k| sections[k].1[0]);
    let mut v: [f64; N] = std::array::from_fn(|k| sections[k].1[1]);
    for x in block {
        let mut z = *x;
        for k in 0..N {
            let y = c[k].b0 * z + u[k];
            u[k] += c[k].b1 * z - c[k].a1 * y + v[k];
            v[k] += c[k].b2 * z - c[k].a2 * y;
            z = y;
        }
        *x = z;
    }
    for (k, s) in sections.iter_mut().enumerate() {
        s.1 = [u[k], v[k]];
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn side_by_side_is_the_same_bit_for_bit() {
        for count in 1..=13 {
            let made = |i: usize| Biquad::from_z([1.0, -1.2 + 0.05 * i as f64, 0.4], [1.0, -1.7 + 0.02 * i as f64, 0.75]);
            let mut a = Cascade::new((0..count).map(made));
            let mut b = a.clone();
            let mut x: Vec<f64> = (0..5000).map(|i| if i < 3000 { ((i * i % 977) as f64 / 488.0 - 1.0) * 1e-3 } else { 0.0 }).collect();
            (x[100], x[200]) = (f64::NAN, 1e300);
            let mut y = x.clone();
            x.chunks_mut(777).for_each(|x| a.process(x));
            y.chunks_mut(130).for_each(|y| b.process_side_by_side(y));
            assert!(x == y && x.iter().any(|v| *v != 0.0), "{count}");
        }
    }
}

impl Process for Cascade {
    fn process(&mut self, block: &mut [f64]) {
        let mut rest = block;
        while !rest.is_empty() {
            let n = rest.len().min(TIDY_EVERY - self.count);
            let (head, tail) = rest.split_at_mut(n);
            for x in head.iter_mut() {
                *x = crate::clean(*x);
            }
            for (section, state) in &mut self.sections {
                section.run(state, head);
            }
            self.count += n;
            if self.count == TIDY_EVERY {
                self.count = 0;
                self.sections.iter_mut().for_each(|(_, state)| tidy(state));
            }
            rest = tail;
        }
    }
    fn reset(&mut self) {
        self.sections.iter_mut().for_each(|(_, state)| *state = [0.0; 2]);
        self.count = 0;
    }
}
