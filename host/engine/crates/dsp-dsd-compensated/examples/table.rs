// SPDX-License-Identifier: MIT
//! Measures the modulators of this crate:  cargo run --release -p dsp-dsd-compensated --example table -- noise 256 seven

fn main() {
    let mut registry = dsp_api::Registry::new();
    dsp_dsd_compensated::register(&mut registry);
    dsp_dsd_meter::report(&registry, std::env::args().skip(1));
}
