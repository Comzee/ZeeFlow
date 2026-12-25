// SPDX-License-Identifier: MIT
//! Which rate goes out, and what happens when the filter, the dither or the rate of the music changes while it plays: without a gap, a
//! click or a lost sample.

mod support;

use engine_control::engine::*;
use engine_core::{DsdOutput, OutputConfig};
use engine_sender::Format as Wire;
use std::time::Duration;
use support::*;

/// 32 bits, no dither, at 0 dB.
fn bench(change: impl FnOnce(&mut OutputConfig)) -> Bench {
    let mut list = outputs();
    list[0].max_rate_hz = 768_000;
    change(&mut list[0]);
    let level = list[0].limits.start();
    let mut b = Bench::new(list);
    activate(&mut b.engine, PLAIN, level).unwrap();
    b
}

fn pick(kind: DspKind, name: &str) -> (DspKind, Id) {
    (kind, id(name))
}

/// The rates of the streams that were started.
fn streams(b: &Bench) -> Vec<u32> {
    b.engine.sender().fake().calls().iter().filter(|c| c.name == "start" && c.result.is_ok()).map(|c| c.rate_hz).collect()
}

fn between(o: &mut OutputConfig) {
    (o.filter, o.filter_hires) = ("between".into(), "between".into());
}

/// What the filter `between` makes of a track, one channel at a time, as words of 32 bits.
fn lines(x: &[i32], bits: u32, from: u32, to: u32) -> Vec<f64> {
    let frames = x.len() / 2;
    let made = (frames as u64 * to as u64).div_ceil(from as u64) as usize;
    let at = |i: usize, c: usize| if i < frames { x[2 * i + c] as f64 * (1u64 << (32 - bits)) as f64 } else { 0.0 };
    (0..2 * made)
        .map(|k| {
            let t = (k / 2) as f64 * from as f64 / to as f64;
            let i = t as usize;
            at(i, k % 2) + (at(i + 1, k % 2) - at(i, k % 2)) * (t - i as f64)
        })
        .collect()
}

#[test]
fn the_rate_follows_the_rule_and_the_dac() {
    /// The rate for music of 44.1, 48, 88.2, 96, 176.4 and 192 kHz.
    type Case = (&'static str, fn(&mut OutputConfig), [u32; 6]);
    const K44: u32 = 44_100;
    const K48: u32 = 48_000;
    let cases: [Case; 10] = [
        ("own family", |_| {}, [16 * K44, 16 * K48, 16 * K44, 16 * K48, 16 * K44, 16 * K48]),
        ("a limit below the music", |o| o.format = Some("pcm96".into()), [2 * K44, 2 * K48, 2 * K44, 2 * K48, 2 * K44, 2 * K48]),
        ("a DAC below the music", |o| o.max_rate_hz = 48_000, [K44, K48, K44, K48, K44, K48]),
        ("a limit in one family", |o| o.max_rate_hz = 705_600, [16 * K44, 8 * K48, 16 * K44, 8 * K48, 16 * K44, 8 * K48]),
        ("the same, as needed", |o| (o.max_rate_hz, o.rate) = (705_600, Some("as-needed".into())), [16 * K44; 6]),
        ("as needed, the highest of all", |o| o.rate = Some("as-needed".into()), [16 * K48; 6]),
        ("one rate for all", |o| o.rate = Some("all-48k".into()), [16 * K48; 6]),
        ("one rate for all, as low as the music", |o| (o.max_rate_hz, o.rate) = (96_000, Some("all-48k".into())), [2 * K48; 6]),
        ("a DAC with holes", |o| o.rates_hz = vec![K44, K48, 2 * K44, 2 * K48, 8 * K48], [2 * K44, 8 * K48, 2 * K44, 8 * K48, 2 * K44, 8 * K48]),
        ("a DAC of one family", |o| o.rates_hz = vec![K48, 2 * K48, 4 * K48], [4 * K48; 6]),
    ];
    for (name, change, want) in cases {
        let mut b = bench(|o| {
            between(o);
            change(o);
        });
        for (rate, want) in [K44, K48, 2 * K44, 2 * K48, 4 * K44, 4 * K48].into_iter().zip(want) {
            let x = b.track("a", 0.05, rate, 16, 2);
            let before = if b.opened() == 0 { 0 } else { b.sent(1).len() };
            b.play(&["a"]);
            b.play_out();
            assert_eq!((streams(&b).last(), b.status().last_error), (Some(&want), None), "{name}: music of {rate} Hz");
            let got = b.sent(1)[before..].to_vec();
            let by_hand = lines(&x, 16, rate, want);
            assert_eq!(got.len(), by_hand.len(), "{name}: music of {rate} Hz");
            assert!(got.iter().zip(&by_hand).all(|(a, b)| (*a as f64 - b).abs() <= 2.0), "{name}: music of {rate} Hz");
        }
    }
}

#[test]
fn a_filter_that_cannot_do_it_is_told() {
    // Up by whole numbers only, one rate for all music: what fits plays, and the rest is refused when it comes.
    let mut b = bench(|o| (o.filter, o.filter_hires, o.rate) = ("kaiser".into(), "kaiser".into(), Some("all-44k".into())));
    for (rate, plays) in [(44_100, true), (48_000, false), (88_200, true), (96_000, false), (176_400, true), (192_000, false)] {
        let before = streams(&b).len();
        b.track("a", 0.1, rate, 16, 2);
        b.play(&["a"]);
        b.play_out();
        let (sent, e) = (streams(&b), b.status().last_error);
        if plays {
            assert_eq!((sent.len(), sent.last(), e), (before + 1, Some(&705_600), None), "music of {rate} Hz");
        } else {
            let e = e.unwrap();
            assert_eq!((sent.len(), e.code), (before, PlayErrorCode::RateNotSupported), "music of {rate} Hz");
            assert!(e.detail.contains("kaiser") && e.detail.contains(&rate.to_string()), "{e:?}");
        }
    }
    let mut list = outputs();
    (list[0].filter, list[0].filter_hires) = ("kaiser".into(), "kaiser".into());
    let config = |list| std::panic::catch_unwind(|| Bench::new(list)).is_err();
    // No music at all could play.
    (list[0].rate, list[0].rates_hz) = (Some("all-48k".into()), vec![44_100, 88_200]);
    assert!(config(list.clone()));
    (list[0].rate, list[0].rates_hz) = (Some("always".into()), vec![]);
    assert!(config(list.clone()), "no such rule");
    list[0].rate = None;
    for rates in [vec![22_050], vec![96_001]] {
        list[0].rates_hz = rates;
        assert!(config(list.clone()), "no such rate");
    }
    let mut b = bench(|o| (o.filter, o.filter_hires) = ("kaiser".into(), "kaiser".into()));
    b.engine.set_dsp(PLAIN, &[pick(DspKind::Rate, "all-48k")], Apply::Now).unwrap();
    b.engine.set_dsp(PLAIN, &[pick(DspKind::Rate, "as-needed"), pick(DspKind::Format, "pcm96")], Apply::Now).unwrap();
    // It cannot go down either: music above the format's limit goes out as it is, because the DAC takes it.
    b.track("a", 0.1, 176_400, 16, 2);
    b.play(&["a"]);
    b.play_out();
    assert_eq!((streams(&b), b.status().last_error), (vec![176_400], None));
}

/// `half-low` works at the rates of music only, and `swap` holds 300 samples back.
#[test]
fn a_correction_ahead_of_the_filter() {
    let with = |names: [&str; 2]| names.map(String::from).to_vec();
    let half_swapped = |want: Vec<f64>| -> Vec<f64> { want.chunks_exact(2).flat_map(|f| [f[1] / 2.0, f[0] / 2.0]).collect() };
    let mut b = bench(|o| {
        between(o);
        (o.max_rate_hz, o.rate, o.source_processes) = (384_000, Some("all-48k".into()), with(["swap", "half-low"]));
    });
    let tracks = [("a", 44_100), ("b", 44_100), ("c", 48_000), ("d", 192_000), ("e", 44_100)];
    let mut want = Vec::new();
    for (name, rate) in tracks {
        want.extend(half_swapped(lines(&b.track(name, 0.75, rate, 16, 2), 16, rate, 384_000)));
    }
    b.play(&tracks.map(|t| t.0));
    b.play_out();
    assert_eq!((streams(&b), b.status().last_error), (vec![384_000], None));
    b.assert_no_underrun();
    let got = b.sent(1);
    assert_eq!(got.len(), want.len());
    // At a border the line from the last sample to nothing lies over the next track, and between two of one rate it runs on.
    let off = got.iter().zip(&want).filter(|(a, b)| (**a as f64 - **b).abs() > 2.0).count();
    assert!(off <= 4 * 2 * 9, "{off} words differ");

    // Behind the filter it does not work, and the host says so at the start.
    let mut list = outputs();
    (list[0].filter, list[0].filter_hires, list[0].max_rate_hz, list[0].processes) = ("kaiser".into(), "kaiser".into(), 384_000, vec!["half-low".into()]);
    assert!(std::panic::catch_unwind(|| Bench::new(list)).is_err());
}

#[test]
fn a_part_with_nothing_to_do_at_a_rate_leaves_the_music_there() {
    for ahead in [true, false] {
        for (rate, gain) in [(48_000, 1.0), (96_000, 0.5)] {
            let mut b = bench(|o| if ahead { o.source_processes = vec!["half-96k".into()] } else { o.processes = vec!["half-96k".into()] });
            let x = on_the_wire(&b.track("a", 0.3, rate, 16, 2), 16, 2);
            b.play(&["a"]);
            b.play_out();
            let got = b.sent(1);
            assert_eq!(got.len(), x.len());
            assert!(got.iter().zip(&x).all(|(y, x)| (*y as f64 - *x as f64 * gain).abs() <= 1.0), "{rate} Hz, ahead: {ahead}");
        }
    }
}

/// Behind a filter, or a change of volume, a part that looks for something in the file's samples would find nothing.
#[test]
fn a_part_for_the_samples_of_the_file_stands_ahead_of_the_filter() {
    let made = |ahead: bool| {
        let mut list = outputs();
        *(if ahead { &mut list[0].source_processes } else { &mut list[0].processes }) = vec!["half-source".into()];
        std::panic::catch_unwind(|| Bench::new(list)).is_ok()
    };
    assert!(made(true) && !made(false));
}

#[test]
fn a_correction_without_a_filter_loses_nothing_at_a_seek_and_a_pause() {
    let mut b = bench(|o| o.source_processes = vec!["swap".into()]);
    let x = on_the_wire(&b.track("a", 2.0, 44_100, 16, 2), 16, 2);
    let want: Vec<i32> = x.chunks_exact(2).flat_map(|f| [f[1], f[0]]).collect();
    b.play(&["a"]);
    b.play_out();
    assert_same(&b.sent(1), &want);
    b.play(&["a"]);
    b.advance(0.3);
    b.engine.seek(id("a"), 1.5).unwrap();
    b.settle();
    b.advance(0.2);
    b.engine.pause().unwrap();
    b.advance(0.5);
    b.engine.resume().unwrap();
    b.play_out();
    let got = b.sent(1);
    // From the turning up behind the pause on, every sample to the last one.
    let tail = 2 * 44_100 / 10;
    assert_same(&got[got.len() - tail..], &want[want.len() - tail..]);
    b.assert_no_underrun();
}

#[test]
fn one_rate_for_all_music_is_one_stream() {
    let mut b = bench(|o| {
        between(o);
        (o.max_rate_hz, o.rate) = (192_000, Some("all-48k".into()));
    });
    let tracks = [("a", 44_100), ("b", 48_000), ("c", 192_000), ("d", 88_200), ("e", 44_100)];
    let mut want = Vec::new();
    for (name, rate) in tracks {
        want.extend(lines(&b.track(name, 0.7, rate, 16, 2), 16, rate, 192_000));
    }
    b.play(&tracks.map(|t| t.0));
    b.play_out();
    assert_eq!(streams(&b), [192_000]);
    b.assert_no_underrun();
    assert_eq!(b.engine.waits(), 0);
    let got = b.sent(1);
    assert_eq!(got.len(), want.len());
    // At a border the line from the last sample to nothing lies over the first of the next track: only there the sum differs.
    let off = got.iter().zip(&want).filter(|(a, b)| (**a as f64 - **b).abs() > 2.0).count();
    assert!(off <= 4 * 2 * 5, "{off} words differ");
}

#[test]
fn a_change_in_the_music_keeps_the_stream_and_every_sample() {
    let mut b = bench(|o| (o.filter, o.max_rate_hz, o.bits) = ("kaiser".into(), 352_800, 24));
    // A slow tone: any gap, step or doubled sample shows in its second difference.
    let tone = |n: usize| (4e6 * (std::f64::consts::TAU * 100.0 * n as f64 / 44_100.0).sin()).round() as i32;
    let x: Vec<i32> = (0..2 * 5 * 44_100).map(|i| tone(i / 2)).collect();
    b.server.ok(&path("a"), &flac::encode_samples(&flac::Spec::new(44_100, 24, 2, x.len() / 2), x.clone(), flac::Lies::default()).bytes);
    b.play(&["a"]);
    b.advance(0.7);
    let mut last = b.status();
    for change in [pick(DspKind::Filter1x, "kaiser-long"), pick(DspKind::Shaper, "tpdf"), pick(DspKind::Filter1x, "between"), pick(DspKind::Shaper, "none"), pick(DspKind::Filter1x, "kaiser")] {
        b.engine.set_dsp(PLAIN, &[change], Apply::Now).unwrap();
        // The filter is made in its own time, the clock is ours: it waits a little for it, and the place must be the clock's.
        let looks = std::cell::Cell::new(0);
        let s = b.until(|_| {
            looks.set(looks.get() + 1);
            std::thread::sleep(Duration::from_millis(5));
            !b.engine.dsp(PLAIN).pending
        });
        assert_eq!((s.state, s.play_serial), (State::Playing, 1));
        let clock_s = (looks.get() - 1) as f64 * 0.05;
        assert!((s.position_s - last.position_s - clock_s).abs() < 0.001, "{last:?}, then {clock_s} s later {s:?}");
        b.advance(0.5);
        last = b.status();
    }
    b.play_out();
    assert_eq!(streams(&b), [352_800]);
    b.assert_no_underrun();
    let got = b.sent(1);
    assert_eq!(got.len(), x.len() * 8);
    let y: Vec<f64> = got.iter().step_by(2).map(|w| *w as f64 / 256.0).collect();
    let want = |k: usize| 4e6 * (std::f64::consts::TAU * 100.0 * k as f64 / 352_800.0).sin();
    // Straight lines between the samples are off by up to 100 steps here, and the two ends of a tone cut out of nothing ring.
    let worst = (4000..y.len() - 4000).map(|k| (y[k] - want(k)).abs()).fold(0.0, f64::max);
    assert!(worst < 120.0, "{worst} steps of 24 bits off");
}

#[test]
fn a_change_in_a_pause_and_two_at_once() {
    let mut b = bench(|o| (o.filter, o.max_rate_hz) = ("kaiser".into(), 352_800));
    b.track("a", 3.0, 44_100, 16, 2);
    b.play(&["a"]);
    b.advance(0.5);
    b.engine.pause().unwrap();
    b.settle();
    b.advance(1.0);
    let before = b.status();
    b.engine.set_dsp(PLAIN, &[pick(DspKind::Filter1x, "kaiser-long")], Apply::Now).unwrap();
    b.engine.set_dsp(PLAIN, &[pick(DspKind::Filter1x, "between"), pick(DspKind::Shaper, "tpdf")], Apply::Now).unwrap();
    b.until(|_| !b.engine.dsp(PLAIN).pending);
    b.advance(0.5);
    let s = b.status();
    assert_eq!((s.state, s.position_s, streams(&b).len()), (State::Paused, before.position_s, 1));
    b.engine.resume().unwrap();
    b.play_out();
    b.assert_no_underrun();
    // Another rate cannot be had in the same stream.
    b.play(&["a"]);
    b.advance(0.5);
    b.engine.set_dsp(PLAIN, &[pick(DspKind::Format, "pcm96")], Apply::Now).unwrap();
    b.settle();
    assert_eq!(streams(&b), [352_800, 352_800, 88_200]);
}

#[test]
fn a_change_for_the_track_that_is_only_in_the_ring() {
    let mut b = bench(|o| {
        between(o);
        (o.max_rate_hz, o.rate) = (96_000, Some("all-48k".into()));
    });
    b.track("a", 1.0, 44_100, 16, 2);
    b.track("b", 3.0, 88_200, 16, 2);
    b.play(&["a", "b"]);
    // The first is heard, the second is being read.
    b.advance(0.4);
    assert_eq!(b.status().current, Some(id("a")));
    b.engine.set_dsp(PLAIN, &[pick(DspKind::FilterHires, "between-slow")], Apply::Now).unwrap();
    assert!(b.engine.dsp(PLAIN).pending);
    std::thread::sleep(std::time::Duration::from_millis(200));
    b.settle();
    assert!(!b.engine.dsp(PLAIN).pending, "it has taken over");
    b.play_out();
    assert_eq!((streams(&b).len(), b.sent(1).len()), (1, 2 * 4 * 96_000));
}

#[test]
fn a_change_at_a_border_between_rates() {
    // Both the rest of the first track and the second one need a new filter, and only one is made at a time.
    let mut b = bench(|o| {
        between(o);
        (o.max_rate_hz, o.rate) = (96_000, Some("all-48k".into()));
    });
    b.track("a", 1.0, 44_100, 16, 2);
    b.track("b", 0.3, 48_000, 16, 2);
    for n in 0..8 {
        let before = if n == 0 { 0 } else { b.sent(1).len() };
        b.play(&["a", "b"]);
        // The ring holds 0.4 s and the target as much: the worker comes to the border when 0.2 s have been heard.
        for _ in 0..n * 5 {
            b.engine.sender().fake().advance(5_000_000).unwrap();
        }
        let filter = ["between-slow", "between"][n % 2];
        b.engine.set_dsp(PLAIN, &[pick(DspKind::Filter1x, filter)], Apply::Now).unwrap();
        let began = std::time::Instant::now();
        while b.status().state != State::Stopped {
            assert!(began.elapsed().as_secs() < 10, "{n}: it does not go on: {:?}", b.status());
            b.engine.sender().fake().advance(5_000_000).unwrap();
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert_eq!((b.status().last_error, streams(&b).len()), (None, n + 1));
        // The virtual clock may outrun the design: then there is silence, but no sample less.
        assert!(b.sent(1).len() - before >= 2 * (96_000 + 28_800), "{n}");
    }
}

/// The target takes 0.4 s at once. That leaves less of the first track than it asks for next, and the filter for the second takes 60 ms to make.
#[test]
fn a_border_soon_after_the_start() {
    let mut b = bench(|o| {
        between(o);
        o.filter_hires = "between-slow".into();
    });
    let (first, second) = (b.track("a", 0.45, 44_100, 16, 2), b.track("b", 0.5, 88_200, 16, 2));
    b.engine.set_queue(&b.items(&["a", "b"]), Some(start("a"))).unwrap();
    // At the pace of a real target, from the first moment.
    for _ in 0..80 {
        std::thread::sleep(Duration::from_millis(10));
        b.engine.sender().fake().advance(10_000_000).unwrap();
    }
    b.play_out();
    assert_eq!((streams(&b).len(), b.engine.underrun_frames()), (1, 0));
    assert_eq!(b.sent(1).len(), first.len() * 16 + second.len() * 8, "no silence between them");
}

#[test]
fn a_short_first_track_waits_for_the_next_one() {
    let mut b = bench(|_| {});
    let mut want = on_the_wire(&b.track("a", 0.1, 44_100, 16, 2), 16, 2);
    want.extend(on_the_wire(&b.track("b", 1.0, 44_100, 16, 2), 16, 2));
    b.play(&["a", "b"]);
    b.play_out();
    assert_same(&b.sent(1), &want);
    assert_eq!(b.engine.waits(), 0);
}

/// The target takes 0.4 s at once. A track that is over before that must bring its end along, or silence goes out behind it.
#[test]
fn a_short_track_is_followed_by_no_silence() {
    for dsd in [false, true] {
        let mut b = bench(|o| {
            (o.filter, o.filter_hires, o.max_rate_hz) = ("kaiser".into(), "kaiser".into(), 352_800);
            o.dsd = Some(DsdOutput { wire: Wire::DsdU32, highest: 64, both_families: true, modulator: "simple-2".into(), direct: false });
            o.format = dsd.then(|| "dsd64".into());
        });
        let mut before = 0;
        for ms in [50, 150, 300, 450, 600] {
            b.track("a", ms as f64 / 1000.0, 44_100, 16, 2);
            b.play(&["a"]);
            b.play_out();
            let sent = b.sent(1).len() / 2;
            // A frame of DSD holds 32 bits; behind the music comes the quiet end of the bits.
            let music = 441 * ms / 10;
            let want = if dsd { 2 * music + dsp_seam::end_bytes(2_822_400).next_multiple_of(4) / 4 } else { 8 * music };
            assert_eq!(sent - before, want, "{ms} ms, DSD: {dsd}");
            assert_eq!((b.engine.underrun_frames(), b.engine.waits()), (0, 0), "{ms} ms, DSD: {dsd}");
            before = sent;
        }
    }
}

#[test]
fn a_stop_and_a_pause_are_turned_down() {
    if in_buffer() {
        return;
    }
    let mut b = bench(|_| {});
    // A constant shows the turning down by itself.
    let x = vec![1 << 29; 2 * 3 * 44_100];
    b.server.ok(&path("a"), &flac::encode_samples(&flac::Spec::new(44_100, 24, 2, x.len() / 2), vec![1 << 21; x.len()], flac::Lies::default()).bytes);
    let falls = |tail: &[i32]| {
        let end = tail.iter().rposition(|w| *w != 0).unwrap() / 2;
        let from = tail.iter().rposition(|w| *w == x[0]).unwrap() / 2;
        assert!((400..=441).contains(&(end - from)), "{} frames", end - from);
        let left: Vec<i64> = tail[2 * from..2 * end + 2].iter().step_by(2).map(|w| *w as i64).collect();
        assert!(left.windows(2).all(|w| (0..x[0] as i64 / 200).contains(&(w[0] - w[1]))), "an even way down");
    };
    b.play(&["a"]);
    b.advance(0.5);
    b.engine.pause().unwrap();
    b.settle();
    b.advance(1.0);
    falls(&b.sent(1));
    b.engine.resume().unwrap();
    b.settle();
    b.advance(1.0);
    b.while_it_asks(|e| e.stop());
    falls(&b.sent(1));
    // With a target that asks for nothing, a stop does not wait long.
    b.play(&["a"]);
    let began = std::time::Instant::now();
    b.engine.stop();
    assert!(began.elapsed().as_millis() < 1000, "{:?}", began.elapsed());
}

/// `ladder-lifted` runs the music 0.13 % of full scale above the middle. Where the words end, and where a quick pause begins, that much would be a
/// step: they go on until it has gone.
#[test]
fn a_constant_of_the_shaper_is_gone_before_the_words_end() {
    // At 0 dB the silence behind a 24-bit track needs no rounding any more, and still may not pass by the shaper.
    for (quick, bits, level) in [(false, 16, -20.0), (true, 16, -20.0), (false, 24, 0.0), (true, 24, 0.0)] {
        let mut b = bench(|o| {
            (o.bits, o.quick_pause) = (16, quick);
            (o.dither, o.limits) = ("ladder-lifted".into(), OutputLimits::new(-60.0, 0.0, level).unwrap());
        });
        // Up and down by turns, so that the mean of the words is the constant alone.
        let high = if bits == 24 { 25_677 } else { 1000 };
        let x: Vec<i32> = (0..2 * 66_150).map(|n| if n / 2 % 2 == 0 { high } else { -high }).collect();
        b.server.ok(&path("a"), &flac::encode_samples(&flac::Spec::new(44_100, bits, 2, x.len() / 2), x, flac::Lies::default()).bytes);
        b.play(&["a"]);
        b.advance(0.6);
        b.engine.pause().unwrap();
        b.settle();
        b.advance(1.5);
        let falls = |b: &Bench, what: &str| {
            let left: Vec<f64> = b.sent(1).iter().step_by(2).map(|w| (w >> 16) as f64).collect();
            let last = left.iter().rposition(|w| *w != 0.0).unwrap();
            // Of the lift of 41 steps nothing is left at the end, and on the way there it falls slowly: means of 5 ms, which the noise moves by one step.
            let end = &left[last + 1 - 220 * 26..=last];
            let means: Vec<f64> = end.chunks(220).map(|c| c.iter().sum::<f64>() / 220.0).collect();
            assert!(means[25].abs() < 1.5, "{what}: ends at {:.1} steps", means[25]);
            assert!(means[..10].iter().all(|m| (m - 41.0).abs() < 2.0), "{what}: {means:.0?}");
            assert!(means.windows(2).all(|m| (-1.5..12.0).contains(&(m[0] - m[1]))), "{what}: {means:.0?}");
        };
        falls(&b, "a pause");
        b.engine.resume().unwrap();
        b.settle();
        b.play_out();
        falls(&b, "the end of the stream");
        b.assert_no_underrun();
        assert_eq!(streams(&b).len(), 1);
    }
}

/// Another dither in the music: the old one's constant goes as slowly as it came, under the words of the new one.
#[test]
fn a_constant_of_the_shaper_goes_slowly_when_another_takes_over() {
    let mut b = bench(|o| (o.bits, o.dither, o.limits) = (16, "ladder-lifted".into(), OutputLimits::new(-60.0, 0.0, -20.0).unwrap()));
    let x: Vec<i32> = (0..2 * 5 * 44_100).map(|n| if n / 2 % 2 == 0 { 1000 } else { -1000 }).collect();
    b.server.ok(&path("a"), &flac::encode_samples(&flac::Spec::new(44_100, 16, 2, x.len() / 2), x, flac::Lies::default()).bytes);
    b.play(&["a"]);
    b.advance(0.7);
    for name in ["tpdf", "ladder-lifted", "ladder-quiet", "ladder-lifted"] {
        b.engine.set_dsp(PLAIN, &[pick(DspKind::Shaper, name)], Apply::Now).unwrap();
        b.settle();
        b.advance(0.8);
    }
    b.play_out();
    b.assert_no_underrun();
    assert_eq!(streams(&b).len(), 1);
    // Means of 5 ms: 0 or 41 steps, or up to twice that where the old one goes and the new one comes, and never a jump.
    let left: Vec<f64> = b.sent(1).iter().step_by(2).map(|w| (w >> 16) as f64).collect();
    let means: Vec<f64> = left.chunks_exact(220).map(|c| c.iter().sum::<f64>() / 220.0).collect();
    let (low, high) = (means.iter().filter(|m| m.abs() < 2.0).count(), means.iter().filter(|m| (*m - 41.0).abs() < 2.0).count());
    // The clock of the test runs on while a choice is made ready, so on a busy computer each comes later and lasts shorter.
    assert!(low > 40 && high > 200, "{low} {high}");
    assert!(means.iter().all(|m| (-2.0..84.0).contains(m)), "{means:.0?}");
    let jump = means.windows(2).map(|m| (m[1] - m[0]).abs()).fold(0.0, f64::max);
    assert!(jump < 12.0, "a jump of {jump:.1} steps");
}

/// One shaper after the other, each before the constant of the last has gone; and a 16-bit track that passes as it is, behind one that did not.
#[test]
fn constants_that_go_at_the_same_time_all_go_slowly() {
    let mut b = bench(|o| (o.bits, o.dither) = (16, "ladder-lifted".into()));
    let track = |name: &str, bits: u32, high: i32, seconds: usize| {
        let x: Vec<i32> = (0..2 * seconds * 44_100).map(|n| if n / 2 % 2 == 0 { high } else { -high }).collect();
        b.server.ok(&path(name), &flac::encode_samples(&flac::Spec::new(44_100, bits, 2, x.len() / 2), x, flac::Lies::default()).bytes);
    };
    track("a", 24, 25_677, 4);
    track("b", 16, 100, 1);
    b.play(&["a", "b"]);
    b.advance(0.7);
    for names in [&["ladder-quiet", "tpdf"][..], &["ladder-lifted"], &["tpdf", "ladder-lifted", "tpdf", "ladder-lifted"]] {
        for name in names {
            b.engine.set_dsp(PLAIN, &[pick(DspKind::Shaper, name)], Apply::Now).unwrap();
            b.settle();
            b.advance(0.06);
        }
        b.advance(0.6);
    }
    b.play_out();
    b.assert_no_underrun();
    assert_eq!(streams(&b).len(), 1);
    let left: Vec<f64> = b.sent(1).iter().step_by(2).map(|w| (w >> 16) as f64).collect();
    let means: Vec<f64> = left.chunks_exact(220).map(|c| c.iter().sum::<f64>() / 220.0).collect();
    let jump = means.windows(2).map(|m| (m[1] - m[0]).abs()).fold(0.0, f64::max);
    assert!(jump < 14.0, "a jump of {jump:.1} steps");
    assert!(means.iter().filter(|m| (*m - 41.0).abs() < 2.0).count() > 200);
    // Half a second into the second track nothing touches it.
    let end = &left[left.len() - 22_050..];
    assert!(end.iter().all(|w| w.abs() == 100.0));
}

#[test]
fn a_quick_pause_is_the_pattern_of_silence() {
    for (wire, format, silence) in [(Wire::PcmS32, "pcm384", 0), (Wire::DsdU32, "dsd64", 0x6969_6969u32 as i32)] {
        let mut b = bench(|o| {
            (o.filter, o.filter_hires, o.dither, o.processes, o.quick_pause) = ("kaiser".into(), "kaiser".into(), "tpdf".into(), vec!["limiter".into()], true);
            if wire != Wire::PcmS32 {
                o.dsd = Some(DsdOutput { wire, highest: 64, both_families: true, modulator: "simple-2".into(), direct: false });
            }
            o.format = Some(format.into());
        });
        b.track("a", 3.0, 44_100, 16, 2);
        b.play(&["a"]);
        b.advance(0.6);
        b.engine.pause().unwrap();
        b.settle();
        b.advance(1.5);
        let (place, from) = (b.status().position_s, b.sent(1).len());
        b.engine.set_volume(outputs()[0].limits.level(-20.0).unwrap()).unwrap();
        b.advance(1.0);
        assert!(b.sent(1)[from..].iter().all(|w| *w == silence), "{format}");
        assert_eq!((b.status().position_s, b.status().state), (place, State::Paused));
        assert_eq!(b.engine.gain(), Gain { applied_db: -20.0, target_db: -20.0 }, "in the silence too");
        b.engine.resume().unwrap();
        b.settle();
        b.advance(1.0);
        assert!((b.status().position_s - place).abs() < 1.0 && b.engine.gain().applied_db == -20.0);
        b.play_out();
        b.assert_no_underrun();
        assert_eq!(streams(&b).len(), 1);
    }
}

#[test]
fn silence_ahead_of_every_stream() {
    let mut b = bench(|o| o.start_silence_ms = 300);
    let x = on_the_wire(&b.track("a", 1.0, 44_100, 16, 2), 16, 2);
    let y = on_the_wire(&b.track("b", 0.5, 48_000, 16, 2), 16, 2);
    b.play(&["a", "b"]);
    assert_eq!(b.status().position_s, 0.0);
    b.play_out();
    let got = b.sent(1);
    let (first, second) = (2 * 44_100 * 3 / 10, 2 * 48_000 * 3 / 10);
    assert!(got[..first].iter().all(|w| *w == 0));
    assert_same(&got[first..first + x.len()], &x);
    let rest = &got[first + x.len()..];
    assert!(rest[..second].iter().all(|w| *w == 0));
    assert_same(&rest[second..], &y);
}

#[test]
fn a_dac_that_plays_pcm_louder() {
    let loud = |trim: f32, dsd: bool| {
        let mut b = bench(|o| {
            (o.filter, o.filter_hires, o.pcm_trim_db, o.max_rate_hz) = ("kaiser".into(), "kaiser".into(), trim, 352_800);
            o.dsd = Some(DsdOutput { wire: Wire::DsdU32, highest: 64, both_families: true, modulator: "simple-2".into(), direct: false });
            o.format = dsd.then(|| "dsd64".into());
        });
        b.track("a", 0.5, 44_100, 16, 2);
        b.play(&["a"]);
        b.play_out();
        b.sent(1)
    };
    let (plain, less) = (loud(0.0, false), loud(-6.0, false));
    let gain = 10f64.powf(-0.3);
    assert!(plain.iter().zip(&less).all(|(a, b)| (*a as f64 * gain - *b as f64).abs() < 1.5));
    assert!(loud(0.0, true) == loud(-6.0, true), "DSD is as it was");
}

#[test]
fn what_a_process_makes_is_dithered_without_a_filter_too() {
    let sent = |processes: &[&str], dither: &str| {
        let mut b = bench(|o| (o.bits, o.dither, o.processes) = (16, dither.into(), processes.iter().map(|p| p.to_string()).collect()));
        let x = b.track("a", 0.5, 44_100, 16, 2);
        b.play(&["a"]);
        b.play_out();
        (on_the_wire(&x, 16, 2), b.sent(1))
    };
    let (x, plain) = sent(&[], "tpdf");
    assert_same(&plain, &x);
    // Half of an odd number lies between two steps. Rounded alone it always falls to the same side.
    let (_, half) = sent(&["half"], "tpdf");
    let off: Vec<i64> = x.iter().zip(&half).map(|(x, y)| (*y as i64 * 2 - *x as i64) >> 16).collect();
    assert!(off.iter().any(|d| *d >= 2) && off.iter().any(|d| *d <= -2), "dither moves some of them further");
    let (_, half) = sent(&["half"], "none");
    assert!(x.iter().zip(&half).all(|(x, y)| (*y as i64 * 2 - *x as i64).abs() <= 1 << 16), "without dither the nearest one");
}

#[test]
fn a_part_that_gives_no_number_ends_the_play() {
    for bad in ["spoils-nan", "spoils-infinite", "spoils-huge"] {
        for dsd in [false, true] {
            let mut b = bench(|o| {
                (o.filter, o.filter_hires, o.processes) = ("kaiser".into(), "kaiser".into(), vec![bad.into()]);
                o.dsd = Some(DsdOutput { wire: Wire::DsdU32, highest: 64, both_families: true, modulator: "simple-2".into(), direct: false });
                o.format = dsd.then(|| "dsd64".into());
            });
            b.track("a", 2.0, 44_100, 16, 2);
            b.play(&["a"]);
            let e = b.until(|s| s.state == State::Stopped).last_error.unwrap();
            assert!(e.code == PlayErrorCode::DspFailed && e.detail.contains("no number"), "{e:?}");
        }
    }
}
