// SPDX-License-Identifier: MIT
//! Speed and rounding error of the transforms, beside `realfft`. `transforms [FROM TO]`, as powers of two.
//!
//! Speed is for one transform there and one back. Error is of the ordered transform of white noise, relative to
//! the double-double one, in the rms sense of the FFTW accuracy benchmark.
use dsp_fast_fir::num::{Cx, Dd, Real};
use dsp_fast_fir::spectrum::RealFft;
#[path = "../tests/suite/stand_in.rs"]
mod stand_in;
use stand_in::noise;
use dsp_fast_fir::transform::Transform;
use std::time::Instant;

/// Shortest of several runs, in seconds.
fn time(mut f: impl FnMut()) -> f64 {
    let (mut best, mut total, mut runs, mut repeats) = (f64::MAX, 0.0, 0, 1);
    while runs < 3 || (total < 0.06 && runs < 60) {
        let start = Instant::now();
        (0..repeats).for_each(|_| f());
        let t = start.elapsed().as_secs_f64();
        if t < 2e-4 {
            repeats *= 2;
            continue;
        }
        best = best.min(t / repeats as f64);
        (total, runs) = (total + t, runs + 1);
    }
    best
}

fn there_and_back<T: Real>(len: usize) -> (f64, f64, usize) {
    let start = Instant::now();
    let t = Transform::<T>::new(len);
    let made = start.elapsed().as_secs_f64();
    let mut d = vec![Cx::default(); len / 8];
    // Zeros take the same time as anything else, and stay in range however often they are transformed.
    (time(|| { t.forward(&mut d); t.inverse(&mut d) }), made, t.bytes())
}

fn error<T: Real>(fine: &[Cx<Dd<f64>>], y: impl Fn(usize) -> (T, T)) -> f64 {
    let (mut e, mut p) = (0.0, 0.0);
    for (k, f) in fine.iter().enumerate() {
        let (re, im) = y(k);
        e += (f.re - Dd::from_f64(re.to_f64())).to_f64().powi(2) + (f.im - Dd::from_f64(im.to_f64())).to_f64().powi(2);
        p += f.re.hi * f.re.hi + f.im.hi * f.im.hi;
    }
    (e / p as f64).sqrt()
}

fn main() {
    let arg = |i| std::env::args().nth(i).and_then(|s| s.parse().ok());
    let (from, to) = (arg(1).unwrap_or(6), arg(2).unwrap_or(24));
    println!("log2    own us   GF/s | realfft us   GF/s | realfft/own | double-double us  /own | own setup ms  tables MB | error own / realfft, 1e-16");
    for lg in from..=to {
        let len = 1usize << lg;
        // The reference comes first and frees its memory, or 2^24 would not fit into 1.8 GB.
        let v = noise(len, 0);
        let mut fine = vec![Cx::default(); len / 2 + 1];
        RealFft::<Dd<f64>>::new(len).forward(&v.iter().map(|&x| Dd::from_f64(x)).collect::<Vec<_>>(), &mut fine);
        let own_error = {
            let mut o = vec![Cx::default(); len / 2 + 1];
            RealFft::<f64>::new(len).forward(&v, &mut o);
            error::<f64>(&fine, |k| (o[k].re, o[k].im))
        };
        let mut planner = realfft::RealFftPlanner::<f64>::new();
        let (f, b) = (planner.plan_fft_forward(len), planner.plan_fft_inverse(len));
        let (mut x, mut y) = (v, f.make_output_vec());
        let (mut s, mut t) = (f.make_scratch_vec(), b.make_scratch_vec());
        f.process_with_scratch(&mut x, &mut y, &mut s).unwrap();
        let other_error = error::<f64>(&fine, |k| (y[k].re, y[k].im));
        drop(fine);
        x.fill(0.0);
        y.fill(Default::default());
        let other = time(|| {
            f.process_with_scratch(&mut x, &mut y, &mut s).unwrap();
            b.process_with_scratch(&mut y, &mut x, &mut t).unwrap();
        });
        let (own, made, bytes) = there_and_back::<f64>(len);
        let dd = there_and_back::<Dd<f64>>(len).0;
        // The usual count: 2.5 N log2 N operations for each real transform.
        let ops = 5.0 * len as f64 * lg as f64 / 1e9;
        println!(
            "{lg:4} {:9.2} {:6.1} | {:10.2} {:6.1} | {:11.2} | {:16.1} {:5.1} | {:12.2} {:10.2} | {:9.2} / {:.2}",
            own * 1e6, ops / own, other * 1e6, ops / other, other / own, dd * 1e6, dd / own, made * 1e3, bytes as f64 / 1e6, own_error * 1e16, other_error * 1e16
        );
    }
}
