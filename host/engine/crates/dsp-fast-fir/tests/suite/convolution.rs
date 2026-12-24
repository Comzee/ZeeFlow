// SPDX-License-Identifier: MIT
//! Every plan against sums of products without any rounding.
use crate::common::*;
use dsp_api::Resampler;
use dsp_fast_fir::num::{Dd, Real};
use dsp_fast_fir::stream::FastFir;

/// Runs a plan and hands every so many output samples to `check`, beside the exact sum.
fn compare<T: Real>(up: u32, down: u32, taps: usize, input: usize, plan: &str, mut check: impl FnMut(f64, Dd<f64>)) {
    let fir = random_fir(up, down, taps);
    let x = noise(input, 3);
    let mut c = FastFir::<T>::new(&fir, plan.parse().unwrap(), 1).unwrap().converter();
    let mut y = vec![];
    for x in x.chunks(977) {
        c.process(x, &mut y);
    }
    c.flush(&mut y);
    let whole = ((input - 1) * up as usize + taps - 1) / down as usize + 1;
    // a filter with fewer taps than `up` may be followed by the zeros up to the next input
    assert!(y.len() == whole || taps < up as usize && y.len() > whole && y.len() - whole < up as usize, "{plan} {up}/{down}: {} for {whole}", y.len());
    for n in (0..y.len()).step_by((y.len() / 1500).max(1)) {
        check(y[n], exact_output(&fir, &x, n));
    }
}

/// Largest error of a plan, relative to the rms of the exact output.
fn error<T: Real>(up: u32, down: u32, taps: usize, input: usize, plan: &str) -> f64 {
    let (mut worst, mut power, mut count) = (0f64, 0f64, 0.0);
    compare::<T>(up, down, taps, input, plan, |y, e| {
        worst = worst.max((Dd { hi: y, lo: 0.0 } - e).to_f64().abs());
        power += e.hi * e.hi;
        count += 1.0;
    });
    worst / (power / count).sqrt()
}

const RATES: [(u32, u32); 8] = [(1, 1), (2, 1), (16, 1), (1, 2), (1, 16), (160, 147), (147, 160), (3, 5)];

/// With 160 x 147 branches, long transforms would only take memory.
fn sensible(up: u32, down: u32, plan: &str) -> bool {
    up * down < 100 || !plan.contains(":4096:")
}

const PLANS: [&str; 10] = [
    "direct",
    "save:32:4:1",
    "save:64:32:1",
    "add:64:32:1",
    "save:256:64:3",
    "add:256:64:3",
    "save:4096:1024:1",
    "add:4096:1364:2",
    "graded-save:16:4",
    "graded-add:16:8",
];

#[test]
fn every_plan_gives_the_exact_sum_in_double() {
    for (up, down) in RATES {
        for plan in PLANS.into_iter().filter(|p| sensible(up, down, p)) {
            for taps in [1, 64, 3001] {
                let e = error::<f64>(up, down, taps, 1500, plan);
                assert!(e < 1e-14, "{plan} {up}/{down} {taps} taps: {e:e}");
            }
        }
    }
}

/// One partition: any block that leaves room for the taps, longer than half the transform too.
#[test]
fn unpartitioned_with_long_blocks() {
    for plan in ["save:512:384:1", "add:512:384:1", "save:512:384:2", "save:512:24:1", "add:512:480:1"] {
        for (up, down) in [(1, 1), (2, 1), (16, 1), (1, 2), (3, 5)] {
            let e = error::<f64>(up, down, 30, 9000, plan);
            assert!(e < 1e-14, "{plan} {up}/{down}: {e:e}");
        }
    }
    // Long transforms for each of 23520 branches: refused, not attempted.
    assert!(FastFir::<f64>::new(&random_fir(160, 147, 1000), "save:32768:16384:1".parse().unwrap(), 1).is_err());
    let fir = random_fir(1, 1, 1001);
    assert!(FastFir::<f64>::new(&fir, "save:4096:3096:1".parse().unwrap(), 1).is_ok());
    assert!(FastFir::<f64>::new(&fir, "save:4096:3100:1".parse().unwrap(), 1).is_err());
}

/// The output must be the exact sum, rounded once.
#[test]
fn double_double_is_correct_to_the_last_bit() {
    for (up, down) in RATES {
        for plan in PLANS.into_iter().filter(|p| sensible(up, down, p)) {
            compare::<Dd<f64>>(up, down, 3001, 1500, plan, |y, e| assert_eq!(y, e.hi, "{plan} {up}/{down}"));
        }
    }
}
