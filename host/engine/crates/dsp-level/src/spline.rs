// SPDX-License-Identifier: MIT
//! One span of a uniform cubic B-spline: a curve inside the range of its four points, with no corner where spans meet.

#[derive(Clone, Copy)]
pub(crate) struct Span {
    c: [f64; 4],
    lo: f64,
    hi: f64,
}

impl Span {
    pub fn new([a, b, c, d]: [f64; 4]) -> Self {
        let lo = a.min(b).min(c).min(d);
        let hi = a.max(b).max(c).max(d);
        if lo == hi {
            return Self { c: [a, 0., 0., 0.], lo, hi };
        }
        let c = [
            (a + 4. * b + c) / 6.,
            (c - a) * 0.5,
            (a - 2. * b + c) * 0.5,
            ((d - a) + 3. * (b - c)) / 6.,
        ];
        Self { c, lo, hi }
    }

    pub fn constant(&self) -> Option<f64> {
        (self.lo == self.hi).then_some(self.lo)
    }

    #[inline]
    pub fn at(&self, u: f64) -> f64 {
        let [a,b,c,d] = self.c;
        (((d*u+c)*u+b)*u+a).max(self.lo).min(self.hi)
    }
}
