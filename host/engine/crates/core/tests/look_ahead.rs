// SPDX-License-Identifier: MIT
//! `rebuild-peaks` listens 1.7 s ahead, longer than any other process and than the engine's buffer. Music it has nothing to do for still goes out
//! sample for sample: over the border of two tracks, at a change of rate, after a seek and a pause, and to the very end.
mod support;

use engine_control::engine::*;
use engine_core::OutputConfig;
use support::*;

fn bench() -> Bench {
    let mut list = outputs();
    list[0].source_processes = vec!["rebuild-peaks".into()];
    let mut b = Bench::new(list);
    b.activate(PLAIN);
    b
}

#[test]
fn a_long_look_ahead_loses_nothing() {
    let mut b = bench();
    // the second is shorter than the look ahead
    let tracks = [("a", 3.0, 44_100), ("b", 0.7, 44_100), ("c", 2.5, 96_000), ("d", 2.0, 44_100)];
    let mut want = Vec::new();
    for (name, seconds, rate) in tracks {
        want.extend(on_the_wire(&b.track(name, seconds, rate, 16, 2), 16, 2));
    }
    b.play(&tracks.map(|t| t.0));
    b.play_out();
    let calls = b.calls().iter().filter(|c| c.starts_with("start")).count();
    assert_eq!((calls, b.status().last_error.clone()), (3, None));
    assert_same(&b.sent(1), &want);
    b.assert_no_underrun();
}

#[test]
fn a_seek_and_a_pause_with_a_long_look_ahead() {
    let mut b = bench();
    let want = on_the_wire(&b.track("a", 6.0, 44_100, 16, 2), 16, 2);
    b.play(&["a"]);
    b.advance(0.3);
    b.engine.seek(id("a"), 3.5).unwrap();
    b.settle();
    b.advance(0.2);
    b.engine.pause().unwrap();
    b.advance(0.5);
    b.engine.resume().unwrap();
    b.play_out();
    let got = b.sent(1);
    let tail = 2 * 44_100;
    assert_same(&got[got.len() - tail..], &want[want.len() - tail..]);
    b.assert_no_underrun();
}

/// What such a process still holds at the end of the music comes out a block at a time, so that the ring is filled in between: in front of another
/// stream, of music of another rate in the same stream, of nothing, and where the next track is late or another one than was known.
#[test]
fn the_end_comes_out_in_pieces() {
    for one_rate in [false, true] {
        let mut list = outputs();
        list[0].source_processes = vec!["patient".into()];
        if one_rate {
            (list[0].filter, list[0].filter_hires) = ("between".into(), "between".into());
            (list[0].max_rate_hz, list[0].rate) = (192_000, Some("all-48k".into()));
        }
        let mut b = Bench::new(list);
        b.activate(PLAIN);
        let tracks = [("a", 2.5, 44_100), ("b", 0.7, 48_000), ("c", 2.0, 96_000), ("d", 1.0, 96_000)];
        let mut want = Vec::new();
        for (name, seconds, rate) in tracks {
            want.extend(on_the_wire(&b.track(name, seconds, rate, 16, 2), 16, 2));
        }
        b.play(&tracks.map(|t| t.0));
        b.play_out();
        assert_eq!(b.status().last_error, None);
        b.assert_no_underrun();
        assert_eq!(b.engine.waits(), 0);
        let starts = b.calls().iter().filter(|c| c.starts_with("start")).count();
        if one_rate {
            assert_eq!((starts, b.sent(1).len()), (1, 2 * (2.5 * 192e3 + 0.7 * 192e3 + 3.0 * 192e3) as usize));
        } else {
            assert_eq!(starts, 3);
            assert_same(&b.sent(1), &want);
        }
    }
}

#[test]
fn another_next_track_while_the_end_comes_out() {
    let mut list = outputs();
    list[0].source_processes = vec!["patient".into()];
    let mut b = Bench::new(list);
    b.activate(PLAIN);
    let mut want = on_the_wire(&b.track("a", 2.5, 44_100, 16, 2), 16, 2);
    b.track("b", 1.0, 96_000, 16, 2);
    want.extend(on_the_wire(&b.track("c", 1.0, 44_100, 16, 2), 16, 2));
    b.play(&["a", "b"]);
    // All of the first is read, and its last 1.7 s are on their way out.
    b.advance(1.2);
    let items = b.items(&["a", "c"]);
    b.engine.set_queue(&items, None).unwrap();
    b.settle();
    b.play_out();
    assert_eq!(b.status().last_error, None);
    b.assert_no_underrun();
    assert_same(&b.sent(1), &want);
}

fn patient(change: impl FnOnce(&mut OutputConfig)) -> Bench {
    let mut list = outputs();
    list[0].source_processes = vec!["patient".into()];
    change(&mut list[0]);
    let mut b = Bench::new(list);
    b.activate(PLAIN);
    b
}

/// All of the track is read long before it has been heard: then a seek back still goes on in this track, and to its end.
#[test]
fn a_seek_back_when_all_of_the_track_is_read() {
    for at in [0.7, 1.2, 1.85] {
        for next in [None, Some(44_100), Some(96_000)] {
            let mut b = patient(|_| {});
            let a = b.track("a", 2.5, 44_100, 16, 2);
            let mut names = vec!["a"];
            let mut want = on_the_wire(&a, 16, 2);
            if let Some(rate) = next {
                want.extend(on_the_wire(&b.track("b", 1.0, rate, 16, 2), 16, 2));
                names.push("b");
            }
            b.play(&names);
            b.advance(at);
            b.engine.seek(id("a"), 0.5).unwrap();
            b.settle();
            assert_eq!(b.status().current, Some(id("a")), "{at} {next:?}");
            b.play_out();
            assert_eq!(b.status().last_error, None);
            b.assert_no_underrun();
            // From the turning up behind the seek on, every sample.
            let (got, skipped) = (b.sent(1), 2 * 44_100 * 6 / 10);
            assert!(got.len() > want.len() - skipped, "{at} {next:?}: {} words", got.len());
            assert_same(&got[got.len() - (want.len() - skipped)..], &want[skipped..]);
        }
    }
}

/// Another filter or dither for the next track is no other music: the source goes on without a gap, and nothing is lost at the end.
#[test]
fn another_choice_for_the_next_track_of_the_same_rate() {
    let run = |change: bool| {
        let mut b = patient(|o| (o.filter, o.max_rate_hz) = ("between".into(), 88_200));
        b.track("a", 2.5, 44_100, 16, 2);
        b.track("b", 2.5, 44_100, 16, 2);
        let items = b.items(&["a", "b"]);
        if change {
            // For the track behind the one that plays.
            b.engine.set_queue(&items[..1], Some(start("a"))).unwrap();
            b.settle();
            b.engine.set_dsp(PLAIN, &[(DspKind::Filter1x, id("between-slow"))], Apply::NextTrack).unwrap();
            b.engine.set_queue(&items, None).unwrap();
        } else {
            b.engine.set_queue(&items, Some(start("a"))).unwrap();
        }
        while b.status().state != State::Stopped {
            b.tick();
            std::thread::sleep(std::time::Duration::from_millis(3)); // the filter is made in its own time
        }
        assert_eq!(b.status().last_error, None);
        assert_eq!(b.opened_streams(), 1);
        b.sent(1)
    };
    let (want, got) = (run(false), run(true));
    assert_eq!((want.len(), got.len()), (2 * 5 * 88_200, 2 * 5 * 88_200));
    let off = want.iter().zip(&got).filter(|(a, b)| a.abs_diff(**b) > 2).count();
    assert!(off <= 8, "{off} words differ");
}

/// The same when the end of the first track had begun already, for a next one of another rate.
#[test]
fn another_choice_and_another_next_track_while_the_end_comes_out() {
    let mut b = patient(|o| (o.filter, o.filter_hires, o.max_rate_hz) = ("between".into(), "between".into(), 88_200));
    let mut want = Vec::new();
    for (name, seconds, rate) in [("a", 2.5, 44_100), ("b", 1.0, 88_200), ("c", 2.5, 44_100)] {
        let x = on_the_wire(&b.track(name, seconds, rate, 16, 2), 16, 2);
        if rate == 44_100 {
            want.push(x);
        }
    }
    b.play(&["a", "b"]);
    b.advance(0.3);
    b.engine.set_dsp(PLAIN, &[(DspKind::Filter1x, id("between-slow"))], Apply::NextTrack).unwrap();
    let items = b.items(&["a", "c"]);
    b.engine.set_queue(&items, None).unwrap();
    while b.status().state != State::Stopped {
        b.tick();
        std::thread::sleep(std::time::Duration::from_millis(3));
    }
    assert_eq!((b.status().last_error, b.opened_streams()), (None, 1));
    let got = b.sent(1);
    assert_eq!(got.len(), 2 * 5 * 88_200);
    // Every second frame of the output is a frame of the music.
    let frames: Vec<i32> = got.chunks_exact(4).flat_map(|f| [f[0], f[1]]).collect();
    let off = frames.iter().zip(&want.concat()).filter(|(a, b)| a.abs_diff(**b) > 2).count();
    assert!(off <= 8, "{off} words differ");
}
