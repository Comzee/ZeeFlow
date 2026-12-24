// SPDX-License-Identifier: MIT
//! The loop filters against what they are designed for.

use dsp_dsd_compensated::{CATALOGUE, design::zero_angles};
use std::f64::consts::TAU;

const RATES: [u32; 8] = [2_822_400, 3_072_000, 5_644_800, 11_289_600, 12_288_000, 22_579_200, 45_158_400, 98_304_000];

#[test]
fn every_modulator_designs_at_every_rate_it_offers() {
    for s in CATALOGUE {
        for hz in RATES {
            if hz < s.from_hz() { assert!(s.tune(hz).is_none(), "{} must refuse {hz}", s.name); continue; }
            let t = s.tune(hz).unwrap();
            let l = &t.filter;
            // SOURCE: public | M. Gerzon, P. Craven, "Optimal noise shaping and dither of digital signals", AES 87th Convention 1989, preprint 2822:
            // the mean of a minimum-phase noise transfer function, in dB over linear frequency, is zero
            let n = 4000;
            let mean = (0..n).map(|i| l.noise_db((i as f64 + 0.5) / (2 * n) as f64)).sum::<f64>() / n as f64;
            assert!(mean.abs() < 0.05, "{} at {hz}: mean {mean} dB", s.name);
            assert!((l.noise_db(0.5) - 20.0 * l.peak_gain.log10()).abs() < 1e-6, "{} at {hz}: the chain does not realise the design", s.name);
        }
    }
}

#[test]
fn zeros_lie_where_they_were_put() {
    // SOURCE: common | roots of the Legendre polynomials (Abramowitz and Stegun, table 25.4)
    let roots: [&[f64]; 2] = [&[0.538_469_310_105_683, 0.906_179_845_938_664], &[0.405_845_151_377_397, 0.741_531_185_599_394, 0.949_107_912_342_759]];
    for (order, roots) in [(5, roots[0]), (7, roots[1])] {
        for (a, r) in zero_angles(order, 0.005).iter().zip(roots) { assert!((a - TAU * 0.005 * r).abs() < 1e-14); }
    }
    let notches = |name, hz| dsp_dsd_compensated::by_name(name).unwrap().tune(hz).unwrap().filter;
    for a in zero_angles(7, 0.0053) { assert!(notches("seven-quad", 11_289_600).noise_db(a / TAU) < -230.0); }
    // the strong ones: 20 kHz at DSD64 (a hair beside the notch: exactly on it the gain is 0/0); from DSD256 up the last two are moved out
    for a in zero_angles(7, 20e3 / 2_822_400.0) { assert!(notches("seven-strong", 2_822_400).noise_db(a / TAU * (1.0 + 1e-12)) < -230.0); }
    for a in [roots[1][0] / 384.0, 1.0 / 352.0, 1.0 / 240.0] { assert!(notches("seven-strong", 22_579_200).noise_db(a) < -230.0); }
}

#[test]
fn tuning_gives_the_same_numbers_every_time() {
    for s in CATALOGUE { assert!(s.tune(22_579_200) == s.tune(22_579_200), "{}", s.name); }
}
