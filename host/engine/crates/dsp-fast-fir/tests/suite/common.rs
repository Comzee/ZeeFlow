// SPDX-License-Identifier: MIT
use dsp_api::{Fir, Phase};
use dsp_fast_fir::exact::Exact;
use dsp_fast_fir::num::Dd;
pub use crate::stand_in::noise;

/// White noise for taps: every tap matters, so a misplaced one cannot hide.
pub fn random_fir(up: u32, down: u32, taps: usize) -> Fir {
    Fir { name: "noise", up, down, taps: noise(taps, 11), centre: 0.0, phase: Phase::Linear }
}

/// Output sample `n` with no rounding until the end.
pub fn exact_output(fir: &Fir, x: &[f64], n: usize) -> Dd<f64> {
    let mut sum = Exact::default();
    let at = n * fir.down as usize;
    for (k, &x) in x.iter().enumerate() {
        if let Some(&h) = at.checked_sub(k * fir.up as usize).and_then(|i| fir.taps.get(i)) {
            sum.add_product(h, x);
        }
    }
    sum.value()
}
