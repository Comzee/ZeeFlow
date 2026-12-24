// SPDX-License-Identifier: MIT
//! Choosing a plan. Which one comes out depends on the machine, so the tests check that it is allowed and works.
use crate::common::random_fir;
use dsp_fast_fir::measure::{candidates, choose, plan_bytes, Limits, Speed};
use dsp_fast_fir::plan::Plan;
use dsp_fast_fir::stream::FastFir;

#[test]
fn the_chosen_plan_respects_the_limits() {
    let speed = Speed::measure::<f64>(1 << 14);
    for (up, down, taps) in [(1, 1, 64), (1, 1, 30000), (16, 1, 65536), (1, 8, 20000), (160, 147, 40000)] {
        let fir = random_fir(up, down, taps);
        for wait in [0, 100, 5000] {
            let limits = Limits { wait, bytes: 50_000_000 };
            let plan = choose::<f64>(&fir, &limits, &speed);
            assert!(plan.wait() * down as usize <= wait, "{plan}");
            assert!(plan_bytes::<f64>(&fir, &plan).unwrap() <= limits.bytes);
            assert!(wait > 0 || plan == Plan::Direct);
            FastFir::<f64>::new(&fir, plan, 1).unwrap().converter();
        }
    }
    // A long filter with time to wait must not end up as a plain sum.
    assert!(choose::<f64>(&random_fir(1, 1, 30000), &Limits { wait: 5000, bytes: 1 << 30 }, &speed) != Plan::Direct);
}

#[test]
fn plans_print_and_parse() {
    let fir = random_fir(1, 1, 3000);
    for plan in candidates::<f64>(&fir, &Limits { wait: 5000, bytes: 1 << 30 }) {
        assert_eq!(plan.to_string().parse::<Plan>().unwrap(), plan);
    }
}
