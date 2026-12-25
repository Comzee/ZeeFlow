// SPDX-License-Identifier: MIT
//! The way from the old to the new.

use std::f64::consts::{PI, TAU};

// SOURCE: own | design/curve.py: the convex program with one answer for tones of 25 Hz to 16 kHz at 80 ms. The slope is 1 + sum 2 a cos(2 pi n x), at least 0.018
const A: [f64; 3] = [-0.550931, 0.058732, 0.001376];

/// How much of the new there is at `x` = 0..1 of the way: from exactly 0 to exactly 1, never back. `way(x) + way(1 - x) = 1`.
pub fn way(x: f64) -> f64 {
    if !(x > 0.0) {
        return 0.0;
    }
    if x >= 1.0 {
        return 1.0;
    }
    at(x, (TAU * x).sin_cos())
}

/// The same, with the sine and cosine of a whole turn by `x`.
#[inline(always)]
fn at(x: f64, (s, c): (f64, f64)) -> f64 {
    // sin 2t and sin 3t from sin t and cos t.
    let sines = A[0] * s + A[1] / 2.0 * (2.0 * s * c) + A[2] / 3.0 * s * (3.0 - 4.0 * s * s);
    (x + sines / PI).clamp(0.0, 1.0)
}

/// Samples between two sines that are worked out in full. In between they are turned on from one sample to the next, always from the same places, so that the
/// blocks make no difference.
const GRID: usize = 64;

/// Goes from `old` to what `new` holds, which it writes over: sample `done` of a way of `len` samples is the first. What lies behind the way stays.
pub fn cross(old: &[f64], new: &mut [f64], done: usize, len: usize) {
    let n = old.len().min(new.len()).min(len.saturating_sub(done));
    let part = 1.0 / (len + 1) as f64;
    let (ts, tc) = (TAU * part).sin_cos();
    let mut i = 0;
    while i < n {
        let (first, begin) = (done + i, (done + i) / GRID * GRID);
        let (mut s, mut c) = (TAU * (begin + 1) as f64 * part).sin_cos();
        for _ in begin..first {
            (s, c) = (s * tc + c * ts, c * tc - s * ts);
        }
        let m = (begin + GRID - first).min(n - i);
        for (k, (old, new)) in old[i..i + m].iter().zip(&mut new[i..i + m]).enumerate() {
            let w = at((first + k + 1) as f64 * part, (s, c));
            (s, c) = (s * tc + c * ts, c * tc - s * ts);
            // Rounding must not take it out of what lies between the two.
            let (low, high) = if *old < *new { (*old, *new) } else { (*new, *old) };
            *new = (*old + (*new - *old) * w).max(low).min(high);
        }
        i += m;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_way_goes_forward_and_ends_where_it_should() {
        assert_eq!((way(0.0), way(1.0), way(-3.0), way(7.0), way(f64::NAN)), (0.0, 1.0, 0.0, 1.0, 0.0));
        let mut last = 0.0;
        for i in 1..=100_000 {
            let x = i as f64 / 100_000.0;
            let w = way(x);
            assert!(w >= last && w <= 1.0, "{x}");
            assert!((w + way(1.0 - x) - 1.0).abs() < 1e-15, "{x}");
            last = w;
        }
    }

    #[test]
    fn it_is_the_way_whatever_the_blocks() {
        let (mut all, old) = (vec![1.0; 6000], vec![0.0; 6000]);
        cross(&old, &mut all, 0, 5555);
        assert!(all.iter().enumerate().all(|(i, y)| (y - way((i + 1) as f64 / 5556.0)).abs() < 1e-13));
        for block in [1, 7, 64, 1000] {
            let mut y = vec![1.0; 6000];
            y.chunks_mut(block).enumerate().for_each(|(k, new)| cross(&old[..new.len()], new, k * block, 5555));
            assert!(y == all, "{block}");
        }
    }

    #[test]
    fn it_is_always_between_the_two() {
        let mut seed = 7u64;
        let mut some = || {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let x = (seed >> 11) as f64 / (1u64 << 52) as f64 - 1.0;
            x * 10f64.powi((seed % 40) as i32 - 30)
        };
        let old: Vec<f64> = (0..5000).map(|_| some()).collect();
        let fresh: Vec<f64> = (0..5000).map(|_| some()).collect();
        let mut one = fresh.clone();
        cross(&old, &mut one, 0, 4000);
        for i in 0..5000 {
            assert!(one[i] >= old[i].min(fresh[i]) && one[i] <= old[i].max(fresh[i]), "{i}");
            assert!(i < 4000 || one[i] == fresh[i]);
        }
        // The blocks do not matter.
        let mut many = fresh.clone();
        let mut at = 0;
        for n in [1usize, 7, 1000, 2991, 1001] {
            cross(&old[at..at + n], &mut many[at..at + n], at, 4000);
            at += n;
        }
        assert!(one == many);
        // The same on both sides: not a bit moves.
        let mut same = old.clone();
        cross(&old, &mut same, 0, 4000);
        assert!(same == old);
    }
}
