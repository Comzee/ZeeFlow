// SPDX-License-Identifier: MIT
//! The first and the last samples of a recording, through the registry and the engine's convolver as the host runs them.

use dsp_api::{Kind, Registry, Resampler};
use std::sync::Arc;

fn run(r: &mut dyn Resampler, x: &[f64]) -> Vec<f64> {
    let mut y = Vec::new();
    for block in x.chunks(37) {
        r.process(block, &mut y);
    }
    r.flush(&mut y);
    y
}

/// A short recording must sound the same alone and between two stretches of silence.
// SOURCE: own | docs/dsp/gauss-notes.md "Ends and timing"
#[test]
fn silence_around_a_recording_changes_nothing() {
    let x = [1.0, -0.1, 0.24, 0.34, -1.0];
    let mut registry = Registry::new();
    dsp_gauss::register(&mut registry, &(Arc::new(dsp_convolver::resamplers) as _));
    for name in registry.names(Kind::Filter) {
        if name == "bell-clean-follow" { continue } // no convolver: it gives its whole tail and tells its delay
        for (a, b) in [(44_100u32, 48_000u32), (48_000, 44_100), (44_100, 1_411_200), (96_000, 44_100)] {
            let Some(mut made) = registry.filter(&name).unwrap()(a, b, 1) else { continue };
            // Whole periods of both rates, and longer than any filter here.
            let silence = 10_000usize.next_multiple_of((1..=a).find(|n| (*n as u64 * b as u64).is_multiple_of(a as u64)).unwrap() as usize);
            let padded: Vec<f64> = [vec![0.0; silence], x.to_vec(), vec![0.0; silence]].concat();
            let (alone, between) = (run(&mut *made[0], &x), run(&mut *made[0], &padded));
            assert_eq!(alone.len(), (x.len() * b as usize).div_ceil(a as usize), "{name} {a} -> {b}");
            let first = silence * b as usize / a as usize;
            let worst = alone.iter().zip(&between[first..]).map(|(p, q)| (p - q).abs()).fold(0.0, f64::max);
            assert!(worst < 1e-12, "{name} {a} -> {b}: {worst:e}");
        }
    }
}
