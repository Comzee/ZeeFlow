// SPDX-License-Identifier: MIT
//! The transform against its definition, and its own inverse.
use crate::common::noise;
use dsp_fast_fir::num::{Cx, Dd, Num, Real};
use dsp_fast_fir::roots::Roots;
use dsp_fast_fir::transform::{load, sample, Cell, Transform};

fn spectrum<T: Real>(x: &[f64]) -> (Transform<T>, Vec<Cell<T>>) {
    let t = Transform::<T>::new(x.len());
    let mut d = vec![Cx::default(); x.len() / 8];
    load(x.iter().map(|&x| T::from_f64(x)), &mut d);
    t.forward(&mut d);
    (t, d)
}

/// Every value of the spectrum must be the polynomial at one of the points with t^(K/2) = i, each point once.
#[test]
fn forward_is_the_polynomial_at_the_right_points() {
    for k in [32usize, 64, 128, 256] {
        let x = noise(k, 5);
        let (_, d) = spectrum::<Dd<f64>>(&x);
        let roots = Roots::new();
        let mut want: Vec<(f64, f64)> = (0..k / 2)
            .map(|p| {
                let step = ((4 * p + 1) as u64) << (64 - (2 * k).trailing_zeros());
                let mut y = Cx::<Dd<f64>>::default();
                for (j, &x) in x.iter().enumerate() {
                    let w = roots.get(step.wrapping_mul(j as u64));
                    let x = Dd::from_f64(x);
                    y = Cx { re: w.re.mul_add(x, y.re), im: w.im.mul_add(x, y.im) };
                }
                (y.re.to_f64(), y.im.to_f64())
            })
            .collect();
        let mut got: Vec<(f64, f64)> = d
            .iter()
            .flat_map(|c| {
                let (re, im) = (dsp_fast_fir::num::Quad::lanes(c.re), dsp_fast_fir::num::Quad::lanes(c.im));
                (0..4).map(move |i| (re[i].to_f64(), im[i].to_f64()))
            })
            .collect();
        want.sort_by(|a, b| a.partial_cmp(b).unwrap());
        got.sort_by(|a, b| a.partial_cmp(b).unwrap());
        for (g, w) in got.iter().zip(&want) {
            assert!((g.0 - w.0).abs() < 1e-14 && (g.1 - w.1).abs() < 1e-14, "K = {k}: {g:?} {w:?}");
        }
    }
}

fn round_trip<T: Real>(log2: std::ops::RangeInclusive<u32>, limit: f64) {
    for lg in log2 {
        let k = 1usize << lg;
        let x = noise(k, 7);
        let (t, mut d) = spectrum::<T>(&x);
        t.inverse(&mut d);
        let scale = T::from_f64(2.0 / k as f64);
        let worst = x.iter().enumerate().map(|(j, &x)| (sample::<T>(&d, j) * scale - T::from_f64(x)).to_f64().abs()).fold(0.0, f64::max);
        assert!(worst < limit, "{} K = 2^{lg}: {worst:e}", T::NAME);
    }
}

#[test]
fn inverse_undoes_forward() {
    round_trip::<f64>(5..=18, 3e-15);
    round_trip::<Dd<f64>>(5..=16, 3e-31);
}
