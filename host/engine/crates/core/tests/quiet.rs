// SPDX-License-Identifier: MIT
//! Changes in what waits in the ring ([`Changes::InBuffer`]). First of all that none is ever loud, whatever is pressed how fast; then that each goes where it
//! should, soon, and that the music behind it is the music, bit for bit.

mod support;

use engine_control::engine::*;
use engine_core::{Changes, OutputConfig};
use support::*;

const RATE: usize = 44_100;

struct Random(u64);
impl Random {
    fn below(&mut self, n: u64) -> u64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.0 >> 33) % n
    }
}

/// 32 bits, no dither, at 0 dB.
fn bench(change: impl FnOnce(&mut OutputConfig)) -> Bench {
    let mut list = outputs();
    list[0].max_rate_hz = 768_000;
    change(&mut list[0]);
    let level = list[0].limits.start();
    let mut b = Bench::new(list);
    b.engine.set_changes(PLAIN, Changes::InBuffer);
    activate(&mut b.engine, PLAIN, level).unwrap();
    b
}

fn level(db: f64) -> Level {
    outputs()[0].limits.level(db).unwrap()
}
fn gain(db: f64) -> f64 {
    10f64.powf(db / 20.0)
}

/// Serves a constant, which shows every change by itself, and returns its word.
fn constant(b: &Bench, name: &str, seconds: f64, value: i32) -> f64 {
    let x = vec![value; 2 * (seconds * RATE as f64) as usize];
    b.server.ok(&path(name), &flac::encode_samples(&flac::Spec::new(RATE as u32, 24, 2, x.len() / 2), x, flac::Lies::default()).bytes);
    (value as f64) * 256.0
}

/// Less than a ring holds, in steps the target takes: `ms` of the clock.
fn some_time(b: &Bench, ms: u64) {
    b.engine.sender().fake().advance(ms * 1_000_000).unwrap();
}

#[test]
fn a_change_of_level_never_leaves_what_lies_between_the_old_and_the_new() {
    let mut b = bench(|_| {});
    let x = constant(&b, "a", 30.0, 1 << 22);
    b.play(&["a"]);
    b.advance(0.5);
    let mut r = Random(1);
    let mut now = 0.0f64;
    for step in 0..40 {
        let next = -(r.below(600) as f64) / 10.0;
        let from = b.sent(1).len();
        b.engine.set_volume(level(next)).unwrap();
        b.settle();
        b.advance(0.6);
        let got: Vec<f64> = b.sent(1)[from..].iter().step_by(2).map(|w| *w as f64 / x).collect();
        // A level is kept as an f32, some 1e-7 of it.
        let (low, high) = (gain(now.min(next)) - 1e-7, gain(now.max(next)) + 1e-7);
        assert!(got.iter().all(|g| (low..=high).contains(g)), "step {step}: {now} to {next} dB");
        assert!(got.windows(2).all(|w| (w[1] - w[0]) * (next - now) >= -1e-7), "step {step}: it goes one way only");
        assert!((got[got.len() - 1] - gain(next)).abs() < 1e-7, "step {step}");
        now = next;
    }
    b.assert_no_underrun();
}

/// Two curves over the same music would multiply to a sharper one: the second change takes the place of the first, if nobody has heard that yet, and begins where
/// it ends if somebody has.
#[test]
fn two_changes_at_once_are_one_and_two_in_a_row_do_not_overlap() {
    let mut b = bench(|_| {});
    let x = constant(&b, "a", 80.0, 1 << 22);
    b.play(&["a"]);
    b.advance(0.5);
    let course = |b: &mut Bench, between: u64, twice: bool| -> Vec<f64> {
        let from = b.sent(1).len();
        if twice {
            b.engine.set_volume(level(-20.0)).unwrap();
            b.settle();
            some_time(b, between);
        }
        b.engine.pause().unwrap();
        b.settle();
        b.advance(0.6);
        let got = b.sent(1)[from..].iter().step_by(2).map(|w| *w as f64 / x).collect();
        b.engine.set_volume(level(0.0)).unwrap();
        b.engine.resume().unwrap();
        b.settle();
        b.advance(0.6);
        got
    };
    let steepest = |got: &[f64]| got.windows(2).map(|w| w[0] - w[1]).fold(0.0, f64::max);
    let once = course(&mut b, 0, false);
    let silent = |got: &[f64]| got.iter().position(|g| *g == 0.0).unwrap();
    for n in 0..5 {
        let at_once = course(&mut b, 0, true);
        assert!((steepest(&at_once) / steepest(&once) - 1.0).abs() < 1e-3, "{n}: the same way as a pause alone");
        assert_eq!(silent(&at_once), silent(&once), "{n}: and as soon");
        // The target has taken a tenth of a second, and with it the first part of the way.
        let row = course(&mut b, 100, true);
        assert!(row.iter().any(|g| (g - gain(-20.0)).abs() < 1e-6), "{n}: the first one comes to its end");
        assert!(steepest(&row) < 1.05 * steepest(&once), "{n}");
        assert_eq!(row[row.len() - 1], 0.0);
    }
    b.assert_no_underrun();
}

/// Between two changes of a knob that never rests the ring must fill up again: silence in the middle of the music would be the loudest click of all.
#[test]
fn a_knob_that_never_rests_leaves_no_hole_in_the_music() {
    for pause in [false, true] {
        let mut b = bench(|_| {});
        constant(&b, "a", 80.0, 1 << 22);
        b.play(&["a"]);
        b.advance(0.5);
        for n in 0..30 {
            // Faster than the ring can fill, as it is with a slow modulator; and a target that asks three times as often as a real one.
            if pause && n % 3 == 0 {
                if n % 2 == 0 { b.engine.pause() } else { b.engine.resume() }.unwrap();
            }
            for k in 0..150 {
                b.engine.set_volume(level(-((n + k) as f64 % 40.0) - 1.0)).unwrap();
                std::thread::sleep(std::time::Duration::from_micros(200));
            }
            some_time(&b, 100);
        }
        b.assert_no_underrun();
        let got = b.sent(1);
        let from = got.iter().position(|w| *w != 0).unwrap();
        assert!(pause || got[from..].iter().all(|w| *w != 0), "music all the way");
    }
}

#[test]
fn many_changes_at_once_are_never_louder_than_the_loudest_of_them() {
    std::thread::scope(|scope| (2..8).for_each(|seed| drop(scope.spawn(move || many_changes(seed)))));
}

fn many_changes(seed: u64) {
    let mut b = bench(|_| {});
    let x = constant(&b, "a", 15.0, 1 << 22);
    b.engine.set_volume(level(-20.0)).unwrap();
    b.play(&["a"]);
    b.advance(0.5);
    let mut r = Random(seed);
    // While one is on its way the next one comes, and the target asks in between or does not. The loudest of the last 0.6 s is the limit.
    let mut lately = vec![(0usize, -20.0f64)];
    let mut sent = b.sent(1).len();
    for step in 0..250 {
        let next = -20.0 - r.below(400) as f64 / 10.0 + if r.below(20) == 0 { 15.0 } else { 0.0 };
        lately.push((sent, next));
        b.engine.set_volume(level(next)).unwrap();
        match r.below(6) {
            0 => b.engine.pause().unwrap(),
            1 | 2 => b.engine.resume().unwrap(),
            _ => {}
        }
        if r.below(3) > 0 {
            b.settle();
        }
        some_time(&b, r.below(60));
        let all = b.sent(1);
        let at = lately.iter().rposition(|(n, _)| *n + (6 * RATE / 10) * 2 < sent).unwrap_or(0);
        let limit = lately[at..].iter().map(|l| gain(l.1)).fold(0.0, f64::max);
        let loudest = all[sent..].iter().map(|w| (*w as f64 / x).abs()).fold(0.0, f64::max);
        assert!(loudest <= limit + 1e-7, "seed {seed}, step {step}: {loudest} over {limit}");
        sent = all.len();
        if step % 100 == 99 {
            b.engine.seek(id("a"), 1.0).unwrap();
        }
    }
}

/// Commands of every kind at any moment, and nothing above the loudest level. Then a play that is perfect.
#[test]
fn any_commands_and_then_a_perfect_play() {
    std::thread::scope(|scope| [3, 4].into_iter().for_each(|seed| drop(scope.spawn(move || any_commands(seed, 500)))));
}
#[test]
#[ignore = "80 s, for a change of this code"]
fn ten_thousand_commands_and_then_a_perfect_play() {
    std::thread::scope(|scope| [3, 4].into_iter().for_each(|seed| drop(scope.spawn(move || any_commands(seed, 5000)))));
}

fn any_commands(seed: u64, steps: usize) {
    let mut b = bench(|o| o.max_rate_hz = 96_000);
    let names = ["a", "b", "c", "d", "short"];
    for n in &names[..4] {
        b.track(n, 2.0, RATE as u32, 16, 2);
    }
    b.track("short", 0.03, RATE as u32, 16, 2);
    b.engine.set_volume(level(-6.0)).unwrap();
    let mut r = Random(seed);
    for step in 0..steps {
        let name = names[r.below(5) as usize];
        match r.below(24) {
            0 => {
                let mut list = vec![name];
                list.extend(names.iter().filter(|n| **n != name));
                let items = b.items(&list);
                b.engine.set_queue(&items, Some(Start { item_id: id(name), position_s: r.below(20) as f64 / 10.0, play: r.below(5) > 0 })).unwrap();
            }
            1..=3 if b.status().current.is_some() => {
                let _ = b.engine.start(Start { item_id: id(name), position_s: r.below(20) as f64 / 10.0, play: r.below(5) > 0 });
            }
            4..=6 => drop(b.engine.pause()),
            7..=10 => drop(b.engine.resume()),
            11..=14 => {
                if let Some(c) = b.status().current {
                    let _ = b.engine.seek(c, r.below(21) as f64 / 10.0);
                }
            }
            15 if r.below(5) == 0 => b.engine.stop(),
            16 => {
                let filter = ["none", "kaiser"][r.below(2) as usize];
                b.engine.set_dsp(PLAIN, &[(DspKind::Filter1x, id(filter)), (DspKind::FilterHires, id(filter))], Apply::Now).unwrap();
            }
            _ => b.engine.set_volume(level(-6.0 - r.below(500) as f64 / 10.0)).unwrap(),
        }
        some_time(&b, r.below(40));
        if r.below(8) == 0 {
            b.settle();
        }
        let s = b.status();
        assert!(s.last_error.is_none(), "step {step}: {:?}", s.last_error);
    }
    // The filter overshoots a little, the levels stay under -6 dB.
    let sent = b.sent(1);
    let loudest = sent.iter().map(|w| w.unsigned_abs()).max().unwrap() as f64 / 2f64.powi(31);
    assert!(loudest < 0.62 && sent.len() > RATE, "{loudest}");

    b.engine.stop();
    b.engine.set_volume(level(0.0)).unwrap();
    b.engine.set_dsp(PLAIN, &[(DspKind::Filter1x, id("none")), (DspKind::FilterHires, id("none"))], Apply::Now).unwrap();
    b.settle();
    let from = b.sent(1).len();
    b.play(&["a", "b", "c"]);
    b.play_out();
    let want: Vec<i32> = ["a", "b", "c"].iter().flat_map(|n| on_the_wire(&b.make(n, 2.0, RATE as u32, 16, 2).samples, 16, 2)).collect();
    assert_same(&b.sent(1)[from..], &want);
}

/// Where a run of frames that is `want` from its frame `at` begins in `got`, both interleaved.
fn find(got: &[i32], want: &[i32], at: usize) -> usize {
    let probe = &want[2 * at..2 * at + 200];
    got.windows(200).step_by(2).position(|w| w == probe).unwrap_or_else(|| panic!("frame {at} of the music never comes"))
}

#[test]
fn behind_every_change_the_music_is_what_it_was_and_soon() {
    let mut b = bench(|_| {});
    let x = on_the_wire(&b.track("a", 20.0, RATE as u32, 16, 2), 16, 2);
    let y = on_the_wire(&b.track("b", 20.0, RATE as u32, 16, 2), 16, 2);
    b.play(&["a", "b"]);
    b.advance(1.0);
    // How many frames were not the music's own, and how long after the command it was again.
    let soon = |b: &Bench, from: usize, want: &[i32], place: usize| {
        let got = b.sent(1);
        let at = find(&got[from..], want, place);
        assert_same(&got[from + 2 * at..], &want[2 * place..2 * place + got.len() - from - 2 * at]);
        at
    };

    // Pause: the place holds where the silence begins, and the music goes on from there.
    let from = b.sent(1).len();
    b.engine.pause().unwrap();
    b.settle();
    b.advance(1.0);
    let held = (b.status().position_s * RATE as f64).round() as usize;
    let got = b.sent(1);
    let quiet = got.iter().rposition(|w| *w != 0).unwrap() / 2 + 1 - from / 2;
    assert!(quiet <= RATE / 10, "turned down after {quiet} frames");
    assert!(held.abs_diff(from / 2 + quiet) <= 3, "held at {held}, silent from {}", from / 2 + quiet);
    let from = got.len();
    b.engine.resume().unwrap();
    b.settle();
    b.advance(1.0);
    let after = soon(&b, from, &x, held + RATE / 10);
    assert!((RATE / 10..RATE / 10 + 100).contains(&after), "{after}");

    // A seek: exactly there, 0.1 s behind the command.
    let from = b.sent(1).len();
    b.engine.seek(id("a"), 7.0).unwrap();
    b.settle();
    b.advance(1.0);
    let after = soon(&b, from, &x, 7 * RATE + RATE / 10);
    assert!((RATE / 10..RATE / 10 + 100).contains(&after), "{after}");

    // Back to the beginning: every sample of it, once the other music is gone.
    let from = b.sent(1).len();
    b.engine.seek(id("a"), 0.0).unwrap();
    b.settle();
    b.advance(1.0);
    let after = soon(&b, from, &x, 0);
    assert!(after <= RATE / 10, "{after}");

    // The next track, in the stream that runs, from its first sample.
    let from = b.sent(1).len();
    b.engine.start(start("b")).unwrap();
    b.settle();
    assert_eq!((b.status().state, b.status().play_serial), (State::Playing, 2));
    b.advance(1.0);
    let after = soon(&b, from, &y, 0);
    assert!(after <= RATE / 4, "{after}");
    assert_eq!(b.status().current, Some(id("b")));
    assert_eq!(b.opened_streams(), 1);

    // The same level again: nothing is touched. Another one and back: untouched once more.
    let place = b.sent(1).len();
    b.engine.set_volume(level(0.0)).unwrap();
    b.settle();
    b.advance(0.5);
    let y_at = |n: usize| (place - from) / 2 - after + n;
    assert_same(&b.sent(1)[place..], &y[2 * y_at(0)..2 * y_at(0) + b.sent(1).len() - place]);
    b.engine.set_volume(level(-30.0)).unwrap();
    b.settle();
    b.advance(0.5);
    let from = b.sent(1).len();
    b.engine.set_volume(level(0.0)).unwrap();
    b.settle();
    b.advance(0.5);
    let frame = (from - place) / 2;
    assert_same(&b.sent(1)[from + RATE / 5..], &y[2 * y_at(frame) + RATE / 5..2 * y_at(frame) + b.sent(1).len() - from]);
    b.assert_no_underrun();
}

#[test]
fn a_stop_is_the_end_of_the_stream_and_soon() {
    let mut b = bench(|_| {});
    let x = constant(&b, "a", 5.0, 1 << 22);
    b.play(&["a"]);
    b.advance(1.0);
    let from = b.sent(1).len();
    b.while_it_asks(|e| e.stop());
    assert_eq!(b.status().state, State::Stopped);
    let got: Vec<f64> = b.sent(1)[from..].iter().step_by(2).map(|w| *w as f64 / x).collect();
    assert!(got.len() < RATE / 3, "{} frames after the stop", got.len());
    assert!(got.windows(2).all(|w| w[1] <= w[0]) && got[got.len() - 1] == 0.0);
    let steepest = got.windows(2).map(|w| w[0] - w[1]).fold(0.0, f64::max);
    assert!(steepest < 1.0 / (0.03 * RATE as f64), "{steepest}");
    // With a target that asks for nothing, a stop does not wait long.
    b.play(&["a"]);
    let began = std::time::Instant::now();
    b.engine.stop();
    assert!(began.elapsed().as_millis() < 1000, "{:?}", began.elapsed());
    // In a pause there is nothing to wait for.
    b.play(&["a"]);
    b.engine.pause().unwrap();
    b.settle();
    b.advance(1.0);
    let began = std::time::Instant::now();
    b.engine.stop();
    assert!(began.elapsed().as_millis() < 100, "{:?}", began.elapsed());
}

#[test]
fn the_next_track_does_not_wait_for_a_slow_server_with_music() {
    let mut b = bench(|_| {});
    b.track("a", 20.0, RATE as u32, 16, 2);
    let f = b.make("b", 3.0, RATE as u32, 16, 2);
    let gate = Gate::new();
    b.server.route(&path("b"), Reply::After { body: arc(&f.bytes), gate: gate.clone() });
    let items = b.items(&["a", "b"]);
    b.engine.set_queue(&items, Some(start("a"))).unwrap();
    // The old music goes on for a moment, then it is turned down; the stream stays.
    let step = |b: &Bench, n: usize| {
        for _ in 0..n {
            some_time(b, 20);
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    };
    while b.status().position_s < 1.0 {
        step(&b, 1);
    }
    b.engine.start(start("b")).unwrap();
    step(&b, 100);
    assert_eq!(b.status().state, State::Loading);
    let got = b.sent(1);
    assert!(got[got.len() - RATE..].iter().all(|w| *w == 0), "silence while it loads");
    gate.open();
    b.until(|s| s.state == State::Playing);
    b.play_out();
    let (got, y) = (b.sent(1), on_the_wire(&f.samples, 16, 2));
    assert_same(&got[got.len() - y.len()..], &y);
    assert_eq!((b.opened_streams(), b.status().last_error), (1, None));
}

#[test]
fn a_track_that_does_not_load_ends_the_play_and_says_so() {
    let mut b = bench(|_| {});
    b.track("a", 5.0, RATE as u32, 16, 2);
    b.server.route(&path("gone"), Reply::Status(404));
    b.play(&["a", "gone"]);
    b.advance(1.0);
    b.while_it_asks(|e| {
        e.start(start("gone")).unwrap();
        while e.status().state != State::Stopped {
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
    });
    assert_eq!(b.status().last_error.unwrap().code, PlayErrorCode::FetchFailed);
    // And the next one plays from its first sample to its last.
    let from = b.sent(1).len();
    let x = on_the_wire(&b.make("a", 5.0, RATE as u32, 16, 2).samples, 16, 2);
    b.play(&["a"]);
    b.play_out();
    assert_same(&b.sent(1)[from..], &x);
}

#[test]
fn another_rate_is_another_stream_and_the_old_one_ends_softly() {
    let mut b = bench(|_| {});
    constant(&b, "a", 5.0, 1 << 22);
    let y = on_the_wire(&b.track("b", 1.0, 48_000, 24, 2), 24, 2);
    b.play(&["a", "b"]);
    b.advance(1.0);
    let from = b.sent(1).len();
    b.while_it_asks(|e| {
        e.start(start("b")).unwrap();
        while e.status().state != State::Playing {
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
    });
    b.play_out();
    let got = b.sent(1);
    let end = got.len() - y.len();
    assert_same(&got[end..], &y);
    assert!(got[from..end].windows(3).step_by(2).all(|w| (0..1 << 26).contains(&(w[0] - w[2]))), "down, without a step");
    assert_eq!(got[end - 1], 0);
    assert_eq!(b.opened_streams(), 2);
}

#[test]
fn the_same_commands_give_the_same_output() {
    let run = || {
        let mut b = bench(|o| (o.filter, o.filter_hires, o.dither, o.bits) = ("kaiser".into(), "kaiser".into(), "tpdf".into(), 24));
        b.track("a", 5.0, RATE as u32, 16, 2);
        b.play(&["a"]);
        b.advance(0.6);
        b.engine.set_volume(level(-10.0)).unwrap();
        b.settle();
        b.advance(0.3);
        b.engine.seek(id("a"), 3.0).unwrap();
        b.settle();
        b.advance(0.3);
        b.engine.pause().unwrap();
        b.settle();
        b.advance(0.3);
        b.engine.resume().unwrap();
        b.settle();
        b.advance(0.5);
        b.sent(1)
    };
    assert!(run() == run());
}

/// Music far over full scale once it is filtered, a limiter, and any command at any moment. The limit lies at half of full scale: so a sample over it is seen,
/// and not only cut off.
#[test]
fn hot_music_never_passes_a_limiter_for_each_channel_whatever_is_pressed() {
    hot_music(&["limiter", "half"], 5);
}
#[test]
fn hot_music_never_passes_a_limiter_for_both_channels_whatever_is_pressed() {
    hot_music(&["limiter-at-half"], 6);
}

fn hot_music(processes: &[&str], seed: u64) {
    let mut b = bench(|o| {
        (o.filter, o.filter_hires, o.dither, o.max_rate_hz) = ("kaiser".into(), "kaiser".into(), "tpdf".into(), 96_000);
        o.processes = processes.iter().map(|p| p.to_string()).collect();
    });
    b.engine.set_soft_edges(PLAIN, true);
    // Full scale all the time, a new sign at random: between the samples it goes up to twice that. One is mono, and in one a channel is silent.
    let mut r = Random(seed);
    for (name, channels, silent) in [("a", 2, false), ("b", 1, false), ("c", 2, true)] {
        let mut x: Vec<i32> = (0..3 * RATE * channels).map(|_| if r.below(2) == 0 { 8_388_607 } else { -8_388_608 }).collect();
        if silent {
            x.iter_mut().skip(1).step_by(2).for_each(|x| *x = 0);
        }
        b.server.ok(&path(name), &flac::encode_samples(&flac::Spec::new(RATE as u32, 24, channels as u32, 3 * RATE), x, flac::Lies::default()).bytes);
    }
    b.play(&["a", "b", "c"]);
    for step in 0..300 {
        let name = ["a", "b", "c"][r.below(3) as usize];
        match r.below(12) {
            0 | 1 => b.engine.start(Start { item_id: id(name), position_s: r.below(28) as f64 / 10.0, play: true }).unwrap(),
            2 | 3 => {
                if let Some(c) = b.status().current {
                    let _ = b.engine.seek(c, r.below(28) as f64 / 10.0);
                }
            }
            4 => drop(b.engine.pause()),
            5..=7 => drop(b.engine.resume()),
            8 => {
                let filter = ["none", "kaiser"][r.below(2) as usize];
                b.engine.set_dsp(PLAIN, &[(DspKind::Filter1x, id(filter))], Apply::Now).unwrap();
            }
            _ => b.engine.set_volume(level(-(r.below(4) as f64))).unwrap(),
        }
        some_time(&b, r.below(60));
        if r.below(6) == 0 {
            b.settle();
        }
        assert!(b.status().last_error.is_none(), "step {step}: {:?}", b.status().last_error);
    }
    let sent = b.sent(1);
    let loudest = sent.iter().map(|w| w.unsigned_abs()).max().unwrap() as f64 / 2f64.powi(30);
    // The dither may add a step of 32 bits.
    assert!(loudest < 1.0 + 1e-8, "{loudest}");
    assert!(loudest > 0.98 && sent.len() > 5 * RATE, "it was loud enough to tell: {loudest}, {}", sent.len());
}

/// A part that gives a value that is no number, also while a change is made: the play ends, and nothing of it is heard.
#[test]
fn a_broken_part_during_a_change_ends_the_play_quietly() {
    for bad in ["spoils-nan", "spoils-infinite", "spoils-huge"] {
        for wait in [0, 7, 90, 160, 230] {
            let mut b = bench(|o| o.processes = vec![bad.into()]);
            let x = constant(&b, "a", 20.0, 1 << 22);
            b.engine.set_volume(level(-20.0)).unwrap();
            b.play(&["a"]);
            some_time(&b, wait);
            for n in 0..200 {
                let _ = b.engine.set_volume(level(-20.0 - (n % 7) as f64));
                some_time(&b, 11);
                std::thread::sleep(std::time::Duration::from_millis(1));
                if b.status().state == State::Stopped {
                    break;
                }
            }
            assert_eq!(b.status().state, State::Stopped, "{bad}, {wait} ms");
            assert_eq!(b.status().last_error.unwrap().code, PlayErrorCode::DspFailed, "{bad}, {wait} ms");
            let loudest = b.sent(1).iter().map(|w| *w as f64 / x).fold(0.0, |m: f64, g| m.max(g.abs()));
            assert!(loudest <= gain(-20.0) + 1e-7, "{bad}, {wait} ms: {loudest}");
        }
    }
}

/// 44.1 kHz with the door as its process, changes in the buffer, at 0 dB.
fn bench_with_door() -> (Bench, Door) {
    let (mut list, door) = (outputs(), Door::default());
    list[0].processes = vec!["door".into()];
    let mut b = Bench::with_parts(list, 400, |r| door.add_to(r));
    b.engine.set_changes(PLAIN, Changes::InBuffer);
    activate(&mut b.engine, PLAIN, level(0.0)).unwrap();
    (b, door)
}

/// A part breaks while a change is made: the play ends, and nothing of that change is in the way of the next one.
#[test]
fn a_change_that_broke_off_leaves_nothing_to_the_next_play() {
    let mut broke = 0;
    for blocks in 0..16 {
        let (mut b, door) = bench_with_door();
        let x = constant(&b, "a", 10.0, 1 << 22);
        b.play(&["a"]);
        b.advance(0.5);
        door.break_after(blocks);
        b.engine.set_volume(level(-20.0)).unwrap();
        b.settle();
        door.open();
        if b.status().state != State::Stopped {
            break;
        }
        broke += 1;
        assert_eq!(b.status().last_error.unwrap().code, PlayErrorCode::DspFailed);
        b.engine.set_volume(level(0.0)).unwrap();
        b.play(&["a"]);
        b.advance(0.5);
        assert_eq!(*b.sent(1).last().unwrap() as f64, x, "broken after {blocks} blocks");
        b.assert_no_underrun();
    }
    assert!(broke > 3, "{broke}");
}

/// A seek that has to wait while the worker is at the last block of the track, with the ring nearly empty: it is still meant for that track.
#[test]
fn a_seek_that_waits_does_not_go_into_the_next_track() {
    let mut seeks = 0;
    for ticks in 0..16 {
        let (mut b, door) = bench_with_door();
        let x = constant(&b, "a", 1.5, 1 << 22);
        constant(&b, "b", 3.0, 1 << 21);
        b.play(&["a", "b"]);
        b.advance(0.5);
        for _ in 0..ticks {
            some_time(&b, 10);
            b.settle();
        }
        door.shut();
        some_time(&b, 300);
        let accepted = b.engine.seek(id("a"), 0.1).is_ok() && b.status().state == State::Playing;
        door.open();
        b.settle();
        if accepted {
            seeks += 1;
            b.advance(0.3);
            assert_eq!(*b.sent(1).last().unwrap() as f64, x, "{ticks}: {:?}", b.status());
        }
    }
    assert!(seeks > 5, "{seeks} of 16 reached the worker in time");
}

/// The same when the next track did not fit into memory beside this one: the loader has gone on to it, and nothing of it is here yet.
#[test]
fn a_seek_that_waits_is_not_lost_when_the_next_track_was_put_off() {
    for ticks in 0..16 {
        let (mut list, door) = (outputs(), Door::default());
        list[0].processes = vec!["door".into()];
        let mut b = Bench::with_config(list, 400, FakeOptions::manual(), |c| {
            c.loader.ram_budget_bytes = 12 << 20;
            door.add_to(&mut c.registry);
        });
        b.engine.set_changes(PLAIN, Changes::InBuffer);
        activate(&mut b.engine, PLAIN, level(0.0)).unwrap();
        // 7 MB each.
        let x = constant(&b, "a", 20.0, 1 << 22);
        constant(&b, "b", 20.0, 1 << 21);
        let items = b.items(&["a", "b"]);
        b.engine.set_queue(&items, Some(Start { position_s: 18.5, ..start("a") })).unwrap();
        b.settle();
        b.advance(0.5);
        for _ in 0..ticks {
            some_time(&b, 10);
            b.settle();
        }
        door.shut();
        some_time(&b, 300);
        b.engine.seek(id("a"), 1.0).unwrap();
        door.open();
        b.settle();
        b.advance(0.6);
        let s = b.status();
        assert!(s.current == Some(id("a")) && (1.0..2.0).contains(&s.position_s), "{ticks}: {s:?}");
        assert_eq!(*b.sent(1).last().unwrap() as f64, x, "{ticks}");
    }
}

/// A seek waits, what is made meanwhile goes on into the next track, and then the listener chooses another row: that counts, not the seek before it.
#[test]
fn a_row_chosen_after_a_seek_that_waits_is_the_one_that_plays() {
    for (ticks, blocks) in (7..13).flat_map(|t| (0..8).map(move |n| (t, n))) {
        let (mut b, door) = bench_with_door();
        constant(&b, "a", 1.5, 1 << 22);
        constant(&b, "b", 3.0, 1 << 21);
        let x = vec![1 << 20; 2 * 3 * RATE];
        let c = flac::encode_samples(&flac::Spec::new(RATE as u32, 24, 2, x.len() / 2), x, flac::Lies::default()).bytes;
        let gate = Gate::new();
        b.server.route(&path("c"), Reply::Stall { body: arc(&c), send: 0, gate: gate.clone() });
        b.play(&["a", "b"]);
        b.advance(0.5);
        for _ in 0..ticks {
            some_time(&b, 10);
            b.settle();
        }
        door.shut();
        some_time(&b, 300);
        b.engine.seek(id("a"), 0.1).unwrap();
        door.shut_after(blocks);
        let began = std::time::Instant::now();
        while !door.has_somebody() && began.elapsed().as_millis() < 20 {
            std::thread::sleep(std::time::Duration::from_micros(50));
        }
        let items = b.items(&["a", "b", "c"]);
        b.engine.set_queue(&items, Some(start("c"))).unwrap();
        door.open();
        std::thread::sleep(std::time::Duration::from_millis(20));
        gate.open();
        b.settle();
        b.advance(0.6);
        assert_eq!(b.status().current, Some(id("c")), "{ticks} ticks, {blocks} blocks");
        assert_eq!(*b.sent(1).last().unwrap(), 1 << 28, "{ticks} ticks, {blocks} blocks");
    }
}

/// A seek close to the end takes some of the next track with it. If the target is faster than that, it is made once more, and is still meant for this track.
#[test]
fn a_seek_to_the_end_that_comes_too_late_does_not_go_into_the_next_track() {
    let (mut b, door) = bench_with_door();
    constant(&b, "a", 3.0, 1 << 22);
    let y = constant(&b, "b", 3.0, 1 << 21);
    b.play(&["a", "b"]);
    b.advance(0.5);
    door.shut();
    b.engine.seek(id("a"), 2.97).unwrap();
    door.wait_for_somebody();
    some_time(&b, 150);
    door.open();
    b.settle();
    b.advance(1.0);
    // The last 30 ms of "a", and then "b" from its beginning.
    let (s, heard) = (b.status(), b.sent(1));
    assert!(s.current == Some(id("b")) && (0.5..1.2).contains(&s.position_s), "{s:?}");
    assert_eq!(*heard.last().unwrap() as f64, y);
}

/// The row that is chosen does not fit beside the one that is heard, but alone it does.
#[test]
fn a_row_that_needs_the_memory_of_the_one_heard_gets_it() {
    let target = FakeOptions::manual();
    let mut b = Bench::with_config(outputs(), 400, target, |c| c.loader.ram_budget_bytes = 12 << 20);
    b.engine.set_changes(PLAIN, Changes::InBuffer);
    activate(&mut b.engine, PLAIN, level(0.0)).unwrap();
    // 7 MB each.
    constant(&b, "a", 20.0, 1 << 22);
    let x = constant(&b, "b", 20.0, 1 << 21);
    b.play(&["a", "b"]);
    b.advance(0.5);
    let items = b.items(&["a", "b"]);
    b.engine.set_queue(&items, Some(start("b"))).unwrap();
    b.until(|s| s.state != State::Loading);
    b.advance(0.5);
    let s = b.status();
    assert!(s.state == State::Playing && s.last_error.is_none(), "{s:?}");
    assert_eq!(*b.sent(1).last().unwrap() as f64, x);
}

/// A shaper that adds a constant to the music, which has to come and go slowly: chosen in the middle of the music it takes over in the same stream, and the
/// changes behind it are made behind the buffer. The next play with another one has them in the buffer again.
#[test]
fn a_shaper_with_a_constant_has_its_changes_behind_the_buffer() {
    let mut b = bench(|o| (o.bits, o.dither) = (16, "tpdf".into()));
    let x: Vec<i32> = (0..2 * 6 * RATE).map(|n| if n / 2 % 2 == 0 { 100_000 } else { -100_000 }).collect();
    b.server.ok(&path("a"), &flac::encode_samples(&flac::Spec::new(RATE as u32, 24, 2, x.len() / 2), x, flac::Lies::default()).bytes);
    let pick = |b: &mut Bench, name: &str| {
        b.engine.set_dsp(PLAIN, &[(DspKind::Shaper, id(name))], Apply::Now).unwrap();
        b.settle();
        b.advance(0.8);
    };
    b.play(&["a"]);
    b.advance(0.5);
    for db in [-6.0, -3.0] {
        b.engine.set_volume(level(db)).unwrap();
        b.settle();
        // Taken up while the change before it is still under way.
        pick(&mut b, if db == -6.0 { "ladder-quiet" } else { "ladder-lifted" });
    }
    b.engine.set_volume(level(-9.0)).unwrap();
    b.settle();
    b.advance(0.8);
    pick(&mut b, "tpdf");
    b.play_out();
    b.assert_no_underrun();
    assert_eq!(b.opened_streams(), 1);
    // Means of 5 ms: 0 or 41 steps, and the way between them takes 50 ms.
    let left: Vec<f64> = b.sent(1).iter().step_by(2).map(|w| (w >> 16) as f64).collect();
    let means: Vec<f64> = left.chunks_exact(220).map(|c| c.iter().sum::<f64>() / 220.0).collect();
    assert!(means.iter().filter(|m| (*m - 41.0).abs() < 2.0).count() > 80, "{means:.0?}");
    let jump = means.windows(2).map(|m| (m[1] - m[0]).abs()).fold(0.0, f64::max);
    assert!(jump < 8.0, "a jump of {jump:.1} steps");

    b.play(&["a"]);
    b.advance(0.5);
    let from = b.sent(1).len();
    b.engine.set_volume(level(-46.0)).unwrap();
    b.settle();
    b.advance(0.3);
    let last = &b.sent(1)[from..];
    assert!(last[last.len() - 2000..].iter().all(|w| w.unsigned_abs() < 8 << 16), "down after 0.3 s");
}

/// A piece of a tone that begins and ends anywhere, for tracks that are cut hard.
fn cut_tone(b: &Bench, name: &str, from: usize, frames: usize) -> Vec<i32> {
    let x: Vec<i32> = (from..from + frames).flat_map(|n| [100.0f64, 333.0].map(|hz| (4e6 * (std::f64::consts::TAU * hz * n as f64 / RATE as f64 + 1.0).sin()).round() as i32)).collect();
    b.server.ok(&path(name), &flac::encode_samples(&flac::Spec::new(RATE as u32, 24, 2, frames), x.clone(), flac::Lies::default()).bytes);
    on_the_wire(&x, 24, 2)
}

/// The largest change of slope from one frame to the next, against that of the tones themselves.
fn bend(x: &[i32]) -> f64 {
    let y: Vec<f64> = x.iter().step_by(2).map(|w| *w as f64).collect();
    y.windows(3).map(|w| (w[2] - 2.0 * w[1] + w[0]).abs()).fold(0.0, f64::max) / (4e6 * 256.0 * (std::f64::consts::TAU * 100.0 / RATE as f64).powi(2))
}

#[test]
fn a_play_that_is_cut_hard_gets_a_way_through_the_silence_and_keeps_every_sample() {
    for changes in Changes::ALL {
        let mut b = bench(|_| {});
        b.engine.set_changes(PLAIN, changes);
        b.engine.set_soft_edges(PLAIN, true);
        // An album that runs through, cut in the middle of the tone.
        let (x, y) = (cut_tone(&b, "a", 0, 20_000), cut_tone(&b, "b", 20_000, 30_000));
        b.play(&["a", "b"]);
        b.play_out();
        let (got, lead) = (b.sent(1), 2 * 3528);
        assert_eq!(got.len(), lead + x.len() + y.len() + lead, "{changes:?}");
        assert_same(&got[lead..got.len() - lead], &[x, y].concat());
        let padded = [&[0; 4][..], &got, &[0; 4]].concat();
        assert!(bend(&padded) < 1.3, "{changes:?}: {}", bend(&padded));
        assert!(bend(&[&[0; 4][..], &got[lead..]].concat()) > 100.0, "without the way it is a click");

        // What begins and ends by itself is as long as it is.
        let f = b.make("c", 1.0, RATE as u32, 24, 2);
        let mut soft = f.samples.clone();
        let n = soft.len() / 2;
        soft.iter_mut().enumerate().for_each(|(i, x)| *x = (*x as f64 * ((i / 2).min(n - 1 - i / 2) as f64 / 500.0).min(1.0)) as i32);
        b.server.ok(&path("c"), &flac::encode_samples(&flac::Spec::new(RATE as u32, 24, 2, n), soft.clone(), flac::Lies::default()).bytes);
        b.play(&["c"]);
        b.play_out();
        assert_same(&b.sent(1)[got.len()..], &on_the_wire(&soft, 24, 2));
    }
}

#[test]
fn next_and_back_to_the_beginning_go_under_the_music_that_was_there() {
    let mut b = bench(|_| {});
    b.engine.set_soft_edges(PLAIN, true);
    let x = cut_tone(&b, "a", 12_345, 400_000);
    let y = cut_tone(&b, "b", 54_321, 400_000);
    b.play(&["a", "b"]);
    b.advance(1.0);
    for (name, want) in [("a", &x), ("b", &y), ("a", &x)] {
        let from = b.sent(1).len();
        b.engine.start(start(name)).unwrap();
        b.settle();
        b.advance(1.0);
        let got = b.sent(1);
        let at = find(&got[from..], want, 0);
        assert!(at <= RATE / 5, "{name}: {at}");
        assert_same(&got[from + 2 * at..], &want[..got.len() - from - 2 * at]);
        assert!(bend(&got[from - 8..]) < 1.6, "{name}: {}", bend(&got[from - 8..]));
    }
    // A change while the way in is under way, and commands in a row.
    let mut r = Random(9);
    for step in 0..150 {
        let from = b.sent(1).len();
        match r.below(6) {
            0 | 1 => b.engine.start(start(["a", "b"][r.below(2) as usize])).unwrap(),
            2 => b.engine.pause().unwrap(),
            3 => b.engine.resume().unwrap(),
            _ => b.engine.set_volume(level(-(r.below(20) as f64))).unwrap(),
        }
        b.settle();
        some_time(&b, 10 + r.below(150));
        let got = b.sent(1);
        assert!(bend(&got[from.max(8) - 8..]) < 2.2, "step {step}: {}", bend(&got[from.max(8) - 8..]));
        assert!(got[from..].iter().all(|w| w.unsigned_abs() <= 4_000_100 * 256), "step {step}");
    }
}

/// Another output rate "now", in the middle of a song: the stream that runs ends softly, and the next one begins so, at the same place.
#[test]
fn another_output_rate_in_the_middle_of_a_song_is_two_soft_ends() {
    let mut b = bench(|o| (o.filter, o.filter_hires, o.max_rate_hz) = ("kaiser".into(), "kaiser".into(), 176_400));
    let x = constant(&b, "a", 10.0, 1 << 22);
    b.play(&["a"]);
    b.advance(1.0);
    let from = b.sent(1).len();
    let before = b.status().position_s;
    b.while_it_asks(|e| {
        e.set_dsp(PLAIN, &[(DspKind::Format, id("pcm96"))], Apply::Now).unwrap();
        while e.status().output_rate_hz != Some(88_200) || e.status().state != State::Playing {
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
    });
    b.advance(1.0);
    assert_eq!(b.opened_streams(), 2);
    let got: Vec<f64> = b.sent(1)[from..].iter().step_by(2).map(|w| *w as f64 / x).collect();
    let steepest = got.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f64::max);
    // The curve is 2.217 times as steep in its middle as a line; 80 ms, at the lower rate.
    assert!(steepest < 2.22 / (0.08 * 88_200.0), "{steepest}");
    assert!(got.contains(&0.0) && (got[got.len() - 1] - 1.0).abs() < 1e-6);
    let place = b.status().position_s - before;
    assert!((0.9..1.9).contains(&place), "{place}");
}
