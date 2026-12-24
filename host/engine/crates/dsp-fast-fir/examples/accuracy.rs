// SPDX-License-Identifier: MIT
//! Rounding error of a 65536-tap 16-times upsampler for different kinds of input, against exact sums.
//! The kinds and the figures beside them are those of docs/research/dsp/10-numerics-realtime-implementation/
//! fft-and-convolution-error.md, section 4, which measured one long transform (pocketfft).
use dsp_api::Resampler;
use dsp_fast_fir::exact::Exact;
use dsp_fast_fir::num::{Cx, Dd, Real};
#[path = "../tests/suite/stand_in.rs"]
mod stand_in;
use stand_in::{noise, sinc};
use dsp_fast_fir::stream::FastFir;
use dsp_fast_fir::transform::{load, sample, Transform};

fn db(x: f64) -> f64 {
    20.0 * x.log10()
}

/// Error of one double-double convolution of 2048 by 2049 samples before it is rounded to double.
fn unrounded() -> f64 {
    let k = 4096;
    let v = noise(k, 0);
    let (x, h) = v.split_at(k / 2);
    let t = Transform::<Dd<f64>>::new(k);
    let mut a = vec![Cx::default(); k / 8];
    let mut b = a.clone();
    load(x.iter().map(|&x| Dd::from_f64(x)), &mut a);
    load(h.iter().map(|&x| Dd::from_f64(x)), &mut b);
    t.forward(&mut a);
    t.forward(&mut b);
    a.iter_mut().zip(&b).for_each(|(a, b)| *a = a.mul(*b));
    t.inverse(&mut a);
    let (mut e, mut p) = (0.0, 0.0);
    for n in 0..k - 1 {
        let mut sum = Exact::default();
        (0..k / 2).for_each(|i| if n >= i && n - i < k / 2 { sum.add_product(x[i], h[n - i]) });
        let y = sample::<Dd<f64>>(&a, n) * Dd::from_f64(2.0 / k as f64);
        sum.add(-y.hi);
        sum.add(-y.lo);
        e += sum.value().hi.powi(2);
        p += y.hi * y.hi;
    }
    db((e / p as f64).sqrt())
}

fn main() {
    let (up, taps) = (16, 65536);
    let fir = sinc(16, 1, taps);
    let n = 40000;
    let white = noise(n, 0);
    // Pink noise: random values held for 1, 2, 4, ... 4096 samples and added, at -13 dBFS rms like the published case.
    // SOURCE: common | Voss's method for pink noise
    let v = noise(2 * n, 0);
    let pink: Vec<f64> = (0..n).map(|i| (0..13).map(|k| v[2 * n - (2 * n >> k) + (i >> k)]).sum::<f64>() / 9.4).collect();
    let clicks: Vec<f64> = (0..n).map(|i| if i % 5000 == 2500 && i < 35000 { 1.0 } else { 0.0 }).collect();
    let quiet: Vec<f64> = white.iter().enumerate().map(|(i, w)| if i == 20000 { 1.0 } else { w * 10f64.powf(-90.0 / 20.0) }).collect();
    // Drives output 16 * 20000 to the largest value any input can.
    let matched: Vec<f64> = (0..n).map(|k| (16 * 20000 + taps / 2usize).checked_sub(16 * k).and_then(|i| fir.taps.get(i)).map_or(0.0, |h| h.signum())).collect();
    let kinds: [(&str, Vec<f64>, &str); 7] = [
        ("white, full scale", white.clone(), "-311.0 / -296.8"),
        ("pink", pink, "-318.9 / -305.1"),
        ("DC, full scale", vec![1.0; n], "-322.1 / -319.1"),
        ("50 Hz square, full scale", (0..n).map(|i| if i % 882 < 441 { 1.0 } else { -1.0 }).collect(), "-306.5 / -292.6"),
        ("7 full-scale clicks", clicks, "-340.3 / -309.5"),
        ("-90 dBFS noise, one click", quiet, "-349.5 / -317.2"),
        ("sign-matched", matched, "-309.8 / -294.0"),
    ];
    let plans = ["save:16384:8192:1", "save:1024:512:1", "graded-save:64:8", "direct"];
    println!("{taps} taps, 16 times up; rms / largest error in dBFS (amplitude 1.0 = 0) over every 97th sample of the filled part");
    println!("{:<27}{}   published", "input", plans.map(|p| format!("{p:>19}")).concat());
    for (name, x, published) in &kinds {
        // Exact sums, once for all plans.
        let at: Vec<usize> = (taps..n * up).step_by(97).collect();
        let want: Vec<f64> = at
            .iter()
            .map(|&n| {
                let mut sum = Exact::default();
                (n % up..taps).step_by(up).for_each(|i| sum.add_product(fir.taps[i], x[(n - i) / up]));
                sum.value().hi
            })
            .collect();
        let cells = plans.map(|p| {
            let mut c = FastFir::<f64>::new(&fir, p.parse().unwrap(), 1).unwrap().converter();
            let mut y = vec![];
            c.process(x, &mut y);
            c.flush(&mut y);
            let (mut e, mut worst) = (0.0, 0f64);
            for (&n, w) in at.iter().zip(&want) {
                e += (y[n] - w).powi(2);
                worst = worst.max((y[n] - w).abs());
            }
            format!("{:>10.1} /{:>7.1}", db((e / at.len() as f64).sqrt()), db(worst))
        });
        println!("{name:<27}{}   {published}", cells.concat());
    }
    println!("\ndouble-double, one convolution of 2048 by 2048, before rounding: {:.0} dB below the output", -unrounded());
}
