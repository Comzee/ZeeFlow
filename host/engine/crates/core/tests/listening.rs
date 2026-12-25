// SPDX-License-Identifier: MIT
//! The blind listening test, down to the words that go out: first that it is never loud, then that it is fair, then that it tells nothing.

mod support;

use engine_control::engine::*;
use engine_blind::Button;
use engine_control::request::Act;
use engine_control::trial::Trial;
use engine_core::{Changes, OutputConfig};
use std::time::{Duration, Instant};
use support::flac::{Lies, Spec, encode_samples};
use support::*;

const RATE: u32 = 48_000;
/// A loop's silence, and a switch.
const GAP: usize = RATE as usize / 4;
const SWITCH: usize = RATE as usize / 50;

/// One output of 48 kHz without anything in it, at -6 dB. The volume can take bass and treble with it.
fn bench(change: impl FnOnce(&mut OutputConfig)) -> Bench {
    let mut list = outputs();
    list[0].max_rate_hz = RATE;
    list[0].limits = OutputLimits::new(-60.0, 0.0, -6.0).unwrap();
    change(&mut list[0]);
    let level = list[0].limits.start();
    let mut b = Bench::with_parts(list, 200, dsp_loudness::register);
    activate(&mut b.engine, PLAIN, level).unwrap();
    b
}

/// The size of `hz` in the left channel.
fn tone(x: &[i32], hz: f64) -> f64 {
    let (mut re, mut im) = (0.0, 0.0);
    for (i, f) in x.chunks_exact(2).enumerate() {
        let (s, c) = (std::f64::consts::TAU * hz * i as f64 / RATE as f64).sin_cos();
        (re, im) = (re + f[0] as f64 / 2f64.powi(31) * c, im + f[0] as f64 / 2f64.powi(31) * s);
    }
    re.hypot(im) * 4.0 / x.len() as f64
}

fn ask() -> Compare {
    Compare { choose: vec![], leave_out: vec![], limiter: None, volume_db: 0.0, passage: Some((1.0, 3.0)), length_s: 2.0, check: Some("level".into()), loud_spl: 95.0 }
}

fn out(name: &str) -> Compare {
    Compare { leave_out: vec![name.into()], ..ask() }
}

fn prepared(b: &mut Bench, ask: Compare) -> Result<std::sync::Arc<ListeningReport>, String> {
    b.engine.listening_prepare(ask).map_err(|e| format!("{e:?}"))?;
    ready(b)
}

fn ready(b: &mut Bench) -> Result<std::sync::Arc<ListeningReport>, String> {
    let began = Instant::now();
    loop {
        let l = b.engine.listening();
        match l.stage {
            ListeningStage::Ready => return Ok(l.report.unwrap()),
            ListeningStage::Failed(why) => return Err(why),
            _ if began.elapsed() > PATIENCE => panic!("it does not get ready: {l:?}"),
            _ => std::thread::sleep(Duration::from_millis(2)),
        }
    }
}

/// Music with quiet and loud in it: `loud(t)` is the size of the noise and tones at that time.
fn music(b: &Bench, name: &str, seconds: f64, loud: impl Fn(f64) -> f64) -> Vec<i32> {
    let spec = Spec::new(RATE, 24, 2, (seconds * RATE as f64) as usize);
    let samples: Vec<i32> = flac::signal(&spec).chunks_exact(2).enumerate().flat_map(|(n, f)| [f[0], f[1]].map(|x| (x as f64 * loud(n as f64 / RATE as f64)) as i32)).collect();
    b.server.ok(&path(name), &encode_samples(&spec, samples.clone(), Lies::default()).bytes);
    samples
}

/// What went out since the test began: the words behind the `before` that had gone out already.
fn shown(b: &Bench, before: usize) -> Vec<i32> {
    b.sent(1)[before..].to_vec()
}

fn begin(b: &mut Bench) -> usize {
    begin_with(b, 0)
}

fn begin_with(b: &mut Bench, version: usize) -> usize {
    let sent = b.sent(1).len();
    b.engine.listening_play(version).unwrap();
    b.settle();
    sent
}

// ---- never loud ----

#[test]
fn a_test_is_never_louder_than_the_music_was() {
    let peak = |w: &[i32]| w.iter().map(|x| (*x as i64).abs()).max().unwrap();
    for (own, change) in [("half", out("half")), ("half", ask()), ("limiter", Compare { limiter: Some("limiter-patient".into()), ..ask() })] {
        let mut b = bench(|o| o.processes = vec![own.into()]);
        // Tones that stand at full scale.
        music(&b, "a", 5.0, |_| 1.38);
        b.play(&["a"]);
        b.advance(2.0);
        let normal = peak(&b.sent(1));
        prepared(&mut b, change).unwrap();
        let before = begin(&mut b);
        for version in [1, 2, 1, 3, 0, 4, 1] {
            b.engine.listening_sound(version).unwrap();
            b.advance(0.4);
        }
        let loudest = peak(&shown(&b, before));
        assert!(loudest <= normal + normal / 200, "{own}: {loudest} where the music had {normal}");
        assert!(loudest * 2 > normal / 2, "{own}: nothing was heard");
        b.assert_no_underrun();
    }
}

#[test]
fn the_volume_goes_down_at_once_and_never_above_the_level_of_the_test() {
    let mut b = bench(|_| {});
    music(&b, "a", 5.0, |_| 1.0);
    b.play(&["a"]);
    prepared(&mut b, ask()).unwrap();
    let level = |db: f64| OutputLimits::new(-60.0, 0.0, -6.0).unwrap().level(db).unwrap();
    let before = begin(&mut b);
    b.advance(1.0);
    b.engine.set_volume(level(-26.0)).unwrap();
    b.advance(1.0);
    assert!(matches!(b.engine.set_volume(level(-5.0)), Err(EngineError::OutOfReach(_))));
    assert_eq!(b.engine.gain().target_db, -26.0, "a refusal changes nothing");
    b.engine.set_volume(level(-6.0)).unwrap();
    b.advance(1.0);
    let words = shown(&b, before);
    let size = |from: f64| {
        let i = (from * RATE as f64) as usize * 2;
        (words[i..i + 9600].iter().map(|x| (*x as f64 / 2f64.powi(31)).powi(2)).sum::<f64>() / 9600.0).sqrt()
    };
    assert!((size(0.4) / size(1.7) - 10.0).abs() < 0.3, "20 dB: {}", size(0.4) / size(1.7));
    // Raised while a prepared test waits: it must not start above what was measured, nor below what the volume says.
    b.engine.listening_end();
    b.settle();
    prepared(&mut b, ask()).unwrap();
    b.engine.set_volume(level(-3.0)).unwrap();
    assert!(b.engine.listening_play(0).is_err());
}

/// Changes in the buffer are off while a test plays: every word of it is the same with them and without. The music behind it has them again.
#[test]
fn a_test_is_the_same_with_changes_in_the_buffer() {
    let level = |db: f64| OutputLimits::new(-60.0, 0.0, -6.0).unwrap().level(db).unwrap();
    let run = |changes: Changes| {
        let mut b = bench(|_| {});
        (b.engine.set_changes(PLAIN, changes), b.engine.set_soft_edges(PLAIN, changes == Changes::InBuffer));
        music(&b, "a", 5.0, |_| 1.0);
        b.play(&["a"]);
        b.advance(1.0);
        prepared(&mut b, ask()).unwrap();
        let before = begin(&mut b);
        for (version, db) in [(1, -6.0), (2, -16.0), (0, -9.0)] {
            b.engine.listening_sound(version).unwrap();
            b.engine.set_volume(level(db)).unwrap();
            b.settle();
            b.advance(0.6);
        }
        b.engine.pause().unwrap();
        b.settle();
        b.advance(0.6);
        b.engine.resume().unwrap();
        b.settle();
        b.advance(0.6);
        let test = shown(&b, before);
        b.engine.listening_end();
        b.settle();
        b.advance(0.5);
        let from = b.sent(1).len();
        b.engine.set_volume(level(-46.0)).unwrap();
        b.settle();
        b.advance(0.25);
        let last = &b.sent(1)[from..];
        (test, last[last.len() - 4800..].iter().map(|w| (*w as f64 / 2f64.powi(31)).abs()).fold(0.0, f64::max))
    };
    let (new, old) = (run(Changes::InBuffer), run(Changes::BehindBuffer));
    assert_same(&new.0, &old.0);
    assert!(new.1 < 0.0051, "the music is down after 0.25 s: {}", new.1);
}

/// With bass and treble that follow the volume both versions are made at the level of the test. What one is turned down by to be as loud as the other is
/// no turn of the volume, and one that comes later takes both down as they are. A guard counts what the bass was given, and brings the test under itself.
#[test]
fn bass_and_treble_stay_those_of_the_level_of_the_test() {
    let limits = OutputLimits::new(-60.0, 0.0, -30.0).unwrap();
    let mut b = bench(|o| (o.limits, o.processes) = (limits, vec!["half".into()]));
    let n = 5 * RATE as usize;
    let wave = |i: usize, hz: f64| (std::f64::consts::TAU * hz * i as f64 / RATE as f64).sin();
    let samples: Vec<i32> = (0..n).flat_map(|i| [((wave(i, 50.0) * 0.8 + wave(i, 1000.0) * 0.1) * 8_388_607.0) as i32; 2]).collect();
    b.server.ok(&path("a"), &encode_samples(&Spec::new(RATE, 24, 2, n), samples, Lies::default()).bytes);
    b.engine.set_dsp(PLAIN, &[(DspKind::Loudness, id("from-0"))], Apply::Now).unwrap();
    b.play(&["a"]);
    b.advance(2.0);
    let sizes = |x: &[i32]| [50.0, 1000.0].map(|hz| tone(x, hz));
    let second = 2 * RATE as usize;
    let normal = sizes(&b.sent(1)[second / 2..second * 3 / 2]);
    assert!(normal[0] / normal[1] > 8.0 * 2.0, "the bass is lifted: {normal:?}");

    let near = |a: [f64; 2], b: [f64; 2], by_db: f64| a.iter().zip(b).all(|(a, b)| (20.0 * (a / b).log10() - by_db).abs() < 0.03);
    // B lacks what halves it, and comes down by that much: with the bass of -30 dB still, not that of -36.
    let r = prepared(&mut b, out("half")).unwrap();
    assert!((r.down_db[1] + 6.02).abs() < 0.03, "{r:?}");
    for version in [0, 1] {
        let before = begin_with(&mut b, version);
        b.advance(1.5);
        let x = sizes(&shown(&b, before)[second / 2..second * 3 / 2]);
        assert!(near(x, normal, 0.0), "version {version}: {x:?}, the music {normal:?}");
    }
    // Turned down: all of it by 10 dB, although -40 dB by itself has more bass.
    b.engine.set_volume(limits.level(-40.0).unwrap()).unwrap();
    b.settle();
    b.advance(0.5);
    let before = begin_with(&mut b, 1);
    b.advance(1.5);
    let x = sizes(&shown(&b, before)[second / 2..second * 3 / 2]);
    assert!(near(x, normal, -10.0), "{x:?}");
    b.engine.set_volume(limits.level(-30.0).unwrap()).unwrap();
    b.advance(0.5);
    // A ceiling the volume is under and the bass is not.
    assert!(!b.engine.set_ceiling(PLAIN, -28.0));
    b.settle();
    b.advance(1.0);
    assert!(b.engine.set_ceiling(PLAIN, -28.0));
    let place = b.sent(1).len();
    b.advance(1.5);
    let loudest = b.sent(1)[place..].iter().map(|x| (*x as f64 / 2f64.powi(31)).abs()).fold(0.0, f64::max);
    assert!(loudest <= 10f64.powf(-28.0 / 20.0) && loudest > 0.003, "{loudest}");
    // Bass and treble in B alone are a difference like any other.
    b.engine.listening_end();
    b.settle();
    b.engine.set_ceiling(PLAIN, 0.0);
    b.engine.set_dsp(PLAIN, &[(DspKind::Loudness, id("none"))], Apply::Now).unwrap();
    b.settle();
    let r = prepared(&mut b, Compare { choose: vec![(DspKind::Loudness, id("from-0"))], ..ask() }).unwrap();
    assert!(!r.same && r.level.unwrap().0 > 0.0, "{r:?}");
}

/// The volume guard asks for the loudest that can still come. While a test plays that is what the test plays, and not what the chain would.
#[test]
fn a_guard_sees_the_level_the_test_has_come_down_to() {
    let mut b = bench(|_| {});
    music(&b, "a", 5.0, |_| 1.0);
    b.play(&["a"]);
    prepared(&mut b, ask()).unwrap();
    begin(&mut b);
    b.advance(1.0);
    assert_eq!((b.engine.loudest_db(), b.engine.set_ceiling(PLAIN, -20.0)), (-6.0, false));
    b.engine.set_volume(OutputLimits::new(-60.0, 0.0, -6.0).unwrap().level(-26.0).unwrap()).unwrap();
    assert_eq!(b.engine.loudest_db(), -6.0);
    b.settle();
    b.advance(1.0);
    assert_eq!((b.engine.loudest_db(), b.engine.gain().applied_db, b.engine.set_ceiling(PLAIN, -20.0)), (-26.0, -26.0, true));
}

#[test]
fn a_broken_part_ends_the_preparation_and_nothing_else() {
    for (bad, whole) in [("spoils-nan", false), ("spoils-infinite", false), ("spoils-huge", false), ("bad-left", true)] {
        let mut b = bench(|_| {});
        music(&b, "a", 5.0, |_| 1.0);
        b.play(&["a"]);
        // The part is in B only: A plays on.
        let (mut list, level) = (outputs(), OutputLimits::new(-60.0, 0.0, -6.0).unwrap());
        list[0].max_rate_hz = RATE;
        list[0].limits = level;
        list[0].processes = vec![bad.into()];
        let mut other = Bench::new(list);
        activate(&mut other.engine, PLAIN, level.start()).unwrap();
        music(&other, "a", 5.0, |_| 1.0);
        let items = other.items(&["a"]);
        other.engine.set_queue(&items, Some(Start { play: false, ..start("a") })).unwrap();
        std::thread::sleep(Duration::from_millis(200));
        // Paused at the start it may have failed already: then there is nothing to test either.
        let why = prepared(&mut other, out(bad)).unwrap_err();
        assert!(!why.is_empty() && (whole || why.contains("no number") || why.contains("play the track")), "{bad}: {why}");
        assert!(other.engine.listening_play(0).is_err());
        assert_eq!(prepared(&mut b, ask()).map(|r| r.same), Ok(true));
    }
}

#[test]
fn the_limiter_cannot_be_left_out() {
    let mut b = bench(|o| o.processes = vec!["half".into(), "limiter".into()]);
    music(&b, "a", 5.0, |_| 0.5);
    b.play(&["a"]);
    let parts = b.engine.listening_parts();
    assert_eq!(parts.leave_out, [("half".to_string(), "half".to_string())]);
    assert!(parts.limiters.iter().any(|l| l.0 == "limiter-patient") && parts.limiters.iter().all(|l| l.0 != "limiter"));
    assert!(prepared(&mut b, out("limiter")).unwrap_err().contains("cannot be left out"));
    assert!(prepared(&mut b, Compare { limiter: Some("half".into()), ..ask() }).is_err());
    assert!(prepared(&mut b, out("nothing-such")).is_err());
}

// ---- fair ----

/// The passage is the music itself, in step with the track, over and over with silence between; and the same twice is the same to the bit, so
/// that no switch leaves a trace.
#[test]
fn the_same_twice_cannot_be_told_apart_by_anything() {
    let mut b = bench(|o| o.limits = OutputLimits::new(-60.0, 0.0, 0.0).unwrap());
    let samples = music(&b, "a", 5.0, |_| 1.0);
    b.play(&["a"]);
    b.advance(1.0);
    let report = prepared(&mut b, ask()).unwrap();
    assert!(report.same && report.noise.is_none() && report.level.is_none() && !report.dips, "{report:?}");
    assert_eq!((report.down_db, report.left_db, report.late_us), ([0.0, 0.0], 0.0, 0.0));
    let mut play = |switching: bool| {
        let before = begin(&mut b);
        for i in 0..100 {
            if switching {
                b.engine.listening_sound([1, 0, 0, 1, 1][i % 5]).unwrap();
            }
            b.tick();
        }
        shown(&b, before)
    };
    let (still, moved) = (play(false), play(true));
    let n = still.len().min(moved.len());
    assert!(n > 2 * 4 * RATE as usize);
    assert_same(&moved[..n], &still[..n]);
    // In the middle of the passage: the file's own samples.
    let (fade, frames) = (RATE as usize / 100, 2 * RATE as usize);
    let wire = on_the_wire(&samples, 24, 2);
    assert_same(&still[2 * SWITCH..2 * (frames - fade)], &wire[2 * (RATE as usize + SWITCH)..2 * (RATE as usize + frames - fade)]);
    assert!(still[2 * frames..2 * (frames + GAP)].iter().all(|x| *x == 0));
    // The second round is the first, but for the first one's rise out of silence.
    let round = 2 * (frames + GAP);
    assert_same(&still[round + 2 * SWITCH..2 * round], &still[2 * SWITCH..round]);
}

/// A shaper that adds a constant lets go of it in the silence behind the passage. It comes back as gently: a repeat does not begin with a click that the
/// music would not have, and that only one of the two versions has.
#[test]
fn a_constant_under_the_music_makes_no_click_at_each_repeat() {
    let mut b = bench(|o| o.bits = 16);
    music(&b, "a", 5.0, |_| 0.01);
    b.play(&["a"]);
    prepared(&mut b, Compare { choose: vec![(DspKind::Shaper, id("ladder-lifted"))], ..ask() }).unwrap();
    let before = begin_with(&mut b, 1);
    b.advance(5.0);
    let words = shown(&b, before);
    let round = 2 * RATE as usize + GAP;
    let mean = |from: usize, n: usize| words[2 * from..2 * (from + n)].iter().map(|x| *x as f64 / 2f64.powi(31)).sum::<f64>() / (2 * n) as f64;
    assert!((mean(round + RATE as usize, RATE as usize / 2) - 0.0013).abs() < 0.0002, "it is there in the music: {}", mean(round + RATE as usize, RATE as usize / 2));
    let (end, start) = (mean(round - 480, 480), mean(round, 96));
    assert!(end.abs() < 1e-5 && start.abs() < 0.0002, "from {end} to {start}");
}

#[test]
fn a_level_is_matched_and_the_louder_one_comes_down() {
    let mut b = bench(|o| o.processes = vec!["half".into()]);
    music(&b, "a", 5.0, |_| 0.5);
    b.play(&["a"]);
    let r = prepared(&mut b, out("half")).unwrap();
    assert!((r.down_db[1] + 6.0206).abs() < 0.021 && r.down_db[0] == 0.0, "{r:?}");
    assert!(r.left_db.abs() <= 0.02 && r.left_lu.unwrap().abs() < 0.03, "{r:?}");
    assert!(r.level.unwrap().0 < -15.0 && r.noise.unwrap().0 < -15.0, "a level that was matched is no difference: {r:?}");
    // And one that is asked for on top is there: 0.5 dB, 8 dB over the threshold by the model.
    let r = prepared(&mut b, Compare { volume_db: -0.5, ..out("half") }).unwrap();
    assert!((r.down_db[1] + 6.52).abs() < 0.03 && r.level.unwrap().0 > 0.0, "{r:?}");
}

/// A process that comes late says so and is brought forward by the chain; what is left is found and taken off here.
#[test]
fn a_delay_is_taken_off_and_a_late_part_with_it() {
    let mut b = bench(|o| o.processes = vec!["swap".into()]);
    music(&b, "a", 5.0, |_| 0.5);
    b.play(&["a"]);
    let r = prepared(&mut b, out("swap")).unwrap();
    assert!(r.late_us.abs() < 1e-9 || r.late_us.abs() > 100.0, "left and right are different music here: {r:?}");
}

/// A repair ahead of the filter that listens 1.7 s ahead and takes its work in small pieces, in a passage up to the last sample of the track: what it holds
/// back comes out whole.
#[test]
fn the_end_of_a_track_comes_out_of_a_part_that_listens_far_ahead() {
    let mut b = bench(|o| o.source_processes = vec!["patient".into()]);
    music(&b, "a", 5.0, |_| 0.5);
    b.play(&["a"]);
    let r = prepared(&mut b, Compare { passage: Some((3.0, 5.0)), ..out("patient") }).unwrap();
    assert!(r.same && r.late_us == 0.0, "{r:?}");
}

/// What is only softer on purpose is not told to be the same.
#[test]
fn softer_on_purpose_is_a_difference() {
    let mut b = bench(|_| {});
    music(&b, "a", 5.0, |_| 1.0);
    b.play(&["a"]);
    let r = prepared(&mut b, Compare { volume_db: -0.5, ..ask() }).unwrap();
    assert!(!r.same && r.level.is_some() && r.music_db.is_some(), "{r:?}");
}

/// Dither of 16 bits against none: loud music hides it, the silence before the passage begins again does not. The report tells one from the other.
#[test]
fn a_noise_floor_is_found_in_the_silence_and_told_apart_from_the_music() {
    let mut b = bench(|o| (o.bits, o.dither) = (16, "tpdf".into()));
    music(&b, "a", 5.0, |_| 1.0);
    b.play(&["a"]);
    let r = prepared(&mut b, Compare { choose: vec![(DspKind::Shaper, id("none"))], loud_spl: 110.0, ..ask() }).unwrap();
    println!("{r:?}");
    let spots = [r.level, r.noise, r.burst].map(Option::unwrap);
    let worst = spots.iter().max_by(|a, b| a.0.total_cmp(&b.0)).unwrap();
    assert!(worst.0 > 5.0 && (r.to_s..r.to_s + 0.25).contains(&worst.2), "{r:?}");
    assert!(r.music_db.unwrap() < worst.0 - 10.0, "{r:?}");
}

#[test]
fn the_place_with_the_difference_is_found() {
    // Cuts off what is louder than 0.3, and only from 12 to 14 s is there such a thing.
    let mut b = bench(|o| o.processes = vec!["rough".into()]);
    music(&b, "a", 20.0, |t| if (12.0..14.0).contains(&t) && t % 0.2 < 0.05 { 1.4 } else { 0.4 + 0.1 * (t < 5.0) as u8 as f64 });
    b.play(&["a"]);
    let r = prepared(&mut b, Compare { passage: None, ..out("rough") }).unwrap();
    println!("{r:?}");
    assert_eq!((r.from_s, r.to_s, r.looked_at), (12.0, 14.0, Some(1.0)));
    assert!(!r.same && r.level.unwrap().0 > 0.0 && (12.0..14.0).contains(&r.level.unwrap().2), "{r:?}");
    assert!(r.others.is_empty(), "nothing differs elsewhere: {r:?}");
    // Nothing differs anywhere: then where the music is loudest.
    let r = prepared(&mut b, Compare { passage: None, ..ask() }).unwrap();
    assert!(r.same && r.from_s == 12.0, "{r:?}");
}

#[test]
fn what_cannot_be_compared_is_refused_with_the_reason() {
    let mut b = bench(|o| o.max_rate_hz = 192_000);
    music(&b, "a", 5.0, |t| if t > 2.9 { 0.5 } else { 0.0 });
    assert!(prepared(&mut b, ask()).unwrap_err().contains("play the track"));
    b.play(&["a"]);
    let why = |b: &mut Bench, a: Compare| prepared(b, a).unwrap_err();
    let kaiser = Compare { choose: vec![(DspKind::Filter1x, id("kaiser"))], ..ask() };
    assert!(why(&mut b, kaiser).contains("48000 Hz and the other one at 192000 Hz"));
    assert!(why(&mut b, Compare { choose: vec![(DspKind::Filter1x, id("no-such"))], ..ask() }).contains("NoSuchOption"));
    assert!(why(&mut b, Compare { passage: Some((0.0, 2.5)), ..ask() }).contains("silence"));
    for bad in [Compare { passage: Some((3.0, 1.0)), ..ask() }, Compare { passage: Some((0.0, 1.0)), ..ask() }, Compare { passage: Some((f64::NAN, 1.0)), ..ask() }, Compare { volume_db: 3.0, ..ask() },
        Compare { volume_db: f32::NAN, ..ask() }, Compare { loud_spl: 1e9, ..ask() }, Compare { length_s: f64::INFINITY, ..ask() }, Compare { check: Some("x".into()), ..ask() }] {
        why(&mut b, bad);
    }
    // Nothing of all this has stopped the music.
    assert_eq!(b.status().state, State::Playing);
}

/// Something else was played in the middle of a test, or it was paused, and then a button is pressed. The host's calls follow each other at once, while the
/// track still loads or the versions are made again: what is heard is the version that was asked for last, without another press, and not a sample of another.
#[test]
fn a_press_after_an_interruption_plays_what_was_pressed() {
    let mut b = bench(|_| {});
    music(&b, "a", 5.0, |_| 0.5);
    music(&b, "b", 5.0, |_| 0.5);
    b.play(&["a", "b"]);
    let ask = Compare { volume_db: -3.0, ..ask() };
    prepared(&mut b, ask.clone()).unwrap();
    // Each version by itself, from its first sample.
    let alone = [0, 1].map(|version| {
        let before = begin_with(&mut b, version);
        b.advance(4.5);
        shown(&b, before)
    });
    let n = 2 * RATE as usize;
    assert_ne!(alone[0][..n], alone[1][..n]);

    let refusal = |e: EngineError| engine_control::request::Refusal::invalid(format!("{e:?}"));
    let mut coins = engine_blind::SystemCoins::open().unwrap();
    let trial = std::cell::RefCell::new(Trial::new(ask, Instant::now()));
    let mut act = |b: &mut Bench, act: Act| trial.borrow_mut().act(&mut b.engine, act, &mut coins, Instant::now(), refusal).unwrap();
    act(&mut b, Act::Begin(engine_blind::Task::Abx, 16));
    act(&mut b, Act::SkipCheck);
    for (first, button, version) in [(None, Button::B, 1), (None, Button::A, 0), (Some(Button::A), Button::B, 1), (Some(Button::B), Button::A, 0)] {
        b.engine.start(start("b")).unwrap();
        b.settle();
        b.advance(0.5);
        // The versions were let go of: the first press makes them again.
        assert_eq!(b.engine.listening().stage, ListeningStage::LetGo);
        // No waiting between the calls.
        first.into_iter().chain([button]).for_each(|x| act(&mut b, Act::Listen(x)));
        assert!(matches!(b.engine.listening().stage, ListeningStage::Preparing(..)));
        ready(&mut b).unwrap();
        b.settle();
        let before = b.sent(1).len();
        trial.borrow_mut().look(&mut b.engine, true, Instant::now());
        b.settle();
        b.advance(1.5);
        assert_same(&shown(&b, before)[..n], &alone[version][..n]);
    }
    // A pause in A, and B pressed: out of silence comes B.
    b.engine.pause().unwrap();
    b.settle();
    b.advance(1.0);
    let before = b.sent(1).len();
    act(&mut b, Act::Listen(Button::B));
    b.settle();
    b.advance(1.5);
    let words = shown(&b, before);
    let from = words.iter().position(|x| *x != 0).unwrap() / 2 * 2;
    let place = |x: &[i32]| (0..alone[1].len() - 4000).step_by(2).find(|i| alone[1][*i..*i + 400] == x[..400]);
    let rise = 2 * SWITCH;
    assert!(place(&words[from + rise..]).is_some(), "behind the rise it is B to the bit");
}

/// Another track is started while the versions are being made: the work ends, and nothing comes of it later.
#[test]
fn another_track_ends_the_preparation() {
    let mut b = bench(|_| {});
    let a = music(&b, "a", 20.0, |_| 0.5);
    music(&b, "b", 5.0, |_| 0.5);
    let bytes = encode_samples(&Spec::new(RATE, 24, 2, a.len() / 2), a, Lies::default()).bytes;
    // The work waits for the last bytes of the track.
    let gate = Gate::new();
    b.server.route(&path("a"), Reply::Stall { body: arc(&bytes), send: bytes.len() / 2, gate: gate.clone() });
    let items = b.items(&["a", "b"]);
    b.engine.set_queue(&items, Some(start("a"))).unwrap();
    let began = Instant::now();
    while b.status().state != State::Playing {
        assert!(began.elapsed() < PATIENCE);
        b.engine.sender().fake().advance(5_000_000).unwrap();
        std::thread::sleep(Duration::from_millis(2));
    }
    b.engine.listening_prepare(ask()).unwrap();
    assert!(matches!(b.engine.listening().stage, ListeningStage::Preparing(..)));
    b.engine.start(start("b")).unwrap();
    let ended = |b: &Bench| {
        let l = b.engine.listening();
        assert!(matches!(&l.stage, ListeningStage::Failed(why) if why.contains("something else was started")) && l.report.is_none(), "{l:?}");
    };
    ended(&b);
    gate.open();
    std::thread::sleep(Duration::from_millis(1500));
    ended(&b);
    // The track of the test once more, and it can be prepared.
    b.engine.start(start("a")).unwrap();
    b.settle();
    prepared(&mut b, ask()).unwrap();
}

/// A stop while the track of the test still loads for the versions to be made again: nobody loads it any more, so nobody waits for it. The next press
/// begins once more, and ten minutes without one end the test.
#[test]
fn a_stop_while_the_track_loads_again_leaves_nothing_waiting() {
    let mut b = bench(|_| {});
    let (a, other) = (music(&b, "a", 5.0, |_| 0.5), "b");
    music(&b, other, 5.0, |_| 0.5);
    b.play(&["a", "b"]);
    prepared(&mut b, ask()).unwrap();
    let bytes = encode_samples(&Spec::new(RATE, 24, 2, a.len() / 2), a, Lies::default()).bytes;
    b.server.route(&path("a"), Reply::Stall { body: arc(&bytes), send: 0, gate: Gate::new() });
    let all = b.items(&[other]);
    b.engine.set_queue(&all, Some(start(other))).unwrap();
    b.settle();
    let all = b.items(&[other, "a"]);
    b.engine.set_queue(&all, None).unwrap();
    assert!(b.engine.listening_play(1).is_err());
    std::thread::sleep(Duration::from_millis(200));
    assert!(matches!(b.engine.listening().stage, ListeningStage::Preparing(..)));
    let began = Instant::now();
    let mut trial = Trial::new(ask(), began);
    b.engine.stop();
    let since = Instant::now();
    while b.engine.listening().stage != ListeningStage::LetGo {
        assert!(since.elapsed() < Duration::from_secs(5), "{:?}", b.engine.listening().stage);
        std::thread::sleep(Duration::from_millis(5));
    }
    trial.look(&mut b.engine, true, began + engine_control::trial::LEFT_ALONE);
    assert_eq!(b.engine.listening().stage, ListeningStage::None);
}

/// The versions that were found by a search are the same words again after they were let go of, and nothing is searched twice.
#[test]
fn what_was_let_go_of_comes_back_to_the_bit() {
    let mut b = bench(|o| o.processes = vec!["half".into()]);
    music(&b, "a", 9.0, |t| if t > 6.0 { 0.7 } else { 0.1 });
    music(&b, "b", 5.0, |_| 0.5);
    b.play(&["a", "b"]);
    let first = prepared(&mut b, Compare { passage: None, check: None, volume_db: -0.5, ..out("half") }).unwrap();
    let played = |b: &mut Bench| [0, 1, 2, first.steps.len() + 1].map(|version| {
        let before = begin_with(b, version);
        b.advance(2.6);
        shown(b, before)[..5 * RATE as usize].to_vec()
    });
    let was = played(&mut b);
    b.engine.start(start("b")).unwrap();
    b.settle();
    assert!(b.engine.listening_play(1).is_err());
    let again = ready(&mut b).unwrap();
    assert!(std::sync::Arc::ptr_eq(&first, &again), "the report of the test stays");
    for (is, was) in played(&mut b).iter().zip(&was) {
        assert_same(is, was);
    }
}

/// Only what was played counts. A press that is refused, or has not got to the ear yet, is nothing that was heard, whichever version it is for.
#[test]
fn a_press_counts_once_it_is_heard() {
    let mut b = bench(|_| {});
    music(&b, "a", 5.0, |_| 0.5);
    music(&b, "b", 5.0, |_| 0.5);
    b.play(&["a", "b"]);
    let ask = Compare { volume_db: -3.0, ..ask() };
    prepared(&mut b, ask.clone()).unwrap();
    let refusal = |e: EngineError| engine_control::request::Refusal::invalid(format!("{e:?}"));
    let mut coins = engine_blind::SystemCoins::open().unwrap();
    let mut trial = Trial::new(ask, Instant::now());
    let mut act = |b: &mut Bench, act: Option<Act>| {
        let done = act.map_or(Ok(()), |a| trial.act(&mut b.engine, a, &mut coins, Instant::now(), refusal)).map_err(|e| e.code);
        trial.listened(&b.engine);
        done.map(|_| Trial::json(Some(&trial), &b.engine).contains("\"may_answer\":true"))
    };
    act(&mut b, Some(Act::Begin(engine_blind::Task::Abx, 60))).unwrap();
    act(&mut b, Some(Act::SkipCheck)).unwrap();
    b.settle();
    b.advance(1.0);
    // What the ring held goes out first, and the target's queue.
    let mut waits: Vec<i32> = Vec::new();
    for _ in 0..8 {
        let mut may = act(&mut b, Some(Act::Listen(Button::X))).unwrap();
        assert_eq!(act(&mut b, Some(Act::Answer(Button::A))), Err("not_listened"));
        let mut n = 0;
        while !may {
            b.engine.sender().fake().advance(20_000_000).unwrap();
            b.settle();
            n += 1;
            assert!(n < 100, "never heard");
            may = act(&mut b, None).unwrap();
        }
        waits.push(n);
        act(&mut b, Some(Act::Answer(Button::A))).unwrap();
        b.advance(1.0);
    }
    // The first one while the target still fills up.
    assert!(waits.iter().all(|n| *n >= 25) && waits[1..].iter().all(|n| n.abs_diff(waits[1]) <= 1), "{waits:?}");
    // Something else is played, and louder: X is refused, and there is nothing to answer.
    b.engine.start(start("b")).unwrap();
    b.engine.set_volume(OutputLimits::new(-60.0, 0.0, -6.0).unwrap().level(-3.0).unwrap()).unwrap();
    b.settle();
    assert!(act(&mut b, Some(Act::Listen(Button::X))).is_err());
    b.advance(1.0);
    assert_eq!(act(&mut b, Some(Act::Answer(Button::A))), Err("not_listened"));
}

/// A choice waits for the next track, so what plays is not what the settings say. A would not be what is heard.
#[test]
fn a_choice_that_waits_is_in_the_way() {
    let mut b = bench(|_| {});
    music(&b, "a", 5.0, |_| 0.5);
    b.play(&["a"]);
    let was = b.engine.dsp(PLAIN);
    b.engine.set_dsp(PLAIN, &[(DspKind::Shaper, id("tpdf"))], Apply::NextTrack).unwrap();
    assert!(prepared(&mut b, ask()).unwrap_err().contains("waits for the next track"));
    b.engine.set_dsp(PLAIN, &[(DspKind::Shaper, was.chosen.iter().find(|c| c.0 == DspKind::Shaper).unwrap().1.clone())], Apply::NextTrack).unwrap();
    let r = prepared(&mut b, ask()).unwrap();
    assert_eq!(r.a, was.chosen, "what A was made with is told");
}

/// A limiter gives back most of what B is turned down by, so it takes many steps. What is promised is 0.02 dB.
#[test]
fn a_limiter_that_gives_back_does_not_leave_the_two_unequal() {
    let mut b = bench(|o| (o.processes, o.limits) = (vec!["four-times".into(), "half".into()], OutputLimits::new(-60.0, 0.0, 0.0).unwrap()));
    music(&b, "a", 5.0, |_| 1.0);
    b.play(&["a"]);
    let r = prepared(&mut b, out("half"));
    println!("{r:?}");
    assert!(r.unwrap().left_db.abs() <= 0.02);
}

/// The last seconds of a track are no whole passage of the grid, and are looked at all the same.
#[test]
fn the_end_of_a_track_is_searched_too() {
    // Cuts off what is louder than 0.3.
    let mut b = bench(|o| o.processes = vec!["rough".into()]);
    music(&b, "a", 5.0, |t| if t > 4.1 && t % 0.2 < 0.05 { 1.4 } else { 0.4 });
    b.play(&["a"]);
    let r = prepared(&mut b, Compare { passage: None, ..out("rough") }).unwrap();
    assert_eq!((r.from_s, r.to_s, r.looked_at), (3.0, 5.0, Some(1.0)));
}

// ---- telling nothing ----

/// What the host says while a version plays, and when a switch is heard, do not depend on the version.
#[test]
fn the_status_and_the_time_of_a_switch_say_nothing() {
    let mut b = bench(|o| o.processes = vec!["half".into()]);
    music(&b, "a", 6.0, |_| 0.5);
    b.play(&["a"]);
    prepared(&mut b, Compare { volume_db: -3.0, passage: Some((1.0, 5.0)), ..out("half") }).unwrap();
    let mut seen = Vec::new();
    for to in [0, 1, 2, 4] {
        let before = begin(&mut b);
        b.advance(1.0);
        let place = b.sent(1).len();
        b.engine.listening_sound(to).unwrap();
        b.advance(1.0);
        let (words, says) = (shown(&b, before), format!("{:?} {:?} {:?} {:?}", Status { play_serial: 0, ..b.status() }, b.engine.gain(), b.engine.listening(), b.engine.dsp(PLAIN)));
        seen.push((to, place - before, words, says));
    }
    let still = seen[0].clone();
    for (to, place, words, says) in &seen[1..] {
        assert_eq!(says, &still.3, "version {to}");
        assert_eq!(*place, still.1);
        let first = words.iter().zip(&still.2).position(|(a, b)| a != b).expect("another version sounds different here") / 2;
        // From the order to the first word that is new: what the ring held, the same each time.
        let wait = first - place / 2;
        assert!((RATE as usize / 5..RATE as usize / 5 + 60).contains(&wait), "version {to} after {wait} frames");
    }
}

#[test]
fn every_other_wish_ends_the_test_or_is_refused() {
    let mut b = bench(|_| {});
    music(&b, "a", 5.0, |_| 0.5);
    music(&b, "b", 5.0, |_| 0.5);
    b.play(&["a", "b"]);
    prepared(&mut b, ask()).unwrap();
    begin(&mut b);
    b.advance(0.5);
    assert_eq!(b.engine.listening().stage, ListeningStage::Playing);
    assert!(b.engine.seek(id("a"), 0.0).is_err());
    assert!(b.engine.set_dsp(PLAIN, &[(DspKind::Shaper, id("tpdf"))], Apply::Now).is_err());
    assert!(b.engine.listening_sound(9).is_err());
    // A pause holds it, silent.
    b.engine.pause().unwrap();
    b.advance(1.0);
    assert_eq!(b.status().state, State::Paused);
    let words = b.sent(1);
    assert!(words[words.len() - 9600..].iter().all(|x| *x == 0));
    b.engine.resume().unwrap();
    b.advance(1.0);
    assert!(b.sent(1).iter().rev().take(9600).any(|x| *x != 0));
    // Another track takes over; the versions are let go of, and made again when the test goes on.
    b.engine.start(start("b")).unwrap();
    b.settle();
    b.advance(0.5);
    assert_eq!((b.engine.listening().stage, b.status().current), (ListeningStage::LetGo, Some(id("b"))));
    assert!(b.engine.listening_sound(1).is_err());
    assert!(b.engine.listening_play(1).is_err());
    ready(&mut b).unwrap();
    begin(&mut b);
    b.advance(0.5);
    assert_eq!(b.status().current, Some(id("a")));
    // Prepared in a pause: it begins from there. A track that has left the queue cannot come back.
    b.engine.pause().unwrap();
    b.advance(0.5);
    begin(&mut b);
    b.advance(0.5);
    assert_eq!((b.engine.listening().stage, b.status().state), (ListeningStage::Playing, State::Playing));
    // The end: the music stands at the passage, and nothing is held any more.
    b.engine.listening_end();
    b.settle();
    b.advance(0.5);
    assert_eq!((b.engine.listening(), b.status().state), (Listening::default(), State::Paused));
    assert!((b.status().position_s - 1.0).abs() < 0.01);
    b.engine.resume().unwrap();
    prepared(&mut b, ask()).unwrap();
    let rest = b.items(&["b"]);
    b.engine.set_queue(&rest, Some(start("b"))).unwrap();
    b.settle();
    let why = format!("{:?}", b.engine.listening_play(0));
    assert!(why.contains("has left the queue"), "{why}");
    b.play_out();
    b.assert_no_underrun();
}
