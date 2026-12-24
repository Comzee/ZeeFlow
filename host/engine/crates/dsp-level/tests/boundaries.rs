// SPDX-License-Identifier: MIT
//! SOURCE: own | docs/dsp/level-notes.md "Analysis boundaries", "Missing lanes", "Incomplete tags" and "Holding a tone".
use dsp_api::{Process, Resampler};
use dsp_level::analysis::{Analyser, STEREO};
use dsp_level::knee::{Hold, KneeLimiter};
use dsp_level::limiter::{LimiterSettings, LinkedLimiter};
use dsp_level::loudness::{Level, Peak, TrackLevel};
use dsp_level::settings::{Adaptive, LevelSettings, Output};
use dsp_level::units::gain_to_db;

struct Pass;
impl Resampler for Pass {
    fn process(&mut self, x: &[f64], out: &mut Vec<f64>) { out.extend_from_slice(x); }
    fn flush(&mut self, _: &mut Vec<f64>) {}
    fn reset(&mut self) {}
    fn max_output(&self, n: usize) -> usize { n }
    fn delay(&self) -> f64 { 0.0 }
}

#[test]
fn a_chain_without_a_tail_has_a_last_peak() {
    for x in [&[1.0][..], &[0.2, 0.0, -1.0], &[0.1, 1.0, 0.95]] {
        let mut a = Analyser::through(48_000, &[1.0], || Box::new(Pass));
        a.feed(&[x]);
        assert_eq!(a.finish().true_peak, 1.0);
    }
}

#[test]
fn analysis_accumulates_in_sample_order() {
    let mut x: Vec<_> = (0..24_000).map(|i| (i as f64 * 0.73).sin()).collect();
    x[..3].copy_from_slice(&[f64::MAX, f64::NAN, f64::NEG_INFINITY]);
    let run = |n| {
        let mut a = Analyser::new(48_000, STEREO);
        for b in x.chunks(n) { a.feed(&[b, b]); }
        a.finish()
    };
    let a = run(1);
    assert_eq!(a, run(x.len()));
    assert!(a.loudness().unwrap().is_finite() && (1.0..1.5).contains(&a.true_peak));
}

#[test]
fn missing_lane_cannot_play_stale_audio() {
    let mut l = LinkedLimiter::new(768_000, 2, LimiterSettings::PCM);
    let n = l.delay();
    l.process(&mut [&mut [0.0], &mut [0.8]]);
    l.process(&mut [&mut vec![0.0; 2 * n - 1]]);
    let mut b = [0.0];
    l.process(&mut [&mut [0.0], &mut b]);
    assert_eq!(b, [0.0]);
    l.process(&mut [&mut [2.0], &mut [0.0]]);
    assert_eq!(l.events(), 1);
    l.process(&mut [&mut [2.0; 32], &mut [0.0; 32]]);
    assert_eq!(l.events(), 1);
}

#[test]
fn peak_and_loudness_fall_back_independently() {
    let mut s = LevelSettings { adaptive: Adaptive::Album, ..Default::default() };
    let mut tags = TrackLevel::from_tags([("REPLAYGAIN_TRACK_GAIN", "-2dB"), ("REPLAYGAIN_ALBUM_PEAK", "1")]);
    let db = |s: &LevelSettings, t: &TrackLevel| gain_to_db(s.gain(Output::Pcm, t));
    assert!((db(&s, &tags) + 5.0).abs() < 1e-10);
    tags.album = Some(Level { loudness_lufs: Some(f64::NEG_INFINITY), peak: None });
    assert_eq!(s.gain(Output::Pcm, &tags), 0.0);
    tags.album = Some(Level { loudness_lufs: None, peak: Some(Peak::True(6.0)) });
    s.adaptive = Adaptive::Track;
    assert!((db(&s, &tags) + 6.3).abs() < 1e-10);
}

#[test]
fn a_small_onset_overshoot_cannot_end_the_long_hold_early() {
    let mut l = KneeLimiter::new(48_000, Hold::Long);
    let mut x = vec![1.4; 48_000];
    x[0] += 1e-6;
    x.resize(5 * 48_000, 0.0);
    x.push(0.5);
    x.resize(x.len() + l.delay(), 0.0);
    l.process(&mut x);
    assert!((x[x.len() - 1] - 0.5 / 1.400001).abs() < 1e-6);
}

#[test]
fn a_damaged_range_cannot_select_full_volume() {
    use dsp_level::settings::VolumeMode;
    for bad in [f64::NAN, f64::NEG_INFINITY, f64::INFINITY] {
        for mode in [VolumeMode::from_ends(bad, 0.0), VolumeMode::from_ends(0.0, bad)] {
            let s = LevelSettings { mode, ..Default::default() };
            assert_eq!(s.gain(Output::Pcm, &TrackLevel::default()), 0.0);
        }
    }
}

#[test]
fn original_samples_bound_the_interpolated_peak() {
    let mut a = Analyser::new(48_000, &[1.0]);
    a.feed(&[&[1.0]]);
    let result = a.finish();
    assert!(result.true_peak >= result.sample_peak);
}
