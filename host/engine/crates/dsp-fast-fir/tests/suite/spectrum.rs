// SPDX-License-Identifier: MIT
//! The ordered transform against another library, its own higher precision, and its inverse.
use crate::common::noise;
use dsp_fast_fir::num::{Cx, Dd, Real};
use dsp_fast_fir::spectrum::RealFft;

fn bins<T: Real>(x: &[f64]) -> (RealFft<T>, Vec<Cx<T>>) {
    let mut f = RealFft::<T>::new(x.len());
    let mut y = vec![Cx::default(); x.len() / 2 + 1];
    f.forward(&x.iter().map(|&x| T::from_f64(x)).collect::<Vec<_>>(), &mut y);
    (f, y)
}

#[test]
fn matches_realfft_and_is_accurate() {
    for lg in 5..=20 {
        let len = 1usize << lg;
        let x = noise(len, 9);
        let mut other = vec![Default::default(); len / 2 + 1];
        realfft::RealFftPlanner::<f64>::new().plan_fft_forward(len).process(&mut x.clone(), &mut other).unwrap();
        let (_, own) = bins::<f64>(&x);
        let (_, fine) = bins::<Dd<f64>>(&x);
        let (mut e_own, mut e_other, mut power) = (0.0, 0.0, 0.0);
        for ((a, b), f) in own.iter().zip(&other).zip(&fine) {
            let (re, im) = (f.re.to_f64(), f.im.to_f64());
            e_own += (a.re - re).powi(2) + (a.im - im).powi(2);
            e_other += (b.re - re).powi(2) + (b.im - im).powi(2);
            power += re * re + im * im;
        }
        let (own, other) = ((e_own / power as f64).sqrt(), (e_other / power as f64).sqrt());
        assert!(own < 4.5e-16 && own < 1.3 * other + 5e-17, "2^{lg}: own {own:e}, realfft {other:e}");
    }
}

#[test]
fn double_double_is_far_better_and_inverts() {
    let x = noise(4096, 4);
    let (mut f, mut y) = bins::<Dd<f64>>(&x);
    let mut back = vec![Dd::default(); 4096];
    f.inverse(&mut y, &mut back);
    let worst = back.iter().zip(&x).map(|(a, b)| (*a - Dd::from_f64(*b)).to_f64().abs()).fold(0.0, f64::max);
    assert!(worst < 1e-31, "{worst:e}");
}

#[test]
fn double_inverts() {
    for lg in 5..=16 {
        let x = noise(1 << lg, 4);
        let (mut f, mut y) = bins::<f64>(&x);
        let mut back = vec![0.0; 1 << lg];
        f.inverse(&mut y, &mut back);
        assert!(back.iter().zip(&x).all(|(a, b)| (a - b).abs() < 3e-15));
    }
}
