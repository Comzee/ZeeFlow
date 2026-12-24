// SPDX-License-Identifier: MIT
//! Tries other settings of a modulator beside its own:  cargo run --release -p dsp-dsd-words --example words_choose -- 1024 noise seven-swing-deep
use dsp_dsd_words::*;
use std::sync::Arc;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [rate, table, name] = &args[..] else { panic!("rate table name") };
    let base = *by_name(name).unwrap();
    let mut registry = dsp_api::Registry::new();
    for dither in [0.3, 0.5, 0.75, 1.0] {
        for margin in [0.2, 0.8] {
            let mut spec = Spec { dither, ..base };
            spec.ladder.margin = margin;
            registry.add_modulator(&format!("dither-{dither}-margin-{margin}"), Arc::new(move |s| (0..s.channels as u64).map(|c| spec.build(s.rate_hz, c + 1)).collect()));
        }
    }
    dsp_dsd_meter::report(&registry, [table.clone(), rate.clone()].into_iter());
}
