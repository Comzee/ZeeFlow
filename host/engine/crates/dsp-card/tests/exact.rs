// SPDX-License-Identifier: MIT
//! The error against the exact sum, on the processor and, with the feature and a card, on the card.
mod common;
#[path = "common/exact.rs"]
mod exact;
use dsp_api::Fir;
use dsp_card::{layout::Cut, Offload, Outcome, Placement, Settings, Work};
use common::*;

/// (rms, largest) error of `count` output samples, in dB re full scale, for white noise with peaks at full scale.
/// Nothing if any of it was computed elsewhere than `place` says.
fn measure(offload: &Offload, place: &Outcome, fir: &Fir, cut: Cut, count: usize) -> Option<(f64, f64)> {
    let (up, down) = (fir.up as usize, fir.down as usize);
    let mut s = Settings::new(44_100);
    s.cut = cut;
    s.patience = Some(std::time::Duration::from_secs(10));
    let mut open = offload.open(Work::Filter, &[fir], 1, s);
    if open.outcome != *place { return None; }
    let c = &mut open.channels[0];
    let n = (fir.taps.len() / up).max(c.cycle_in()) + c.cycle_in() + 1000;
    let x = noise(n, 31);
    let y = play(c, &x, 4096);
    if *place == Outcome::Card && c.counts().processor > 0 { return None; }
    let errors: Vec<f64> = (0..count).map(|i| {
        let m = (i * 7919 + 13) * (y.len() / 7919 / count).max(1) % y.len();
        exact::error(y[m], exact::output(&x, &fir.taps, up, down, m))
    }).collect();
    Some((db(rms(errors.iter().copied())), db(errors.iter().fold(0.0, |a, e| a.max(e.abs())))))
}

#[test]
fn error_against_the_exact_sum() {
    let places = [(Outcome::Processor, Offload::new(Placement::OFF)), (Outcome::Card, Offload::new(Placement { memory_limit: 600 << 20, ..Placement::EVERYTHING }))];
    for (taps, up, down, block, count) in [(4000, 1, 1, 2048, 2000), (65_536, 1, 1, 256, 1000), (65_537, 16, 1, 4096, 2000), (100_001, 160, 147, 128, 2000), (1 << 20, 16, 1, 16_384, 1000), (1 << 20, 256, 1, 2048, 2000), (1 << 20, 1, 1, 65_536, 60), (1 << 24, 256, 1, 16_384, 300)] {
        let fir = lowpass(taps, up, down);
        for (place, offload) in &places {
            let Some((rms, max)) = measure(offload, place, &fir, Cut { block: Some(block), ..Cut::default() }, count) else { println!("{place}: not available or late, not measured"); continue };
            println!("{place} {taps:8} taps {up}/{down} block {block:6}: rms {rms:.1} dBFS, largest {max:.1} dBFS");
            assert!(rms < -305.0 && max < -290.0, "{place}, {taps} taps {up}/{down}: {rms} {max}");
        }
    }
}
