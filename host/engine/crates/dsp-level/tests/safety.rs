// SPDX-License-Identifier: MIT
//! What must hold whatever happens: at the start, at a rate change, with broken samples and with senseless settings.
mod common;
use common::*;
use dsp_api::Process;
use dsp_level::fader::Fader;
use dsp_level::knee::{Hold, KneeLimiter};
use dsp_level::limiter::*;
use dsp_level::loudness::TrackLevel;
use dsp_level::settings::*;
use dsp_level::volume::Volume;

const PCM: LimiterSettings = LimiterSettings::PCM;
const BROKEN: [f64; 7] = [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, f64::MAX, -f64::MAX, 1e300, 5e-324];

fn limiters(rate: u32) -> [Box<dyn Process>; 4] {
    [Box::new(Limiter::new(rate, PCM)), Box::new(KneeLimiter::new(rate, Hold::Short)), Box::new(KneeLimiter::new(rate, Hold::Long)), Box::new(KneeLimiter::new(rate, Hold::Always))]
}

/// Loud noise with a broken number in every few hundred.
fn rough(seed: u64, len: usize) -> Vec<f64> {
    let mut random = Random(seed);
    (0..len).map(|_| if random.below(300) == 0 { BROKEN[random.below(7)] } else { 8.0 * random.next() - 4.0 }).collect()
}

#[test]
fn the_first_thing_out_is_silence_and_the_first_sample_is_already_limited() {
    for rate in [0, 1, 999, 8000, 44_100, 705_600, 24_576_000] {
        for (i, mut l) in limiters(rate).into_iter().enumerate() {
            let mut x = vec![50.0; l.delay() + 5000];
            l.process(&mut x);
            assert!(x[..l.delay()].iter().all(|x| *x == 0.0), "limiter {i} at {rate}");
            assert!(x[l.delay()..].iter().all(|x| (0.99..=1.0).contains(x)), "limiter {i} at {rate}");
        }
    }
}

#[test]
fn after_a_reset_nothing_of_the_old_music_is_left() {
    for (mut l, mut fresh) in limiters(48_000).into_iter().zip(limiters(48_000)) {
        l.process(&mut rough(3, 30_011));
        l.reset();
        let (mut a, mut b) = (rough(4, 30_000), rough(4, 30_000));
        l.process(&mut a);
        fresh.process(&mut b);
        assert_eq!(bits(&a), bits(&b));
    }
}

#[test]
fn broken_samples_never_come_out() {
    for mut l in limiters(44_100) {
        let mut x = rough(5, 200_000);
        in_random_blocks(&mut x, 6, |b| l.process(b));
        assert!(x.iter().all(|x| x.abs() <= 1.0));
    }
    // A volume may go over full scale, but what leaves it is a number, also from the largest input, gains and jumps.
    let (mut volume, mut fader) = (Volume::new(8000, 1.0), Fader::new(8000, 1.0));
    let mut random = Random(7);
    for i in 0..300 {
        let gain = [f64::MAX, f64::NAN, -f64::MAX, 0.0, 3.0, f64::INFINITY][random.below(6)];
        volume.set_gain(gain);
        fader.set(gain);
        for p in [&mut volume as &mut dyn Process, &mut fader] {
            let mut x = rough(100 + i, 77);
            p.process(&mut x);
            assert!(x.iter().all(|x| x.is_finite()));
        }
    }
}

#[test]
fn senseless_settings_never_make_the_limiter_louder() {
    let odd = [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -1.0, 0.0, 1e-310, 1e-3, 0.5, 2.0];
    let x = rough(8, 6000);
    let check = |s: LimiterSettings| {
        // A ceiling that is none lets nothing through.
        let allowed = if s.ceiling.is_finite() && s.ceiling > 0.0 { s.ceiling } else { 0.0 };
        let mut l = Limiter::new(8000, s);
        let mut y = x.clone();
        l.process(&mut y);
        assert!(y.iter().all(|y| y.abs() <= allowed), "{s:?}");
    };
    for a in odd {
        for b in odd {
            check(LimiterSettings { ceiling: a, threshold: b, ..PCM });
            check(LimiterSettings { ceiling: a, threshold: b, ..LimiterSettings::MODULATOR_WITH_PEAKS });
            check(LimiterSettings { hold_ms: (a, b), ..PCM });
            check(LimiterSettings { lookahead_ms: a, grace_ms: b, ..PCM });
        }
    }
}

#[test]
fn linked_channels_that_do_not_fit_are_silent_not_loud() {
    let mut l = LinkedLimiter::new(48_000, 2, PCM);
    let (mut a, mut b, mut c) = ([9.0; 700], [9.0; 500], [9.0; 700]);
    l.process(&mut [&mut a, &mut b, &mut c]);
    assert!(a.iter().chain(&b).chain(&c).all(|x| x.abs() <= 1.0));
}

#[test]
fn a_damaged_tag_cannot_make_a_track_loud() {
    let s = LevelSettings { volume_db: 0.0, adaptive: Adaptive::Track, ..Default::default() };
    let gain = |s: &LevelSettings, tags: &[(&str, &str)]| s.gain(Output::Dsd, &TrackLevel::from_tags(tags.iter().copied()));
    let most = 10f64.powf(MOST_RAISE_DB / 20.0) * (1.0 + 1e-12);
    for value in ["+99 dB", "64 dB", "NaN", "inf", "-inf dB", "1e300", "", "loud"] {
        for tags in [&[("REPLAYGAIN_TRACK_GAIN", value)][..], &[("REPLAYGAIN_TRACK_GAIN", value), ("REPLAYGAIN_TRACK_PEAK", "0.0001")]] {
            assert!((0.0..=most).contains(&gain(&s, tags)), "{value}");
        }
    }
    // A figure that is no number mutes; the known peak of the track must not turn it back up.
    let tags = [("REPLAYGAIN_TRACK_GAIN", "-6 dB"), ("REPLAYGAIN_TRACK_PEAK", "0.5")];
    for s in [LevelSettings { target_lufs: f64::NAN, ..s }, LevelSettings { pcm_compensation_db: f64::NAN, target_lufs: f64::INFINITY, ..s }] {
        assert_eq!(s.gain(Output::Pcm, &TrackLevel::from_tags(tags)), 0.0);
    }
}
