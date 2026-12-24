// SPDX-License-Identifier: MIT
//! Measures the modulators of this crate:  cargo run --release -p dsp-dsd-follow --example follow_table -- noise 256 seven

fn main() {
    let mut registry = dsp_api::Registry::new();
    dsp_dsd_follow::register(&mut registry);
    dsp_dsd_meter::report(&registry, std::env::args().skip(1));
}
