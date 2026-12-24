// SPDX-License-Identifier: MIT
//! Measures the modulators of this crate:  cargo run --release -p dsp-dsd-words --example words_table -- converter 1024 seven

fn main() {
    let mut registry = dsp_api::Registry::new();
    dsp_dsd_words::register(&mut registry);
    dsp_dsd_meter::report(&registry, std::env::args().skip(1));
}
