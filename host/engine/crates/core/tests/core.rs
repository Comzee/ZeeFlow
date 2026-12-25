// SPDX-License-Identifier: MIT
//! What the player core does with the music, read at the output: which samples leave, when, at which level, and what the
//! status says meanwhile.

mod support;

use dsp_api::{Registry, Setup};
use engine_control::engine::*;
use engine_core::OutputConfig;
use support::*;

#[test]
fn without_dsp_every_bit_arrives() {
    for (rate, bits, channels) in [(44_100, 16, 2), (96_000, 24, 2), (48_000, 24, 1)] {
        let mut b = Bench::on(PLAIN);
        let x = b.track("a", 2.5, rate, bits, channels);
        b.play(&["a"]);
        b.play_out();
        assert_same(&b.sent(1), &on_the_wire(&x, bits, channels));
        b.assert_no_underrun();
        assert_eq!(b.calls()[..3], ["open 0".to_string(), format!("set_format {rate}"), format!("start {rate}")]);
        let s = b.status();
        assert_eq!((s.state, s.current, s.last_error), (State::Stopped, Some(id("a")), None));
    }
}

#[test]
fn an_album_runs_through_without_a_seam() {
    let mut b = Bench::on(PLAIN);
    let mut want = b.track("a", 1.234, 44_100, 16, 2);
    let y = b.track("b", 0.05, 44_100, 16, 2);
    let z = b.track("c", 2.0, 44_100, 24, 2);
    want.extend(&y);
    let mut want = on_the_wire(&want, 16, 2);
    want.extend(on_the_wire(&z, 24, 2));
    b.play(&["a", "b", "c"]);
    let s = b.status();
    assert_eq!((s.state, s.play_serial, s.current), (State::Playing, 1, Some(id("a"))));
    let s = b.until(|s| s.current != Some(id("a")));
    assert!(s.state == State::Playing && s.play_serial >= 2);
    let s = b.until(|s| s.current == Some(id("c")));
    assert_eq!((s.state, s.play_serial, s.source.unwrap().bits), (State::Playing, 3, 24));
    b.play_out();
    assert_same(&b.sent(1), &want);
    b.assert_no_underrun();
    assert_eq!(b.calls().iter().filter(|c| c.starts_with("start")).count(), 1);
}

/// The ring is filled by its words, not by its blocks, and the chain takes one channel or two in one stream.
#[test]
fn very_short_tracks_and_mono_ones_leave_no_gap() {
    for names in [["a", "s1", "s2", "s3", "m", "b"], ["s1", "s2", "s3", "m", "a", "b"]] {
        let mut b = Bench::on(PLAIN);
        let mut want = Vec::new();
        for n in names {
            let (seconds, channels) = if n.starts_with('s') { (0.005, 2) } else { (0.8, if n == "m" { 1 } else { 2 }) };
            want.extend(on_the_wire(&b.track(n, seconds, 44_100, 16, channels), 16, channels));
        }
        b.play(&names);
        b.play_out();
        assert_same(&b.sent(1), &want);
        b.assert_no_underrun();
        assert_eq!((b.opened_streams(), b.engine.waits()), (1, 0));
    }
}

/// What the chain of the `full` output should make of a source, computed at once from its parts.
fn by_hand(samples: &[i32], rate: u32, bits: u32, up: u32, level_db: f64) -> Vec<i32> {
    let mut r = Registry::new();
    dsp_basic::register(&mut r);
    let mut filters = r.filter("kaiser").unwrap()(rate, rate * up, 2).unwrap();
    let setup = Setup { rate_hz: rate * up, bits: 24, channels: 2 };
    let mut limiters = r.process("limiter").unwrap()(&setup).unwrap();
    let mut shapers = r.quantiser("shaped").unwrap()(&setup).unwrap();
    let mut out = vec![0; samples.len() * up as usize];
    for c in 0..2 {
        let x: Vec<f64> = samples.iter().skip(c).step_by(2).map(|s| *s as f64 / (1u64 << (bits - 1)) as f64).collect();
        let mut y = Vec::new();
        filters[c].process(&x, &mut y);
        filters[c].flush(&mut y);
        let gain = dsp_basic::gain::from_db(level_db);
        let from = filters[c].delay() as usize;
        let mut y: Vec<f64> = y[from..from + x.len() * up as usize].iter().map(|v| v * gain).collect();
        let late = limiters[c].delay();
        y.resize(y.len() + late, 0.0);
        limiters[c].process(&mut y);
        let mut words = vec![0; y.len() - late];
        shapers[c].process(&y[late..], &mut words);
        words.iter().enumerate().for_each(|(i, w)| out[2 * i + c] = *w);
    }
    out
}

#[test]
fn the_full_chain_makes_exactly_what_its_parts_make() {
    let mut b = Bench::on(FULL);
    // Two tracks and one filter over both: the seam is not heard because there is none.
    let mut x = b.track("a", 1.5, 44_100, 16, 2);
    x.extend(b.track("b", 1.0, 44_100, 16, 2));
    b.play(&["a", "b"]);
    assert_eq!(b.status().output_rate_hz, Some(352_800));
    b.play_out();
    assert_same(&b.sent(1), &by_hand(&x, 44_100, 16, 8, -20.0));
    b.assert_no_underrun();
}

#[test]
fn a_process_that_needs_both_channels_gets_them_behind_the_others() {
    let mut list = outputs();
    // Also when it is named first.
    list[1].processes = vec!["swap".into(), "limiter".into()];
    let mut b = Bench::new(list);
    let mut x = b.track("a", 1.5, 44_100, 16, 2);
    b.activate(FULL);
    b.play(&["a"]);
    b.play_out();
    // Up to there both channels are treated alike, so swapping at the end is swapping at the start.
    x.chunks_exact_mut(2).for_each(|f| f.swap(0, 1));
    assert_same(&b.sent(1), &by_hand(&x, 44_100, 16, 8, -20.0));
    b.assert_no_underrun();
}

#[test]
fn another_rate_gets_a_stream_of_its_own() {
    let mut b = Bench::on(PLAIN);
    let mut want = on_the_wire(&b.track("a", 1.0, 44_100, 16, 2), 16, 2);
    want.extend(on_the_wire(&b.track("b", 1.0, 48_000, 24, 2), 24, 2));
    b.play(&["a", "b"]);
    let s = b.until(|s| s.current == Some(id("b")) && s.state == State::Playing);
    assert_eq!((s.play_serial, s.output_rate_hz), (2, Some(48_000)));
    b.play_out();
    assert_same(&b.sent(1), &want);
    let calls = b.calls();
    assert_eq!(calls[1..7], ["set_format 44100", "start 44100", "stop 44100", "set_format 48000", "start 48000", "stop 48000"]);
}

#[test]
fn a_pause_loses_nothing() {
    if in_buffer() {
        return;
    }
    let mut b = Bench::on(PLAIN);
    let x = on_the_wire(&b.track("a", 3.0, 44_100, 16, 2), 16, 2);
    b.play(&["a"]);
    b.advance(1.0);
    b.engine.pause().unwrap();
    b.engine.pause().unwrap();
    assert_eq!(b.status().state, State::Paused);
    b.advance(1.5);
    let held = b.status().position_s;
    b.advance(1.0);
    assert_eq!(b.status().position_s, held);
    assert!((1.0..1.9).contains(&held), "{held}");
    b.engine.resume().unwrap();
    b.engine.resume().unwrap();
    assert_eq!(b.status().state, State::Playing);
    b.play_out();
    let got = b.sent(1);
    // The music with the silence cut out; the 10 ms before and after it are faded, and never louder than they were.
    let (from, frames) = silence(&got);
    let fade = 441;
    let at = (held * 44_100.0).round() as usize;
    assert!(from.abs_diff(at) <= 2, "silence from frame {from}, the position held at {at}");
    assert_eq!(got.len(), x.len() + 2 * (got.len() / 2 - x.len() / 2));
    let gap = (got.len() - x.len()) / 2;
    assert!(gap.abs_diff(frames) <= 2);
    assert_same(&got[..2 * (at - fade)], &x[..2 * (at - fade)]);
    assert_same(&got[2 * (at + gap + fade)..], &x[2 * (at + fade)..]);
    for i in 2 * (at - fade)..2 * (at + fade) {
        let g = if i < 2 * at { got[i] } else { got[i + 2 * gap] };
        assert!(g.unsigned_abs() <= x[i].unsigned_abs() + 1);
    }
    b.assert_no_underrun();
}

#[test]
fn a_start_may_be_paused_and_anywhere() {
    let mut b = Bench::on(PLAIN);
    let x = on_the_wire(&b.track("a", 3.0, 44_100, 16, 2), 16, 2);
    let items = b.items(&["a"]);
    b.engine.set_queue(&items, Some(Start { item_id: id("a"), position_s: 2.0, play: false })).unwrap();
    b.settle();
    b.advance(1.0);
    let s = b.status();
    assert_eq!((s.state, s.position_s, s.play_serial), (State::Paused, 2.0, 1));
    b.engine.resume().unwrap();
    b.play_out();
    let got = b.sent(1);
    let tail = 2 * 40_000;
    assert_same(&got[got.len() - tail..], &x[x.len() - tail..]);
    assert_eq!(b.status().play_serial, 1);
    // From its beginning, the first sample is untouched even after a paused start.
    b.engine.start(Start { play: false, ..start("a") }).unwrap();
    b.settle();
    b.advance(0.5);
    b.engine.resume().unwrap();
    b.play_out();
    let got = b.sent(1);
    assert_same(&got[got.len() - x.len()..], &x);
}

#[test]
fn a_seek_goes_there() {
    let mut b = Bench::on(PLAIN);
    let x = on_the_wire(&b.track("a", 6.0, 44_100, 16, 2), 16, 2);
    b.track("b", 2.0, 44_100, 16, 2);
    b.play(&["a"]);
    b.advance(1.0);
    b.engine.seek(id("a"), 4.0).unwrap();
    b.advance(1.0);
    let s = b.status();
    assert!((4.15..5.1).contains(&s.position_s) && s.play_serial == 1, "{s:?}");
    b.play_out();
    let got = b.sent(1);
    let tail = 2 * 80_000;
    assert_same(&got[got.len() - tail..], &x[x.len() - tail..]);
    assert_eq!(b.engine.seek(id("a"), 0.0), Err(EngineError::NotCurrent));

    // Back into a track whose successor is in the ring already: the track is loaded again, and nothing is skipped.
    b.play(&["a", "b"]);
    b.engine.seek(id("a"), 5.0).unwrap();
    b.until(|s| s.position_s > 5.75);
    b.engine.seek(id("a"), 1.0).unwrap();
    b.settle();
    b.advance(0.5);
    let s = b.status();
    assert!(s.current == Some(id("a")) && (1.0..2.0).contains(&s.position_s), "{s:?}");
    let serial = s.play_serial;
    let s = b.until(|s| s.current == Some(id("b")));
    assert_eq!(s.play_serial, serial + 1);
    // At or past the end: the end.
    b.engine.seek(id("b"), 1e9).unwrap();
    b.play_out();
    assert_eq!(b.status().last_error, None);
}

#[test]
fn the_level_is_the_one_asked_for() {
    let mut b = Bench::on(FULL);
    b.track("a", 6.0, 48_000, 24, 2);
    b.play(&["a"]);
    assert_eq!(b.engine.gain(), Gain { applied_db: -20.0, target_db: -20.0 });
    b.advance(1.0);
    let before = b.sent(1);
    b.engine.set_volume(outputs()[1].limits.level(-40.0).unwrap()).unwrap();
    // The ring still holds audio at the old level, and that is what leaves.
    assert_eq!(b.engine.gain(), Gain { applied_db: -20.0, target_db: -40.0 });
    b.advance(1.0);
    assert_eq!(b.engine.gain(), Gain { applied_db: -40.0, target_db: -40.0 });
    let from = b.sent(1).len();
    b.advance(1.0);
    let rms = |x: &[i32]| (x.iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / x.len() as f64).sqrt();
    let drop_db = 20.0 * (rms(&b.sent(1)[from..]) / rms(&before[before.len() / 2..])).log10();
    assert!((drop_db + 20.0).abs() < 0.1, "{drop_db} dB");
    // This output is never louder than its own limit, whoever made the level.
    let loud = OutputLimits::new(-60.0, 0.0, 0.0).unwrap().start();
    assert!(b.engine.set_volume(loud).is_err());
    assert_eq!(b.engine.gain().target_db, -40.0);
}

#[test]
fn a_trim_is_that_tracks_alone() {
    let mut b = Bench::on(PLAIN);
    let x = on_the_wire(&b.track("a", 1.0, 44_100, 16, 2), 16, 2);
    let y = on_the_wire(&b.track("b", 1.0, 44_100, 16, 2), 16, 2);
    let mut items = b.items(&["a", "b"]);
    items[0].trim_db = -6.0;
    b.engine.set_queue(&items, Some(start("a"))).unwrap();
    b.settle();
    b.play_out();
    let got = b.sent(1);
    let factor = 10f64.powf(-0.3);
    assert!(got[..x.len()].iter().zip(&x).all(|(g, x)| (*g as f64 - *x as f64 * factor).abs() <= 1.0));
    assert_same(&got[x.len()..], &y);
}

#[test]
fn a_slow_transfer_is_waited_for() {
    if in_buffer() {
        return;
    }
    let mut b = Bench::on(PLAIN);
    let f = b.make("a", 8.0, 44_100, 16, 2);
    let gate = Gate::new();
    b.server.route(&path("a"), Reply::Stall { body: arc(&f.bytes), send: f.bytes.len() / 2, gate: gate.clone() });
    let items = b.items(&["a"]);
    b.engine.set_queue(&items, Some(start("a"))).unwrap();
    // The load is not over, so `settle` would wait for it: wait for the state instead.
    let step = |b: &Bench| {
        b.engine.sender().fake().advance(20_000_000).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(3));
    };
    while b.status().state != State::Waiting {
        step(&b);
    }
    let s = b.status();
    assert!(s.position_s > 3.0 && s.loads == [Load::Loading], "{s:?}");
    for _ in 0..50 {
        step(&b);
    }
    assert_eq!((b.status().state, b.status().position_s), (State::Waiting, s.position_s));
    gate.open();
    b.settle();
    b.play_out();
    let (got, x) = (b.sent(1), on_the_wire(&f.samples, 16, 2));
    let (from, _) = silence(&got);
    let before = 2 * (from - 500);
    assert_same(&got[..before], &x[..before]);
    // Everything after the silence but the fade is there, to the last sample.
    let tail = x.len() - 2 * (from + 500);
    assert_same(&got[got.len() - tail..], &x[x.len() - tail..]);
    assert_eq!(b.engine.waits(), 1);
    assert_eq!(b.status().last_error, None);
}

#[test]
fn a_late_next_track_loses_no_sample() {
    let mut b = Bench::on(PLAIN);
    let x = on_the_wire(&b.track("a", 1.0, 44_100, 16, 2), 16, 2);
    let f = b.make("b", 1.0, 44_100, 16, 2);
    let gate = Gate::new();
    b.server.route(&path("b"), Reply::After { body: arc(&f.bytes), gate: gate.clone() });
    let items = b.items(&["a", "b"]);
    b.engine.set_queue(&items, Some(start("a"))).unwrap();
    while b.status().state != State::Waiting {
        b.engine.sender().fake().advance(20_000_000).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(3));
    }
    let s = b.status();
    assert_eq!((s.current, s.position_s, s.loads), (Some(id("a")), 1.0, vec![Load::Ready, Load::Loading]));
    gate.open();
    b.settle();
    b.play_out();
    let (got, y) = (b.sent(1), on_the_wire(&f.samples, 16, 2));
    assert_same(&got[..x.len()], &x);
    assert_same(&got[got.len() - y.len()..], &y);
    assert!(got[x.len()..got.len() - y.len()].iter().all(|w| *w == 0));
}

/// All of the first track is read and the next one is not there yet: a seek still goes back in the first.
#[test]
fn a_seek_back_while_the_next_track_is_late() {
    let mut b = Bench::on(PLAIN);
    let mut want = on_the_wire(&b.track("a", 2.0, 44_100, 16, 2), 16, 2);
    let f = b.make("b", 1.0, 44_100, 16, 2);
    let gate = Gate::new();
    b.server.route(&path("b"), Reply::After { body: arc(&f.bytes), gate: gate.clone() });
    let items = b.items(&["a", "b"]);
    b.engine.set_queue(&items, Some(start("a"))).unwrap();
    // The next track is still loading, so the engine does not settle: the clock goes on by itself.
    let until = |b: &Bench, what: &dyn Fn(f64) -> bool| {
        for _ in 0..200 {
            if what(b.status().position_s) {
                return;
            }
            b.engine.sender().fake().advance(20_000_000).unwrap();
            std::thread::sleep(std::time::Duration::from_millis(3));
        }
        panic!("it does not happen: {:?}", b.status());
    };
    until(&b, &|s| s >= 1.8);
    b.engine.seek(id("a"), 0.5).unwrap();
    until(&b, &|s| (0.5..1.5).contains(&s));
    gate.open();
    b.play_out();
    assert_eq!(b.status().last_error, None);
    want.extend(on_the_wire(&f.samples, 16, 2));
    let (got, skipped) = (b.sent(1), 2 * 44_100 * 6 / 10);
    assert_same(&got[got.len() - (want.len() - skipped)..], &want[skipped..]);
}

#[test]
fn the_list_changes_around_the_music() {
    let mut b = Bench::on(PLAIN);
    let x = on_the_wire(&b.track("a", 2.0, 44_100, 16, 2), 16, 2);
    b.track("b", 1.0, 44_100, 16, 2);
    let z = on_the_wire(&b.track("c", 1.0, 44_100, 16, 2), 16, 2);
    b.play(&["a", "b"]);
    b.advance(0.5);
    let missing = b.items(&["b", "c"]);
    assert_eq!(b.engine.set_queue(&missing, None), Err(EngineError::CurrentMissing));
    let mut elsewhere = b.items(&["a", "c"]);
    elsewhere[1].url = "http://192.0.2.1/x.flac".into();
    assert_eq!(b.engine.set_queue(&elsewhere, None), Err(EngineError::UrlNotAllowed(id("c"))));
    assert_eq!(b.status().loads, [Load::Ready, Load::Ready]);
    let other = b.items(&["c", "a", "c2"]);
    let other = vec![other[1].clone(), other[0].clone()];
    b.engine.set_queue(&other, None).unwrap();
    // Close to the end, samples of the next track are on their way.
    b.until(|s| s.position_s > 1.75);
    let only = b.items(&["a"]);
    assert_eq!(b.engine.set_queue(&only, None), Err(EngineError::TooLate));
    b.play_out();
    let mut want = x;
    want.extend(z);
    assert_same(&b.sent(1), &want);
    // Stopped, any list is taken; the row stays if it is in it.
    b.engine.set_queue(&only, None).unwrap();
    assert_eq!((b.status().current, b.status().loads), (None, vec![Load::None]));
    assert_eq!(b.engine.resume(), Err(EngineError::NoSuchItem));
}

#[test]
fn a_row_added_at_the_last_moment_still_plays() {
    let mut b = Bench::on(PLAIN);
    let mut want = on_the_wire(&b.track("a", 1.0, 44_100, 16, 2), 16, 2);
    want.extend(on_the_wire(&b.track("b", 1.0, 44_100, 16, 2), 16, 2));
    b.play(&["a"]);
    // All has gone out by then and only the end mark is left in the ring; the target holds 0.4 s. `b` gets a stream of its own.
    b.until(|s| s.position_s > 0.58);
    let items = b.items(&["a", "b"]);
    b.engine.set_queue(&items, None).unwrap();
    b.play_out();
    let s = b.status();
    assert_eq!((s.current, s.play_serial), (Some(id("b")), 2));
    assert_same(&b.sent(1), &want);
}

#[test]
fn what_cannot_be_played_says_why() {
    let mut b = Bench::on(PLAIN);
    b.track("good", 1.0, 44_100, 16, 2);
    b.track("fast", 1.0, 192_000, 24, 2);
    b.server.ok(&path("text"), b"this is not music");
    b.server.route(&path("gone"), Reply::Status(404));
    for (name, code) in [("gone", PlayErrorCode::FetchFailed), ("text", PlayErrorCode::BadAudio), ("fast", PlayErrorCode::RateNotSupported)] {
        b.play(&[name]);
        let s = b.status();
        let e = s.last_error.unwrap_or_else(|| panic!("{name}: no error"));
        assert_eq!((s.state, e.code, e.item_id, e.play_serial), (State::Stopped, code, Some(id(name)), s.play_serial), "{name}: {}", e.detail);
    }
    assert!(b.calls().iter().all(|c| c.starts_with("open")), "nothing of these may reach the target: {:?}", b.calls());

    // A bad track behind a good one: the good one plays out, then the play stops there and says so.
    b.play(&["good", "gone"]);
    assert_eq!(b.status().last_error, None);
    b.play_out();
    let s = b.status();
    assert_eq!((s.current, s.last_error.unwrap().code), (Some(id("gone")), PlayErrorCode::FetchFailed));
    b.play(&["good"]);
    assert_eq!((b.status().state, b.status().last_error), (State::Playing, None));
}

#[test]
fn a_part_that_crashes_ends_the_play_and_not_the_host() {
    for bad in ["bad-left", "bad-right", "bad-both"] {
        let mut list = outputs();
        list[1].processes = vec![bad.into()];
        let mut b = Bench::new(list);
        b.track("a", 3.0, 44_100, 16, 2);
        b.activate(FULL);
        b.play(&["a"]);
        let e = b.status().last_error.unwrap();
        assert_eq!((b.status().state, e.code, e.item_id), (State::Stopped, PlayErrorCode::DspFailed, Some(id("a"))));
        b.activate(PLAIN);
        b.play(&["a"]);
        assert_eq!((b.status().state, b.status().last_error), (State::Playing, None));
    }
}

#[test]
fn a_transfer_that_breaks_off_ends_the_play_with_the_reason() {
    let mut b = Bench::on(PLAIN);
    let f = b.make("a", 6.0, 44_100, 16, 2);
    let gate = Gate::new();
    b.server.route(&path("a"), Reply::Cut { body: arc(&f.bytes), send: f.bytes.len() * 3 / 4, gate: gate.clone() });
    let items = b.items(&["a"]);
    b.engine.set_queue(&items, Some(start("a"))).unwrap();
    while b.status().state != State::Playing {
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    gate.open();
    b.settle();
    b.play_out();
    let e = b.status().last_error.unwrap();
    assert_eq!((e.code, e.item_id), (PlayErrorCode::FetchFailed, Some(id("a"))));
    let (got, x) = (b.sent(1), on_the_wire(&f.samples, 16, 2));
    assert!(got.len() > x.len() / 2);
    assert_same(&got, &x[..got.len()]);
}

#[test]
fn a_target_that_is_away_or_goes_away() {
    let mut b = Bench::on(PLAIN);
    b.track("a", 3.0, 44_100, 16, 2);
    b.engine.sender().fake().refuse_connects(1).unwrap();
    b.play(&["a"]);
    let s = b.status();
    assert_eq!((s.state, s.last_error.unwrap().code), (State::Stopped, PlayErrorCode::OutputLost));
    b.engine.resume().unwrap();
    b.settle();
    assert_eq!(b.status().state, State::Playing);
    b.advance(0.5);
    b.engine.sender().fake().drop_connection(1, engine_sender::Reason::ReceiverLost).unwrap();
    b.settle();
    // The event arrives on a thread of the sender's.
    while b.status().state != State::Stopped {
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    let s = b.status();
    assert_eq!((s.current, s.last_error.unwrap().code), (Some(id("a")), PlayErrorCode::OutputLost));
    b.engine.sender().fake().refuse_rate(44_100).unwrap();
    b.engine.resume().unwrap();
    b.settle();
    assert_eq!(b.status().last_error.unwrap().code, PlayErrorCode::RateNotSupported);
}

#[test]
fn switching_outputs_mutes_first_and_keeps_each_level() {
    let mut b = Bench::on(PLAIN);
    b.track("a", 5.0, 44_100, 16, 2);
    b.play(&["a"]);
    b.advance(0.5);
    let (generation, sent) = (b.engine.work_generation(), b.sent(1).len());
    b.activate(FULL);
    assert_eq!(b.engine.work_generation(), generation + 1);
    assert_eq!((b.engine.output(), b.status().state), (Some(FULL), State::Stopped));
    assert_eq!(b.engine.gain(), Gain { applied_db: -20.0, target_db: -20.0 });
    b.advance(0.5);
    assert_eq!(b.sent(1).len(), sent, "the first output was sent something after it was muted");
    // The list and the row are still there.
    b.engine.resume().unwrap();
    b.settle();
    b.advance(1.0);
    assert_eq!(b.status().output_rate_hz, Some(352_800));
    let peak = b.sent(2).iter().map(|w| w.unsigned_abs()).max().unwrap() as f64 / 2f64.powi(31);
    assert!(peak < 0.1, "at -20 dB the peak is {peak}");
    b.engine.mute_and_retire().unwrap();
    assert_eq!(b.engine.output(), None);
    assert!(matches!(b.engine.start(start("a")), Err(EngineError::OutputUnavailable(_))));
}

#[test]
fn a_setup_that_cannot_work_is_refused_at_the_start() {
    let refused = |change: fn(&mut engine_core::OutputConfig)| {
        let mut o = outputs();
        change(&mut o[0]);
        let mut registry = Registry::new();
        dsp_basic::register(&mut registry);
        let loader = engine_loader::Config::new(&["http://127.0.0.1:1"]).unwrap();
        let config = engine_core::Config { outputs: o, registry, loader, realtime: false, output_cpu: None, event_cpu: None, two_threads: false, buffer_ms: 400 };
        engine_core::CoreEngine::new(config, engine_sender::Sender::new().unwrap()).err().expect("it was taken")
    };
    let e = refused(|o| o.filter = "brickwall".into());
    assert!(e.contains("plain") && e.contains("brickwall") && e.contains("kaiser-long"), "{e}");
    let e = refused(|o| o.dither = "shaped".into());
    assert!(e.contains("shaped") && e.contains("44100"), "{e}");
    assert!(refused(|o| o.bits = 12).contains("12"));
    assert!(refused(|o| o.max_rate_hz = 1_536_000).contains("1536000"));
}

#[test]
fn the_dsp_threads_have_their_names_when_the_engine_is_made() {
    // Other tests run beside this one: only this engine's own threads count, the ones that were not there before.
    let named = || -> Vec<(String, String)> {
        let tasks = std::fs::read_dir("/proc/self/task").unwrap().flatten();
        tasks.filter_map(|t| Some((t.file_name().into_string().ok()?, std::fs::read_to_string(t.path().join("comm")).ok()?))).filter(|(_, n)| n.starts_with("dsp-")).collect()
    };
    let before = named();
    let _b = Bench::new(outputs());
    let mut new: Vec<String> = named().into_iter().filter(|t| !before.contains(t)).map(|(_, n)| n.trim().to_string()).collect();
    new.sort();
    new.dedup();
    assert_eq!(new, ["dsp-0", "dsp-1"]);
}

fn pick(kind: DspKind, name: &str) -> (DspKind, Id) {
    (kind, id(name))
}

#[test]
fn another_filter_from_the_next_track_or_now() {
    let mut b = Bench::on(FULL);
    for n in ["a", "b", "c"] {
        b.track(n, 2.0, 44_100, 16, 2);
    }
    b.play(&["a", "b", "c"]);
    b.advance(0.5);
    // A choice for other music changes nothing here.
    b.engine.set_dsp(FULL, &[pick(DspKind::FilterHires, "kaiser-long")], Apply::Now).unwrap();
    assert!(!b.engine.dsp(FULL).pending);
    b.engine.set_dsp(FULL, &[pick(DspKind::Filter1x, "kaiser-long"), pick(DspKind::Format, "pcm96"), pick(DspKind::Shaper, "tpdf")], Apply::NextTrack).unwrap();
    assert!(b.engine.dsp(FULL).pending);
    let gain = b.engine.gain();
    assert_eq!((b.status().output_rate_hz, b.status().play_serial), (Some(352_800), 1));
    while b.status().play_serial == 1 {
        b.tick();
        b.settle();
    }
    let s = b.status();
    assert_eq!((s.current, s.output_rate_hz, s.last_error, b.engine.dsp(FULL).pending), (Some(id("b")), Some(88_200), None, false));
    // The track before it is whole and untouched: the same words as in a play without any choice. Behind it the new stream begins.
    let mut alone = Bench::on(FULL);
    alone.track("a", 2.0, 44_100, 16, 2);
    alone.play(&["a"]);
    alone.play_out();
    let want = alone.sent(1);
    assert_eq!(want.len(), 2 * 2 * 352_800);
    assert_same(&b.sent(1)[..want.len()], &want);

    b.advance(1.0);
    b.engine.pause().unwrap();
    b.settle();
    b.advance(1.0);
    let before = b.status();
    b.engine.set_dsp(FULL, &[pick(DspKind::Format, "source")], Apply::Now).unwrap();
    b.settle();
    let s = b.status();
    assert_eq!((s.state, s.play_serial, s.current, s.output_rate_hz), (State::Paused, 2, Some(id("b")), Some(44_100)));
    assert!((s.position_s - before.position_s).abs() < 0.001, "{before:?} then {s:?}");
    assert_eq!((b.engine.gain(), b.engine.dsp(FULL).pending), (gain, false));
    b.engine.resume().unwrap();
    b.play_out();
    let s = b.status();
    assert_eq!((s.current, s.play_serial, s.last_error), (Some(id("c")), 3, None));
}

#[test]
fn a_choice_that_cannot_work_changes_nothing() {
    let mut b = Bench::on(FULL);
    let was = b.engine.dsp(FULL);
    assert_eq!(was.chosen, [pick(DspKind::Filter1x, "kaiser"), pick(DspKind::FilterHires, "kaiser"), pick(DspKind::Shaper, "shaped"), pick(DspKind::Rate, "own-family"), pick(DspKind::Format, "pcm384")]);
    let mut refused = |o, c: &[(DspKind, Id)]| b.engine.set_dsp(o, c, Apply::Now).unwrap_err();
    assert_eq!(refused(FULL, &[pick(DspKind::Shaper, "tpdf"), pick(DspKind::Filter1x, "x")]), EngineError::NoSuchOption(DspKind::Filter1x));
    assert_eq!(refused(FULL, &[pick(DspKind::Modulator, "x")]), EngineError::NoSuchOption(DspKind::Modulator));
    for (o, c, why) in [
        (FULL, pick(DspKind::Format, "source"), "\"shaped\" does not work at 44100 Hz"),
        (FULL, pick(DspKind::Format, "pcm768"), "384000 Hz at most"),
        (PLAIN, pick(DspKind::Shaper, "shaped"), "no rate up to 96000 Hz"),
    ] {
        match refused(o, &[c]) {
            EngineError::OptionRefused(e) => assert!(e.contains(why), "{e}"),
            e => panic!("{e:?}"),
        }
    }
    assert_eq!(b.engine.dsp(FULL), was);
}

#[test]
fn the_list_of_options_says_what_this_output_can_do() {
    let mut b = Bench::on(PLAIN);
    let all = b.engine.dsp_options(FULL);
    let find = |k: DspKind, n: &str| all.iter().find(|x| x.0 == k).unwrap().1.iter().find(|o| o.id == id(n)).unwrap().clone();
    assert_eq!(all.iter().map(|x| x.0).collect::<Vec<_>>(), [DspKind::Filter1x, DspKind::FilterHires, DspKind::Shaper, DspKind::Rate, DspKind::Format]);
    assert_eq!(find(DspKind::FilterHires, "kaiser").rates_hz, [176_400, 192_000, 352_800, 384_000]);
    assert_eq!(find(DspKind::Shaper, "shaped").rates_hz, [176_400, 192_000, 352_800, 384_000]);
    // 11 ns for each of 2 x 384,000 samples a second.
    assert!((find(DspKind::Filter1x, "kaiser").cpu_share.unwrap() - 0.0084).abs() < 0.0001);
    assert_eq!([3, 4].map(|k| all[k].1.iter().filter(|o| o.recommended).map(|o| o.id).collect::<Vec<_>>()), [[id("own-family")], [id("pcm384")]]);
    // Recommended for music above 48 kHz only, also while the format lets no filter run.
    b.engine.set_dsp(FULL, &[(DspKind::Format, id("source")), (DspKind::Shaper, id("tpdf"))], Apply::Now).unwrap();
    for list in [&all, &b.engine.dsp_options(FULL)] {
        assert_eq!([0, 1].map(|k| list[k].1.iter().filter(|o| o.recommended).map(|o| o.id).collect::<Vec<_>>()), [vec![], vec![id("kaiser-long")]]);
    }
    assert_eq!(all[4].1.iter().filter(|o| o.refused.is_some()).map(|o| o.id).collect::<Vec<_>>(), [id("pcm768")]);
    for (kind, chosen) in b.engine.dsp(PLAIN).chosen {
        assert!(b.engine.dsp_options(PLAIN).iter().any(|(k, l)| *k == kind && l.iter().any(|o| o.id == chosen && o.refused.is_none())));
    }
}

#[test]
fn the_engine_can_go_while_it_fills_its_ring() {
    for _ in 0..30 {
        let mut b = Bench::on(FULL);
        b.track("a", 4.0, 44_100, 16, 2);
        b.play(&["a"]);
        // The ring is dry now, and the worker busy, when the engine is dropped.
        b.engine.sender().fake().advance(1_000_000_000).unwrap();
    }
}

#[test]
fn what_was_measured_here_counts() {
    use engine_core::speed::{Job, Speeds, Stage};
    let mut b = Bench::on(FULL);
    let find = |b: &Bench, n: &str| b.engine.dsp_options(FULL)[0].1.iter().find(|o| o.id == id(n)).unwrap().clone();
    assert!(!find(&b, "kaiser").cpu_share_here && find(&b, "kaiser").cpu_share.is_some(), "the author's");
    let mut s = Speeds::default();
    let job = |stage, name: &str, rate| Job { stage, name: name.into(), rate };
    s.insert(job(Stage::Filter1x, "kaiser", 8), Some(100.0));
    s.insert(job(Stage::Filter1x, "kaiser-long", 8), Some(3000.0));
    s.insert(job(Stage::Shaper, "tpdf", 8), Some(2400.0));
    b.engine.set_speeds(s.clone(), false);
    assert!(find(&b, "kaiser-long").refused.is_none(), "who knows on which processor");
    b.engine.set_speeds(s, true);
    let o = find(&b, "kaiser");
    // Two channels of 384,000 samples a second.
    assert!(o.cpu_share_here && (o.cpu_share.unwrap() - 0.0768).abs() < 1e-6 && o.refused.is_none());
    assert!(find(&b, "kaiser-long").refused.unwrap().contains("too slow"));
    // The dither alone takes 92 % of a processor; with the filter it is too much.
    let e = b.engine.set_dsp(FULL, &[pick(DspKind::Shaper, "tpdf")], Apply::NextTrack).unwrap_err();
    assert!(matches!(&e, EngineError::OptionRefused(why) if why.contains("1.0 processors")), "{e:?}");
}

#[test]
fn a_switch_shows_the_place_it_goes_on_from() {
    let mut b = Bench::on(FULL);
    b.track("a", 6.0, 44_100, 16, 2);
    b.play(&["a"]);
    b.advance(3.0);
    let before = b.status();
    let mut last = before.position_s;
    for (n, filter) in ["kaiser-long", "kaiser", "kaiser-long"].into_iter().enumerate() {
        b.engine.set_dsp(FULL, &[pick(DspKind::Filter1x, filter)], Apply::Now).unwrap();
        // Every status from the call on, until it plays again; the last switch comes into the one before it.
        loop {
            let s = b.status();
            // Never back, and on only by what the target still holds and plays out.
            let most = before.position_s + 0.41 * (n + 1) as f64;
            assert!(s.position_s >= last - 0.001 && s.position_s <= most + 0.001, "{last}, then {s:?}");
            assert_eq!((s.duration_s, s.source), (before.duration_s, before.source));
            last = s.position_s;
            if n > 0 || s.state == State::Playing {
                break;
            }
        }
    }
    b.settle();
    b.advance(0.2);
    let place = b.status().position_s;
    b.advance(0.5);
    assert!((b.status().position_s - place - 0.5).abs() < 0.001);
    b.engine.seek(id("a"), 5.0).unwrap();
    b.engine.stop();
    assert_eq!((b.status().position_s, b.status().duration_s), (0.0, None));
    // A start inside a track says so at once.
    let items = b.items(&["a"]);
    b.engine.set_queue(&items, Some(Start { position_s: 2.0, ..start("a") })).unwrap();
    assert!((b.status().position_s - 2.0).abs() < 0.1);
}

/// A file in which every frame has its own number, so that each word sent says where it is from.
fn numbered(b: &Bench, name: &str, frames: usize) {
    let samples = (0..2 * frames).map(|i| (i / 2) as i32 + 1).collect();
    b.server.ok(&path(name), &support::flac::encode_samples(&support::flac::Spec::new(44_100, 24, 2, frames), samples, support::flac::Lies::default()).bytes);
}

/// Without a filter and at full level, so that the numbers arrive as they are.
fn numbers(preload: bool) -> Bench {
    let mut list = outputs();
    list[1] = OutputConfig { filter: "none".into(), filter_hires: "none".into(), dither: "tpdf".into(), processes: Vec::new(), limits: OutputLimits::new(-60.0, 0.0, 0.0).unwrap(), preload, ..list[1].clone() };
    let mut b = Bench::new(list);
    activate(&mut b.engine, FULL, OutputLimits::new(-60.0, 0.0, 0.0).unwrap().start()).unwrap();
    b
}

#[test]
fn a_switch_goes_on_with_the_first_frame_that_did_not_go_out() {
    let frames = 44_100 * 3;
    for at in [0.1, 0.75, 1.5] {
        let mut b = numbers(false);
        numbered(&b, "a", frames);
        b.play(&["a"]);
        b.advance(at);
        let before = b.sent(1);
        assert!((b.status().position_s - at).abs() < 0.005, "what is heard, not what the target holds: {:?}", b.status());
        b.engine.set_dsp(FULL, &[pick(DspKind::Shaper, "none")], Apply::Now).unwrap();
        b.settle();
        b.play_out();
        let all = b.sent(1);
        let (first, second) = all.split_at(before.len());
        assert_eq!(first.len() + second.len(), 2 * frames, "no frame twice and none left out");
        let n = first.len() / 2;
        assert_eq!(first[first.len() - 1] >> 8, n as i32);
        // It is faded in over 10 ms.
        for (i, w) in second.iter().enumerate().skip(2 * 600) {
            assert_eq!(*w >> 8, (n + i / 2) as i32 + 1);
        }
    }
}

/// Lets a target that preloads take everything, up to the end mark.
fn load(b: &Bench) {
    for _ in 0..400 {
        if b.status().state != State::Loading {
            return;
        }
        b.tick();
    }
    panic!("it does not load to its end: {:?}", b.status());
}

#[test]
fn a_target_that_preloads_is_silent_until_it_has_the_end() {
    let mut b = numbers(true);
    numbered(&b, "a", 44_100 * 2);
    b.play(&["a"]);
    b.advance(0.5);
    let s = b.status();
    assert_eq!((s.state, s.position_s, s.duration_s, s.output_rate_hz), (State::Loading, 0.0, Some(2.0), Some(44_100)));
    // Nothing of it can be held or changed.
    assert!(matches!(b.engine.pause(), Err(EngineError::OutOfReach(why)) if why.contains("cannot be paused")));
    assert!(matches!(b.engine.set_volume(outputs()[1].limits.level(-30.0).unwrap()), Err(EngineError::OutOfReach(why)) if why.contains("stop")));
    // But nothing was heard yet: another filter or place means to load again, from there.
    b.engine.set_dsp(FULL, &[pick(DspKind::Shaper, "none")], Apply::Now).unwrap();
    b.settle();
    assert_eq!((b.status().state, b.status().position_s, b.status().play_serial, b.status().last_error), (State::Loading, 0.0, 1, None));
    b.advance(0.3);
    let before = b.sent(1).len();
    b.engine.seek(id("a"), 1.0).unwrap();
    b.settle();
    assert_eq!((b.status().state, b.status().position_s), (State::Loading, 1.0));
    load(&b);
    assert_eq!(b.sent(1).len() - before, 2 * 44_100, "the second half, whole");

    // Now it plays, for the second that this lasts, and nobody can reach it.
    let began = std::time::Instant::now();
    let s = b.status();
    assert!(s.state == State::Playing && (0.99..1.3).contains(&s.position_s), "{s:?}");
    std::thread::sleep(std::time::Duration::from_millis(400));
    let s = b.status();
    assert!(s.state == State::Playing && (s.position_s - 1.0 - began.elapsed().as_secs_f64()).abs() < 0.1, "{s:?}");
    assert!(matches!(b.engine.pause(), Err(EngineError::OutOfReach(_))));
    assert!(matches!(b.engine.seek(id("a"), 0.0), Err(EngineError::OutOfReach(_))));
    assert!(matches!(b.engine.set_dsp(FULL, &[pick(DspKind::Shaper, "tpdf")], Apply::Now), Err(EngineError::OutOfReach(why)) if why.contains("next_track")));
    assert!(b.engine.dsp(FULL).chosen.contains(&pick(DspKind::Shaper, "none")), "refused, so not chosen");
    b.engine.set_dsp(FULL, &[pick(DspKind::Shaper, "tpdf")], Apply::NextTrack).unwrap();
    while b.status().state == State::Playing {
        assert!(began.elapsed().as_secs() < 5);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!((0.9..1.6).contains(&began.elapsed().as_secs_f64()));
    assert_eq!((b.status().state, b.status().last_error), (State::Stopped, None));
}

#[test]
fn a_stop_cuts_a_target_that_loads_and_says_when_it_plays_on() {
    let mut b = numbers(true);
    numbered(&b, "a", 44_100 * 2);
    let calls = |b: &Bench| b.engine.sender().fake().calls().iter().filter(|c| c.name == "stop").count();
    b.play(&["a"]);
    b.advance(0.5);
    b.engine.stop();
    assert_eq!((b.status().state, b.status().last_error.clone()), (State::Stopped, None));
    assert!(calls(&b) > 0);
    b.play(&["a"]);
    load(&b);
    b.engine.stop();
    let on = |b: &Bench| b.engine.plays_on(FULL);
    let left = on(&b).expect("it plays on");
    assert!((1.5..=2.0).contains(&left.left_s) && left.level_db == 0.0, "{left:?}");
    // The listener asked for this stop: no error.
    assert_eq!((b.status().state, b.status().last_error, b.engine.preloads(FULL), b.engine.preloads(PLAIN)), (State::Stopped, None, true, false));

    // It takes no other stream meanwhile. That play fails, and what is known of the old one stays, also behind another output.
    b.engine.sender().fake().refuse_connects(1).unwrap();
    b.play(&["a"]);
    let s = b.status();
    assert!(s.state == State::Stopped && s.last_error.as_ref().is_some_and(|e| e.code == PlayErrorCode::OutOfReach && e.detail.contains("from its memory")), "{s:?}");
    b.activate(PLAIN);
    assert!(on(&b).is_some_and(|p| p.left_s < left.left_s) && b.engine.plays_on(PLAIN).is_none());
    let began = std::time::Instant::now();
    while on(&b).is_some() {
        assert!(began.elapsed().as_secs() < 5);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

/// Whoever restarts the target to silence it can play again at once: the host's reckoning of what it still plays is no reason to refuse.
#[test]
fn a_target_that_was_restarted_plays_at_once() {
    let mut b = numbers(true);
    numbered(&b, "a", 44_100 * 20);
    b.play(&["a"]);
    load(&b);
    b.engine.stop();
    let left = |b: &Bench| b.engine.plays_on(FULL).map(|p| p.left_s);
    assert!(left(&b).is_some_and(|s| s > 15.0));
    // It takes a connection now.
    b.play(&["a"]);
    let s = b.status();
    assert_eq!((s.state, s.play_serial, s.last_error, left(&b)), (State::Loading, 2, None, None));
    // Nothing of the old play is left when this one is stopped, and the new one counts from its own end.
    b.engine.stop();
    assert_eq!(left(&b), None);
    b.play(&["a"]);
    load(&b);
    assert!(b.status().state == State::Playing && left(&b).is_some_and(|s| s > 15.0), "{:?}", b.status());
}

/// The sender tells of a stream's end a moment later. What the listener does in that moment must not be taken for the old play's.
#[test]
fn a_command_right_at_the_end_of_a_stream() {
    let mut b = numbers(true);
    numbered(&b, "a", 44_100 / 10);
    for _ in 0..40 {
        let sent = b.engine.sender().fake().block_count(1).map_or(0, |c| c.1);
        b.play(&["a"]);
        b.engine.sender().fake().advance(1_000_000_000).unwrap();
        assert_eq!(b.engine.sender().fake().block_count(1).unwrap().1 - sent, 8 * 4_410, "the target has it all");
        b.engine.stop();
        assert!(b.engine.plays_on(FULL).is_some(), "it has the end mark, so it plays");
    }
    let mut b = numbers(false);
    numbered(&b, "a", 44_100 / 10);
    numbered(&b, "b", 44_100);
    for _ in 0..40 {
        b.play(&["a"]);
        b.engine.sender().fake().advance(1_000_000_000).unwrap();
        let items = b.items(&["b", "a"]);
        b.engine.set_queue(&items, Some(start("b"))).unwrap();
        b.settle();
        b.advance(0.2);
        let s = b.status();
        assert_eq!((s.state, s.current, s.last_error), (State::Playing, Some(id("b")), None));
    }
}

#[test]
fn what_begins_paused_waits_before_a_target_that_preloads() {
    let mut b = numbers(true);
    numbered(&b, "a", 44_100);
    let items = b.items(&["a"]);
    b.engine.set_queue(&items, Some(Start { play: false, ..start("a") })).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(200));
    assert_eq!((b.status().state, b.opened_streams()), (State::Loading, 0));
    b.engine.resume().unwrap();
    while b.opened_streams() == 0 {
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    load(&b);
    assert_eq!(b.sent(1).len(), 2 * 44_100, "no silence before it");
}

#[test]
fn a_target_that_preloads_keeps_no_silence_for_a_late_track() {
    let mut b = numbers(true);
    numbered(&b, "a", 44_100);
    let gate = Gate::new();
    let f = b.make("b", 1.0, 44_100, 24, 2);
    b.server.route(&path("b"), Reply::After { body: arc(&f.bytes), gate: gate.clone() });
    let items = b.items(&["a", "b"]);
    b.engine.set_queue(&items, Some(start("a"))).unwrap();
    let began = std::time::Instant::now();
    while b.engine.waits() == 0 {
        assert!(began.elapsed().as_secs() < 5);
        b.engine.sender().fake().advance(20_000_000).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(3));
    }
    std::thread::scope(|s| {
        s.spawn(|| {
            std::thread::sleep(std::time::Duration::from_millis(300));
            gate.open();
        });
        // The target asks now, and is answered when the music is there.
        b.engine.sender().fake().advance(500_000_000).unwrap();
    });
    b.play_out();
    let mut want: Vec<i32> = (0..2 * 44_100).map(|i| (i / 2 + 1) << 8).collect();
    want.extend(on_the_wire(&f.samples, 24, 2));
    assert_same(&b.sent(1), &want);
    assert_eq!((b.status().current, b.status().play_serial, b.status().underruns), (Some(id("b")), 2, 0));
}
