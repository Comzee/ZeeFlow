// SPDX-License-Identifier: MIT
//! A way through the silence beside music that is cut hard.
//!
//! A play that begins, or ends, in the middle of a sound clicks: a tone at full scale by up to 68 dB over the threshold of hearing. The track itself is not
//! touched. [`Lead`] makes a piece for the silence next to it: the music's own continuation as linear prediction guesses it from the 93 ms at the edge, turned
//! down over 80 ms on the change's curve. Seen backwards the same leads into a beginning.
//!
//! Music that begins or ends by itself needs none and gets none: a drum on the first sample stays the first thing there is.
// SOURCE: own | the use, the choice of order and length, and the limits: design/hard_edge.py
// SOURCE: common | forward-backward linear prediction by least squares ("modified covariance"): Ulrych and Clayton 1976, Marple 1980; textbooks since

use crate::way;

const LEAD_S: f64 = 0.080;
/// Samples at the edge that are looked at, and by how many of them each one is explained.
const LOOK_S: f64 = 4096.0 / 44_100.0;
const ORDER: usize = 128;
/// Added to each sample's own part, against rounding: this much of the energy.
const RIDGE: f64 = 1e-7;
/// A sound is cut if the samples nearest to the edge, over this time, have at least this part of the level of all that is looked at.
// SOURCE: own | design/hard_edge.py: finds 95 of 100 cuts anywhere in music, and no note that rises in 1 ms
const NEAR_S: f64 = 4.0 / 44_100.0;
const NEAR: f64 = 0.1;
/// Music that stays below this makes no click that could be heard: the loudest one is 68 dB over the threshold for full scale.
const FAINT: f64 = 1e-4;

/// Makes leads for music of one rate, with memory of its own.
pub struct Lead {
    len: usize,
    look: usize,
    near: usize,
    x: Vec<f64>,
    y: Vec<f64>,
    normal: Vec<f64>,
    by: Vec<f64>,
}

impl Lead {
    /// `whole`: a lead has a multiple of so many samples.
    pub fn new(rate_hz: u32, whole: usize) -> Lead {
        let samples = |s: f64| (rate_hz as f64 * s).round() as usize;
        let (len, look) = (samples(LEAD_S).next_multiple_of(whole.max(1)), samples(LOOK_S).max(1));
        Lead { len, look, near: samples(NEAR_S).max(1), x: Vec::with_capacity(look), y: Vec::with_capacity(ORDER + len), normal: vec![0.0; (ORDER + 1) * (ORDER + 1)], by: vec![0.0; ORDER] }
    }

    /// Samples of a lead, and how many of the music at the edge it wants to see; fewer will do.
    pub fn len(&self) -> usize {
        self.len
    }
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }
    pub fn look(&self) -> usize {
        self.look
    }

    /// The way out behind `music`, nearest sample last. `None`: it does not end in the middle of a sound.
    pub fn behind(&mut self, music: impl DoubleEndedIterator<Item = f64> + ExactSizeIterator) -> Option<&[f64]> {
        self.x.clear();
        let skip = music.len().saturating_sub(self.look);
        self.x.extend(music.skip(skip));
        self.go_on().then(|| &self.y[self.y.len() - self.len..])
    }

    /// The way into `music`, which begins with the first sample.
    pub fn ahead_of(&mut self, music: impl Iterator<Item = f64>) -> Option<&[f64]> {
        self.x.clear();
        self.x.extend(music.take(self.look));
        self.x.reverse();
        if !self.go_on() {
            return None;
        }
        let from = self.y.len() - self.len;
        self.y[from..].reverse();
        Some(&self.y[from..])
    }

    /// Puts the lead behind `x` into the last places of `y`.
    fn go_on(&mut self) -> bool {
        let x = &mut self.x;
        x.iter_mut().filter(|x| !x.is_finite()).for_each(|x| *x = 0.0);
        let n = x.len();
        let highest = x.iter().fold(0.0f64, |m, x| m.max(x.abs()));
        let level = |x: &[f64]| (x.iter().map(|x| x * x).sum::<f64>() / x.len().max(1) as f64).sqrt();
        if n < 64.max(4 * self.near) || highest < FAINT || highest > 1e6 || level(&x[n - self.near..]) < NEAR * level(x) {
            return false;
        }
        let order = ORDER.min(n / 4);
        let known = self.explain(order);
        // One that gets louder than the music was is damped, more and more: seen backwards it leads out of a sound that dies away.
        for damp in if known { &[1.0, 0.9995, 0.998, 0.99, 0.95][..] } else { &[] } {
            self.y.clear();
            self.y.extend_from_slice(&self.x[n - order..]);
            let mut by = [0.0; ORDER];
            let mut d = 1.0;
            for (to, from) in by[..order].iter_mut().rev().zip(&self.by) {
                d *= damp;
                *to = from * d;
            }
            let mut loudest = 0.0f64;
            for i in 0..self.len {
                let next: f64 = self.y[i..i + order].iter().zip(&by).map(|(y, a)| y * a).sum();
                loudest = loudest.max((next * down(i, self.len)).abs());
                self.y.push(next);
                // NaN too.
                if !(loudest <= highest) {
                    break;
                }
            }
            if loudest <= highest {
                self.y[order..].iter_mut().enumerate().for_each(|(i, y)| *y *= down(i, self.len));
                return true;
            }
        }
        // The last value alone.
        self.y.clear();
        self.y.extend((0..self.len).map(|i| self.x[n - 1] * down(i, self.len)));
        true
    }

    /// How each sample of `x` follows from the `order` before it, and from those behind it, at the least error over all: in `by`, nearest first.
    fn explain(&mut self, order: usize) -> bool {
        let (x, n, side) = (&self.x[..], self.x.len(), order + 1);
        let f = &mut self.normal[..side * side];
        // Sums over all places of x[k-i] x[k-j]: the first row in full, each next one from the one above it.
        for j in 0..side {
            f[j] = (order..n).map(|k| x[k] * x[k - j]).sum();
        }
        for i in 1..side {
            for j in i..side {
                f[i * side + j] = f[(i - 1) * side + j - 1] + x[order - i] * x[order - j] - x[n - i] * x[n - j];
            }
        }
        let at = |f: &[f64], i: usize, j: usize| f[i.min(j) * side + i.max(j)];
        // Backwards it is the same table from its other corner.
        for i in 0..side {
            for j in i..side {
                let (a, b) = (order - j, order - i);
                if (i, j) <= (a, b) {
                    let sum = at(f, i, j) + at(f, a, b);
                    (f[i * side + j], f[a * side + b]) = (sum, sum);
                }
            }
        }
        let trace: f64 = (1..side).map(|i| f[i * side + i]).sum();
        let ridge = RIDGE * trace / order as f64;
        // SOURCE: common | Cholesky's decomposition, in the lower half and the diagonal's own place
        for i in 1..side {
            for j in 1..=i {
                let own = f[j * side + i] + if i == j { ridge } else { 0.0 };
                let sum = own - (1..j).map(|k| f[i * side + k] * f[j * side + k]).sum::<f64>();
                if i == j {
                    if !(sum > 0.0) {
                        return false;
                    }
                    self.by[i - 1] = sum.sqrt();
                } else {
                    f[i * side + j] = sum / self.by[j - 1];
                }
            }
        }
        // The diagonal of the triangle lies in `by` until it is used up; the right side is the first row.
        let mut z = [0.0; ORDER];
        for i in 1..side {
            let sum = f[i] - (1..i).map(|k| f[i * side + k] * z[k - 1]).sum::<f64>();
            z[i - 1] = sum / self.by[i - 1];
        }
        for i in (1..side).rev() {
            let sum = z[i - 1] - (i + 1..side).map(|k| f[k * side + i] * z[k - 1]).sum::<f64>();
            z[i - 1] = sum / self.by[i - 1];
        }
        self.by[..order].copy_from_slice(&z[..order]);
        true
    }
}

fn down(i: usize, len: usize) -> f64 {
    1.0 - way((i + 1) as f64 / (len + 1) as f64)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(hz: f64, rate: u32, phase: f64) -> impl Fn(usize) -> f64 {
        move |n| 0.8 * (std::f64::consts::TAU * hz * n as f64 / rate as f64 + phase).sin()
    }

    #[test]
    fn a_tone_goes_on_as_itself() {
        for rate in [44_100, 192_000] {
            for hz in [30.0, 100.0, 1000.0, 9000.0] {
                for phase in [0.2, 1.5, 2.9] {
                    let mut lead = Lead::new(rate, 1);
                    let (n, x) = (rate as usize / 4, tone(hz, rate, phase));
                    let len = lead.len();
                    let y = lead.behind((0..n).map(&x)).unwrap();
                    let off = y.iter().enumerate().map(|(i, y)| (y - x(n + i) * down(i, len)).abs()).fold(0.0, f64::max);
                    assert!(off < 0.02, "{hz} Hz at {rate}: off by {off}");
                    // The way in is the same, backwards.
                    let back: Vec<f64> = lead.ahead_of((0..n).rev().map(&x)).unwrap().iter().rev().copied().collect();
                    assert_eq!(back, lead.behind((0..n).map(&x)).unwrap());
                }
            }
        }
    }

    #[test]
    fn what_begins_or_ends_by_itself_gets_none() {
        let mut lead = Lead::new(44_100, 1);
        let note = tone(200.0, 44_100, 1.0);
        for ms in [1.0, 5.0, 50.0] {
            let rises = |n: usize| note(n) * (n as f64 / (44.1 * ms)).min(1.0);
            assert!(lead.ahead_of((0..9000).map(rises)).is_none(), "{ms} ms");
            assert!(lead.behind((0..9000).rev().map(rises)).is_none(), "{ms} ms");
        }
        assert!(lead.ahead_of((0..9000).map(|_| 0.0)).is_none());
        assert!(lead.ahead_of((0..9000).map(|n| note(n) * 1e-4)).is_none(), "too faint to click");
        assert!(lead.ahead_of((0..9000).map(|n| if n < 100 { 0.0 } else { note(n) })).is_none(), "behind a little silence");
        assert!(lead.ahead_of(std::iter::empty()).is_none() && lead.ahead_of([0.5; 20].into_iter()).is_none());
        // A drum on the first sample: whatever is put ahead of it is nothing.
        let drum = |n: usize| (n as f64 * 60.0 / 44_100.0 * std::f64::consts::TAU).sin() * (-(n as f64) / 6000.0).exp();
        assert!(lead.ahead_of((0..9000).map(drum)).is_none_or(|y| y.iter().all(|y| y.abs() < 1e-6)));
    }

    #[test]
    fn never_louder_than_the_music_beside_it() {
        let mut lead = Lead::new(44_100, 5);
        assert_eq!(lead.len() % 5, 0);
        let mut seed = 1u64;
        let mut random = || {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (seed >> 33) as f64 / 2f64.powi(30) - 1.0
        };
        let mut worst = 0.0f64;
        for case in 0..300 {
            // Noise, jumps, tones that grow or die, numbers that are none, and few samples.
            let (hz, grows, noise) = (random().abs() * 20_000.0, random() * 3e-3, random().abs().powi(3));
            let n = [64, 100, 511, 3000, 5000][case % 5];
            let mut x: Vec<f64> = (0..n).map(|n| (hz * n as f64 / 7018.7).sin() * (grows * n as f64).exp().min(1.0) + noise * random()).collect();
            if case % 7 == 0 {
                x.iter_mut().step_by(97).for_each(|x| *x = [f64::NAN, f64::INFINITY, 1e300][case % 3]);
            }
            let highest = x.iter().filter(|x| x.is_finite()).fold(0.0f64, |m, x| m.max(x.abs()));
            for y in [lead.behind(x.iter().copied()).map(<[f64]>::to_vec), lead.ahead_of(x.iter().copied()).map(<[f64]>::to_vec)].into_iter().flatten() {
                assert!(y.iter().all(|y| y.abs() <= highest), "case {case}");
                worst = worst.max(y.iter().fold(0.0, |m: f64, y| m.max(y.abs())) / highest);
            }
        }
        assert!(worst > 0.5);
    }
}
