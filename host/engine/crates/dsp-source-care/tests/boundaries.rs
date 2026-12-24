// SPDX-License-Identifier: MIT
//! SOURCE: own | docs/dsp/source-care-notes.md "Meter boundaries", "Reliable pairs", "Nearest peak" and "Counter inputs".
mod common;
use common::*;
use dsp_api::FirDesign;
use dsp_source_care::{
    clean_edge::CleanEdge, clip::{Limiting, PileUp},
    declip::{Declip, PeakLift}, edge::EdgeCounter,
    loudness::Loudness, meter::{Spectrogram, Word}, scan::Scan,
};

#[test]
fn loudest_window_can_straddle_any_boundary() {
    for (offset, len, total) in [(0, 2000, 2000), (1200, 2400, 4800), (503, 2400, 2903), (4800, 200, 5000)] {
        let mut x = vec![0.0; total];
        x[offset..offset + len].fill(0.5);
        let mut s = Scan::new(48_000, 1);
        for part in x.chunks(739) { s.push(&[part]); }
        let expected = 10.0 * (0.25 * len as f64 / total.min(2400) as f64).log10();
        assert!((s.finish().0.peak_rms_db - expected).abs() < 1e-10);
    }
}

#[test]
fn real_spectrum_endpoints_and_channel_order() {
    let mut spec = Spectrogram::new(48_000, Word::Float64);
    let mut x = vec![0.5; 48_000];
    for bin in [0, 2048] {
        spec.reset();
        let mut level = 0.0;
        spec.push(&x, |s| level = s[bin]);
        assert!((level + 6.0206).abs() < 1e-4);
        x.iter_mut().step_by(2).for_each(|x| *x = -*x);
    }
    let y = sine(48_000, 997.0, 0.7, x.len());
    let read = |n| {
        let mut l = Loudness::new(48_000, &[1.0, 1.41]);
        for (a, b) in x.chunks(n).zip(y.chunks(n)) { l.push(&[a, b]); }
        (l.integrated(), l.max_momentary())
    };
    assert_eq!(read(1), read(x.len()));
}

#[test]
fn nearest_peak_equals_the_maximum_of_all_lobes() {
    let what = Limiting { ceiling: 1.0, mean_excess_db: 1.5 };
    let mut x = vec![0.25; 4096];
    for i in [0, 120, 150, 313, 1023, 1024, 4095] { x[i] = -1.0; }
    x[2000..3000].fill(1.0);
    let y = aligned(PeakLift::new(44_100, what), &x);
    for (i, &actual) in y.iter().enumerate() {
        let mut nearest = 64;
        for j in i.saturating_sub(64)..(i + 65).min(x.len()) {
            if x[j].abs() == 1.0 { nearest = nearest.min(j.abs_diff(i)); }
        }
        let weight = 0.5 + 0.5 * (std::f64::consts::PI * nearest as f64 / 64.0).cos();
        assert_eq!(actual, x[i] * 10f64.powf(1.5 * weight / 20.0));
    }
    for db in [f64::NAN, f64::INFINITY, -1.0] {
        assert_eq!(aligned(PeakLift::new(44_100, Limiting { mean_excess_db: db, ..what }), &x), x);
    }
}

#[test]
fn an_uncut_sweep_is_not_a_limited_master() {
    let mut p = PileUp::new(44_100);
    for i in 0..220_500 {
        let t = i as f64 / 44_100.0;
        p.push(&[(std::f64::consts::TAU * t * (50.0 + 1800.0 * t)).sin()]);
    }
    assert!(p.limiting().is_none());
}

#[test]
fn reliable_pairs_predict_short_clipped_crests() {
    for hz in [40.0, 997.0, 5000.0, 19000.0] {
        let x = sine(44_100, hz, 1.0, 11_025);
        let cut: Vec<_> = x.iter().map(|v| v.clamp(-0.8, 0.8)).collect();
        let y = aligned(Declip::new(44_100), &cut);
        for ((original, clipped), rebuilt) in x.iter().zip(cut).zip(y) {
            if *original == clipped { assert_eq!(rebuilt, clipped); }
            assert!((rebuilt - original).abs() < 1e-6);
        }
        assert_eq!(aligned(Declip::new(44_100), &x), x);
    }
}

#[test]
fn malformed_edges_are_inert_and_stereo_indications_count_both_lanes() {
    let mut c = EdgeCounter::with_edges(48_000, &[0.0, -1.0, f64::NAN, 1e-300, f64::INFINITY]);
    c.push(&[0.5; 700], |_| unreachable!());
    assert_eq!(c.counts().count(), 0);
    let mut s = Scan::new(48_000, 2);
    let mut x = vec![0.0; 24000];
    x[12000] = 1.0;
    s.push(&[&x, &x]);
    assert_eq!(s.channel_incidents(), 2);
    assert_eq!(s.finish().0.incidents, 1);
}

// SOURCE: public | Sautium, HQPlayer atlas v1, 2026, aclean-filters, CC BY 4.0, https://sautium.net/hqplayer/concepts/aclean-filters/
// Crossings from the published tables, used as test frequencies.
#[test]
fn measured_falls_have_distinct_shapes_and_scale_in_two_families() {
    for (f, low, high) in [
        (CleanEdge::bell(), [18128., 19097., 21796.], [26828., 30735., 41619.]),
        (CleanEdge::wide(), [18149., 19034., 21422.], [26924., 30482., 40093.]),
        (CleanEdge::steep(), [18466., 19173., 21038.], [28196., 31041., 38547.]),
    ] {
        for (r, edge, up) in [(44100, low, 16), (48000, low, 16), (88200, high, 8), (96000, high, 8)] {
            let fir = f.design(r, r * up).unwrap();
            assert_eq!(fir.taps, f.design(r, r * up).unwrap().taps);
            assert!(fir.taps.iter().eq(fir.taps.iter().rev()));
            for (hz, expected) in edge.iter().zip([-0.1, -3., -100.]) {
                let at = |delta: f64| response_db(&fir.taps, (hz + delta) / 705600.0) - 20.0 * (up as f64).log10();
                assert!(at(-15.) >= expected && at(15.) <= expected);
            }
        }
    }
}
