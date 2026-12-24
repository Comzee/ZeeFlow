// SPDX-License-Identifier: MIT
//! Numbers of twice the usual length, and the few functions a design needs, written once for both kinds: `f64`, and
//! [`Double`] (about 106 bits) for the one step of the phase conversion that needs more.

use std::ops::{Add, Div, Mul, Sub};

pub trait Real: Copy + From<f64> + Add<Output = Self> + Sub<Output = Self> + Mul<Output = Self> + Div<Output = Self> {
    const PI: Self;
    /// The nearest f64.
    fn value(self) -> f64;
}

impl Real for f64 {
    const PI: f64 = std::f64::consts::PI;
    fn value(self) -> f64 {
        self
    }
}

/// An unevaluated sum of two f64, the second at most half a unit in the last place of the first.
// SOURCE: public | Y. Hida, X. S. Li, D. H. Bailey, Library for Double-Double and Quad-Double Arithmetic, 2008, sections 2 and 3,
// https://www.davidhbailey.com/dhbpapers/qd.pdf; written here from the formulas
#[derive(Clone, Copy, Debug)]
pub struct Double(f64, f64);

/// a + b exactly, for |a| >= |b|.
fn joined(a: f64, b: f64) -> Double {
    let s = a + b;
    Double(s, b - (s - a))
}

/// a b exactly, without needing a fused multiply-add.
fn product(a: f64, b: f64) -> Double {
    let halves = |x: f64| {
        // SOURCE: public | Hida, Li, Bailey as above, section 2, algorithm 5 (Veltkamp's splitting of a 53-bit number, factor 2^27 + 1)
        let t = 134_217_729.0 * x;
        let high = t - (t - x);
        (high, x - high)
    };
    let (p, (ah, al), (bh, bl)) = (a * b, halves(a), halves(b));
    Double(p, ((ah * bh - p) + ah * bl + al * bh) + al * bl)
}

impl From<f64> for Double {
    fn from(x: f64) -> Self {
        Double(x, 0.0)
    }
}

impl Add for Double {
    type Output = Self;
    fn add(self, o: Self) -> Self {
        let s = self.0 + o.0;
        let t = s - self.0;
        joined(s, (self.0 - (s - t)) + (o.0 - t) + (self.1 + o.1))
    }
}

impl Sub for Double {
    type Output = Self;
    fn sub(self, o: Self) -> Self {
        self + Double(-o.0, -o.1)
    }
}

impl Mul for Double {
    type Output = Self;
    fn mul(self, o: Self) -> Self {
        let p = product(self.0, o.0);
        joined(p.0, p.1 + (self.0 * o.1 + self.1 * o.0))
    }
}

impl Div for Double {
    type Output = Self;
    fn div(self, o: Self) -> Self {
        let q = self.0 / o.0;
        let rest = self - o * Double(q, 0.0);
        joined(q, rest.0 / o.0)
    }
}

impl Real for Double {
    const PI: Double = Double(std::f64::consts::PI, 1.2246467991473532e-16);
    fn value(self) -> f64 {
        self.0
    }
}

/// sin(pi x). The reduction to a quarter period is exact, so large x costs no accuracy.
// SOURCE: common | Taylor series of sine and cosine in nested form; what is left out is below 1e-38, beyond 106 bits
pub fn sin_pi<T: Real>(x: T) -> T {
    let turns = x.value().round();
    let r = x - turns.into();
    let one = T::from(1.0);
    let nested = |y: T, first: usize| {
        (0..15).rev().fold(one, |t, k| {
            let n = (2 * k + first) as f64;
            one - y * y / (n * (n + 1.0)).into() * t
        })
    };
    let negative = (turns % 2.0 != 0.0) != (r.value() < 0.0);
    let r = if r.value() < 0.0 { T::from(0.0) - r } else { r };
    let size = if r.value() <= 0.25 {
        let y = T::PI * r;
        y * nested(y, 2)
    } else {
        nested(T::PI * (T::from(0.5) - r), 1)
    };
    if negative { T::from(0.0) - size } else { size }
}

/// sin(pi x) / (pi x).
// SOURCE: common | sinc function
pub fn sinc<T: Real>(x: T) -> T {
    if x.value().abs() < 1e-18 { 1.0.into() } else { sin_pi(x) / (T::PI * x) }
}

/// Modified Bessel function I0(x) from x^2, for |x| up to 36. All terms are positive, so nothing cancels.
// SOURCE: common | power series I0(x) = sum of (x^2/4)^k / k!^2; the first term left out is below 2e-29 of the sum at x = 36
pub fn bessel_i0_of_square<T: Real>(x2: T) -> T {
    let y = x2 * 0.25.into();
    (1..=60).rev().fold(1.0.into(), |t, k| T::from(1.0) + y / ((k * k) as f64).into() * t)
}

/// e^(-2 pi i k / n)
fn turn<T: Real>(k: usize, n: usize) -> (T, T) {
    let angle = 2.0 * k as f64 / n as f64;
    (sin_pi((0.5 - angle).into()), sin_pi((-angle).into()))
}

fn times<T: Real>(a: (T, T), b: (T, T)) -> (T, T) {
    (a.0 * b.0 - a.1 * b.1, a.0 * b.1 + a.1 * b.0)
}

/// Forward complex FFT of one length, a power of two.
pub struct Fft<T> {
    /// The factors of every pass, one pass after the other: 1, 2, 4 ... n/2 of them.
    twiddles: Vec<(T, T)>,
}

impl<T: Real> Fft<T> {
    // SOURCE: common | radix-2 decimation in time (Cooley and Tukey)
    pub fn new(n: usize) -> Self {
        assert!(n.is_power_of_two() && n > 1);
        let last: Vec<(T, T)> = (0..n / 2).map(|k| turn(k, n)).collect();
        let passes = (0..n.trailing_zeros()).map(|p| 1usize << p);
        Fft { twiddles: passes.flat_map(|half| last.iter().step_by(n / 2 / half).copied()).collect() }
    }

    pub fn run(&self, x: &mut [(T, T)]) {
        let n = x.len();
        assert_eq!(n, self.twiddles.len() + 1);
        for i in 0..n {
            let j = i.reverse_bits() >> (usize::BITS - n.trailing_zeros());
            if i < j {
                x.swap(i, j);
            }
        }
        let mut half = 1;
        while half < n {
            let twiddles = &self.twiddles[half - 1..2 * half - 1];
            for block in x.chunks_exact_mut(2 * half) {
                let (a, b) = block.split_at_mut(half);
                for ((p, q), w) in a.iter_mut().zip(b).zip(twiddles) {
                    let t = times(*q, *w);
                    *q = (p.0 - t.0, p.1 - t.1);
                    *p = (p.0 + t.0, p.1 + t.1);
                }
            }
            half *= 2;
        }
    }
}

/// The spectrum of a symmetric response, given from its middle to its end, at k / n turns per sample for k = 0..=n/2.
/// It is real. `n` is a power of two and much longer than the response: the work is split into transforms that just hold
/// it, one for each shift of their coarse grid, and half of the shifts follow from the other half.
// SOURCE: common | decimation in frequency of a zero-padded input (Cooley and Tukey)
pub fn symmetric_spectrum<T: Real>(half: &[T], n: usize) -> Vec<T> {
    let zero = T::from(0.0);
    let small = (2 * half.len()).next_power_of_two();
    let shifts = n / small;
    assert!(n.is_power_of_two() && shifts > 1);
    let fft = Fft::new(small);
    // e^(-2 pi i k / n) as the product of a coarse and a fine step
    let (coarse, fine): (Vec<_>, Vec<_>) = ((0..small).map(|k| turn(k, small)).collect(), (0..shifts).map(|k| turn(k, n)).collect());
    let mut spectrum = vec![zero; n / 2 + 1];
    let mut x = vec![(zero, zero); small];
    for shift in 0..=shifts / 2 {
        x.fill((zero, zero));
        for (t, &h) in half.iter().enumerate() {
            let (c, s): (T, T) = times(coarse[t * shift / shifts], fine[t * shift % shifts]);
            x[t] = (h * c, h * s);
            if t > 0 {
                x[small - t] = (h * c, zero - h * s);
            }
        }
        fft.run(&mut x);
        for (k, v) in x.iter().enumerate() {
            let place = k * shifts + shift;
            spectrum[place.min(n - place)] = v.0;
        }
    }
    spectrum
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spectrum_of_a_short_response() {
        // 1 + 2 (0.5 cos w + 0.25 cos 2w + 0.125 cos 3w), in both kinds of number
        let half = [1.0, 0.5, 0.25, 0.125];
        let (short, long) = (symmetric_spectrum(&half, 64), symmetric_spectrum(&half.map(Double::from), 64));
        for k in 0..=32 {
            let cos = |m: usize| sin_pi(Double::from(0.5) - Double::from((m * k) as f64 / 32.0));
            let want = Double::from(1.0) + cos(1) + Double::from(0.5) * cos(2) + Double::from(0.25) * cos(3);
            assert!((short[k] - want.value()).abs() < 1e-15);
            assert!((long[k] - want).value().abs() < 1e-30, "{k}: {:?}", long[k] - want);
        }
    }

    #[test]
    fn functions_have_106_bits() {
        // sin^2 + cos^2, and a value to 34 digits: sin(pi/5) (NIST DLMF 4.17 gives sin(pi/5) = sqrt(10 - 2 sqrt 5) / 4)
        let one = Double::from(1.0);
        for k in 0..100 {
            let x = Double::from(k as f64) / 7.0.into();
            let (s, c) = (sin_pi(x), sin_pi(x + 0.5.into()));
            assert!((s * s + c * c - one).value().abs() < 1e-30);
        }
        let s = sin_pi(one / 5.0.into());
        let r = Double::from(10.0) - s * s * 16.0.into(); // 2 sqrt 5
        assert!((r * r - 20.0.into()).value().abs() < 1e-28);
    }
}
