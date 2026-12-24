// SPDX-License-Identifier: MIT
//! The survey: what moves the edge of `bell-clean` and what does not.

use dsp_api::{FirDesign, Registry};
use dsp_gauss::{Follow, Survey, find};
use std::f64::consts::TAU;
use std::sync::Arc;

/// `count` frames of one repeated comb of lines, `from..1023` of 1024 to Nyquist.
fn comb(from: usize, level: f64, count: usize) -> Vec<f64> {
    let frame: Vec<f64> =
        (0..2048).map(|i| (from..1023).step_by(3).map(|k| level * (TAU * (k * i) as f64 / 2048.0).cos()).sum::<f64>()).collect();
    frame.repeat(count)
}

#[test]
fn rising_noise_moves_the_edge_and_music_does_not() {
    let heard = |x: &[f64]| {
        let mut s = Survey::default();
        s.observe(x);
        s.strength()
    };
    let tone: Vec<f64> = (0..20_480).map(|i| (3.0 * i as f64).sin()).collect();
    assert_eq!(heard(&tone), 0.0, "one loud line at the top");
    // One broken sample in every frame counts as silence, not as a loud click that hides the rise.
    // SOURCE: own | docs/dsp/gauss-notes.md "Extreme inputs"
    let mut broken = comb(903, 0.01, 16);
    broken.iter_mut().step_by(1024).for_each(|x| *x = 1e99);
    assert_eq!(heard(&broken), 1.0, "rising noise with broken samples in it");
    assert_eq!(heard(&comb(10, 0.01, 16)), 0.0, "a flat spectrum");
    assert_eq!(heard(&vec![0.0; 40_000]), 0.0);
    assert_eq!(heard(&comb(903, 0.01, 7)), 0.0, "too short to tell");
    assert_eq!(heard(&comb(903, 0.01, 16)), 1.0);
    // A burst that fills an eighth of the time.
    assert_eq!(heard(&[comb(903, 0.01, 4), comb(10, 0.01, 28)].concat()), 0.0);
}

#[test]
fn pieces_channels_and_broken_samples() {
    let rise = comb(903, 0.01, 16);
    let mut whole = Survey::default();
    whole.observe(&rise);
    let mut pieces = Survey::default();
    pieces.observe(&[f64::NAN, f64::INFINITY, -1e300]);
    pieces.end_channel();
    rise.chunks(17).for_each(|b| pieces.observe(b));
    assert_eq!(whole.filter(), pieces.filter());
}

#[test]
fn the_edge_moves_down_by_one_width_at_most() {
    let mut s = Survey::default();
    let rest = find("bell-clean").unwrap();
    assert_eq!(s.filter(), rest);
    s.observe(&comb(903, 0.01, 16));
    for source in [44_100, 96_000] {
        let (low, high) = (s.filter().bell(source, 16 * source), rest.bell(source, 16 * source));
        assert!((high.cut_nyquists() - low.cut_nyquists() - high.width()).abs() < 1e-6);
        assert_eq!(s.filter().design(source, 2 * source).unwrap().taps.len(), rest.design(source, 2 * source).unwrap().taps.len());
    }
}

#[test]
fn all_twelve_register() {
    let mut r = Registry::new();
    dsp_gauss::register(&mut r, &(Arc::new(dsp_basic::convolve::resamplers) as dsp_api::registry::Convolver));
    let names = r.names(dsp_api::Kind::Filter);
    assert_eq!(names.len(), 12);
    for name in names {
        assert_eq!(r.filter(&name).unwrap()(44_100, 352_800, 2).unwrap().len(), 2, "{name}");
    }
    assert!(r.filter("bell-clean-follow").unwrap()(48_000, 44_100, 2).is_none());
}

/// What the list of filters says is offered is what can be made.
#[test]
fn descriptions_are_complete_and_offers_are_true() {
    let mut registry = dsp_api::Registry::new();
    dsp_gauss::register(&mut registry, &(std::sync::Arc::new(dsp_convolver::resamplers) as dsp_api::registry::Convolver));
    for name in registry.names(dsp_api::Kind::Filter) {
        let offers = registry.about(dsp_api::Kind::Filter, &name).expect("described").offers.clone().expect("says what it offers");
        for (source, output) in [(44_100, 88_200), (44_100, 48_000), (44_100, 705_600), (44_100, 768_000), (96_000, 768_000), (96_000, 44_100), (48_000, 48_000), (44_100, 45_158_400), (0, 48_000), (48_000, 0)] {
            let made = registry.filter(&name).unwrap()(source, output, 1).is_some();
            assert_eq!(offers(source, output), made, "{name} from {source} to {output} Hz");
        }
    }
}

#[test]
fn the_list_offers_what_the_filter_makes() {
    let mut r = dsp_api::Registry::new();
    dsp_gauss::register(&mut r, &(std::sync::Arc::new(|_: &dsp_api::Fir, _| None) as dsp_api::registry::Convolver));
    let offers = r.about(dsp_api::Kind::Filter, "bell-clean-follow").unwrap().offers.clone().unwrap();
    for (source, output, can) in [(44_100, 44_101, false), (44_100, 768_000, true), (48_000, 44_100, false), (96_000, 96_000, true), (192_000, 705_600, true)] {
        assert_eq!((offers(source, output), Follow::new(source, output, 1).is_some()), (can, can), "{source} to {output}");
    }
}
