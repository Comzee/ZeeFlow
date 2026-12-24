// SPDX-License-Identifier: MIT
//! What the filters do, against the published figures of filters that do the same job.
// SOURCE: public | Sautium, HQPlayer atlas, dataset hqp-atlas v1, 2026-11-19, CC BY 4.0, https://sautium.net/hqplayer/atlas/

use dsp_api::FirDesign;
use dsp_fir_tools::measure::figures;
use dsp_long_sinc::{FLATTOP_FIXED, FLATTOP_LONG, FLATTOP_SHORT, GAUSS_EARLY, GAUSS_LATE, LongSinc};

/// -0.1, -3, -100 dB in Hz; ringing before the peak above -60, -100, -140 dB and the non-zero length in ms.
type Published = [([f64; 3], [f64; 4]); 4];
const PAIRS: [(u32, u32); 4] = [(44100, 705600), (48000, 768000), (88200, 705600), (96000, 768000)];

fn check(design: LongSinc, published: Published) {
    for ((source, output), (edges, times)) in PAIRS.into_iter().zip(published) {
        let f = figures(&design.design(source, output).unwrap(), source);
        println!("{} {source} {output} {f:?}", design.name);
        for (got, want) in [f.edges[0], f.edges[1], f.edges[3]].into_iter().zip(edges) {
            assert!((got - want).abs() < 0.6, "{} {source}: {got} Hz, published {want}", design.name); // printed to 1 Hz
        }
        for (i, (got, want)) in [f.before[0], f.before[1], f.before[2], f.nonzero_ms].into_iter().zip(times).enumerate() {
            // Printed to 0.1 ms. The end of the wide Gaussian hangs on two samples within 1e-5 of half a 32-bit step,
            // which moves its non-zero length by 0.1 ms.
            let slack = if i == 3 { 0.16 } else { 0.051 };
            assert!((got - want).abs() < slack, "{} {source}: {got} ms, published {want}", design.name);
        }
        assert_eq!(f.before, f.after);
        let cut = design.edge.0 as f64 / design.edge.1 as f64 * source as f64 / 2.0;
        assert!((f.edges[2] - cut).abs() < 0.2, "{f:?}"); // half amplitude is -6.02 dB, not -6
        let deep = if design.name.starts_with("gauss") { -290.0 } else { -260.0 }; // design/windows.py: -327 and -267 dB
        assert!(f.lobes < deep && f.images < -280.0 && f.ripple < 1e-12 && f.edges[4] < source as f64 / 2.0, "{f:?}");
    }
}

#[test]
fn flattop_short() {
    check(
        FLATTOP_SHORT,
        [
            ([20971.0, 21009.0, 21112.0], [5.2, 22.6, 32.6, 78.4]),
            ([22826.0, 22867.0, 22979.0], [4.8, 20.7, 30.0, 72.0]),
            ([41942.0, 42018.0, 42224.0], [2.6, 11.3, 16.3, 39.2]),
            ([45651.0, 45734.0, 45959.0], [2.4, 10.4, 15.0, 36.0]),
        ],
    );
}

#[test]
fn flattop_long() {
    check(
        FLATTOP_LONG,
        [
            ([21022.0, 21024.0, 21030.0], [7.5, 160.2, 440.6, 1158.8]),
            ([22881.0, 22883.0, 22890.0], [6.9, 147.1, 404.8, 1064.7]),
            ([42047.0, 42049.0, 42055.0], [3.7, 135.0, 414.4, 1130.7]),
            ([45765.0, 45768.0, 45775.0], [3.4, 124.0, 380.7, 1038.8]),
        ],
    );
}

#[test]
fn flattop_fixed_is_flattop_long_at_sixteen_times_the_base_rate() {
    for (source, output) in PAIRS {
        assert_eq!(FLATTOP_FIXED.design(source, output).unwrap().taps, FLATTOP_LONG.design(source, output).unwrap().taps);
    }
}

/// At the highest ratio the fixed length leaves 512 taps per source sample: the widest edge of all, and it still closes
/// before Nyquist.
#[test]
fn flattop_fixed_still_works_at_dsd2048() {
    let f = figures(&FLATTOP_FIXED.design(44100, 90_316_800).unwrap(), 44100);
    println!("{f:?}");
    assert!(f.edges[0] > 20_500.0 && f.edges[4] < 22_000.0 && f.images < -260.0 && f.ripple < 1e-6, "{f:?}");
}

#[test]
fn gauss_late() {
    check(
        GAUSS_LATE,
        [
            ([21790.0, 21793.0, 21801.0], [7.2, 161.3, 307.1, 851.3]),
            ([23717.0, 23720.0, 23729.0], [6.6, 148.2, 282.1, 782.1]),
            ([43584.0, 43587.0, 43595.0], [3.6, 132.3, 288.8, 824.0]),
            ([47438.0, 47441.0, 47450.0], [3.3, 121.6, 265.3, 757.1]),
        ],
    );
}

#[test]
fn gauss_early() {
    check(
        GAUSS_EARLY,
        [
            ([20509.0, 20512.0, 20520.0], [7.7, 163.7, 308.8, 851.3]),
            ([22322.0, 22326.0, 22335.0], [7.0, 150.4, 283.7, 782.1]),
            ([41021.0, 41024.0, 41032.0], [3.8, 134.9, 290.7, 824.1]),
            ([44649.0, 44652.0, 44661.0], [3.5, 124.0, 267.0, 757.1]),
        ],
    );
}
