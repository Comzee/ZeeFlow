// SPDX-License-Identifier: MIT
use dsp_level::advice::*;
use dsp_api::Phase;
use dsp_level::loudness::*;
use dsp_level::settings::*;
use dsp_level::units::*;

const NOTHING: TrackLevel = TrackLevel { track: None, album: None };

fn db(s: &LevelSettings, track: &TrackLevel) -> f64 { gain_to_db(s.gain(Output::Dsd, track)) }
fn known(lufs: f64, peak: f64) -> Option<Level> { Some(Level { loudness_lufs: Some(lufs), peak: Some(Peak::True(peak)) }) }
fn near(a: f64, b: f64) { assert!((a - b).abs() < 1e-9, "{a} for {b}"); }

#[test]
fn volume_modes() {
    let s = LevelSettings::default();
    near(db(&s, &NOTHING), -3.0);
    near(db(&LevelSettings { volume_db: 5.0, ..s }, &NOTHING), 0.0);
    near(db(&LevelSettings { volume_db: f64::NAN, ..s }, &NOTHING), -60.0);
    near(db(&LevelSettings { mode: VolumeMode::from_ends(-12.0, -12.0), ..s }, &NOTHING), -12.0);
    let (usual, extra) = (db(&LevelSettings { mode: VolumeMode::FixedUsual, ..s }, &NOTHING), db(&LevelSettings { mode: VolumeMode::FixedExtra, ..s }, &NOTHING));
    println!("fixed volumes: {usual:.3} and {extra:.3} dB");
    assert!((usual + 3.0).abs() < 0.1 && (extra + 6.0).abs() < 0.1);
    let all = LevelSettings { mode: VolumeMode::from_ends(0.0, 0.0), invert: true, pcm_compensation_db: -3.0, adaptive: Adaptive::Track, ..s };
    assert_eq!(all.gain(Output::Pcm, &NOTHING), 1.0);
    assert_eq!(LevelSettings { mute: true, ..all }.gain(Output::Pcm, &NOTHING), 0.0);
}

#[test]
fn polarity_and_dac_compensation() {
    let s = LevelSettings { invert: true, pcm_compensation_db: -3.5, ..Default::default() };
    near(s.gain(Output::Pcm, &NOTHING), -db_to_gain(-6.5));
    near(s.gain(Output::Dsd, &NOTHING), -db_to_gain(-3.0));
    assert!(DAC_COMPENSATION.iter().all(|&(_, least, most)| least <= most && most <= 0.0 && least >= -6.0));
}

#[test]
fn adaptive_gain_and_the_guard() {
    let s = LevelSettings { volume_db: 0.0, guard_extra_db: None, ..Default::default() };
    let both = TrackLevel { track: known(-10.0, 1.0), album: known(-14.0, 2.0) };
    near(db(&s, &both), 0.0);
    near(db(&LevelSettings { adaptive: Adaptive::Track, ..s }, &both), -8.0);
    near(db(&LevelSettings { adaptive: Adaptive::Album, ..s }, &both), -4.0);
    near(db(&LevelSettings { adaptive: Adaptive::Album, ..s }, &TrackLevel { album: None, ..both }), -8.0);
    near(db(&LevelSettings { adaptive: Adaptive::Track, ..s }, &NOTHING), s.unknown_db);

    let guarded = LevelSettings { guard_extra_db: Some(0.0), ..s };
    near(db(&guarded, &both), -2.3);
    near(db(&LevelSettings { volume_db: -9.0, ..guarded }, &both), -9.0);
    let quiet = TrackLevel { track: known(-30.0, -5.0), album: None };
    near(db(&LevelSettings { adaptive: Adaptive::Track, ..guarded }, &quiet), 4.7);
    let tagged = TrackLevel::from_tags([("REPLAYGAIN_TRACK_GAIN", "+3.00 dB"), ("REPLAYGAIN_TRACK_PEAK", "1.000000")]);
    near(db(&LevelSettings { adaptive: Adaptive::Track, ..guarded }, &tagged), -3.0);
}

#[test]
fn advice_on_levels() {
    let plain = Chain { phase: Phase::Linear, boost_db: 0.0 };
    near(highest_volume_db(None, &plain), -3.0);
    near(highest_volume_db(Some(Peak::True(-4.0)), &plain), 0.0);
    near(highest_volume_db(Some(Peak::True(1.4)), &Chain { phase: Phase::Minimum, boost_db: 6.0 }), -10.1);
    let next = volume_after_limiting_db(-3.0, 0.75);
    assert!((-3.81..=-3.75).contains(&next));
    assert!((0..60).map(|i| share_over(i as f64 / 10.0)).collect::<Vec<_>>().windows(2).all(|w| w[0] >= w[1]));
    near(share_over(3.0), 0.01);
}
