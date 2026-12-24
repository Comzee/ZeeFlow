// SPDX-License-Identifier: MIT
//! DSD out: the bits that reach the sender are turned back into music and compared with it.

mod support;

use engine_control::engine::*;
use engine_core::DsdOutput;
use engine_sender::Format;
use std::f64::consts::TAU;
use support::flac::{Lies, Spec, encode_samples};
use support::server::{Gate, Reply};
use support::*;

const SILENCE: i32 = 0x6969_6969;

/// The second output with DSD to begin with.
fn dsd(wire: Format, format: &str) -> Bench {
    let mut list = outputs();
    list[1].max_rate_hz = 768_000;
    list[1].dsd = Some(DsdOutput { wire, highest: 1024, both_families: true, modulator: "simple-2".into(), direct: false });
    list[1].format = Some(format.into());
    let mut b = Bench::new(list);
    b.activate(FULL);
    b
}

fn tone(n: usize, channel: usize, rate: u32) -> f64 {
    0.5 * (TAU * [1000.0, 3000.0][channel] * n as f64 / rate as f64).sin()
}

/// Serves frames `from..to` of the tones as a track.
fn tones(b: &Bench, name: &str, rate: u32, from: usize, to: usize) {
    let samples = (2 * from..2 * to).map(|i| (tone(i / 2, i % 2, rate) * 8_388_608.0).round() as i32).collect();
    b.server.ok(&path(name), &encode_samples(&Spec::new(rate, 24, 2, to - from), samples, Lies::default()).bytes);
}

/// One channel's bits as +1 and -1.
fn bits(words: &[i32], wire: Format, channel: usize) -> Vec<f64> {
    let of = |w: &i32| match (w.to_le_bytes(), wire) {
        (b, Format::DsdU32) => b.to_vec(),
        ([_, late, early, _], _) => vec![early, late],
    };
    let bytes = words.iter().skip(channel).step_by(2).flat_map(of);
    bytes.flat_map(|b| (0..8).rev().map(move |i| if b >> i & 1 == 1 { 1.0 } else { -1.0 })).collect()
}

/// Words that end a stream behind the music, both channels: about 14 ms at DSD64.
fn ending(dsd_hz: u32, wire: Format) -> usize {
    dsp_seam::end_bytes(dsd_hz).next_multiple_of(4) / wire.dsd_bytes() * 2
}

/// Size and phase (as a sine that began at sample 0) of the part of `x` at `hz`.
fn at(x: &[f64], hz: f64, rate: f64) -> (f64, f64) {
    let n = x.len() as f64;
    let (mut s, mut c) = (0.0, 0.0);
    for (i, x) in x.iter().enumerate() {
        let (w, a) = (1.0 - (TAU * i as f64 / n).cos(), TAU * hz * i as f64 / rate);
        s += x * w * a.sin();
        c += x * w * a.cos();
    }
    (2.0 * s.hypot(c) / n, c.atan2(s))
}

#[test]
fn a_tone_over_two_tracks_native_and_dop() {
    let mut sent = Vec::new();
    for (wire, frame_hz) in [(Format::DsdU32, 352_800), (Format::Dop, 705_600)] {
        let mut b = dsd(wire, "dsd256");
        tones(&b, "a", 44_100, 0, 44_101);
        tones(&b, "b", 44_100, 44_101, 88_200);
        b.play(&["a", "b"]);
        let call = b.engine.sender().fake().calls()[1].clone();
        assert_eq!((call.name.as_str(), call.format, call.rate_hz), ("set_format", wire, frame_hz));
        let s = b.status();
        assert_eq!((s.output_rate_hz, s.last_error), (Some(11_289_600), None));
        // The target fills its queue first.
        b.advance(0.2);
        let before = b.status().position_s;
        b.advance(0.3);
        assert!((b.status().position_s - before - 0.3).abs() < 0.001, "{before} and then {:?}", b.status());
        b.play_out();
        b.assert_no_underrun();
        assert_eq!((b.status().current, b.status().play_serial, b.status().last_error), (Some(id("b")), 2, None));
        let words = b.sent(1);
        assert_eq!(words.len(), 2 * 2 * frame_hz as usize + ending(11_289_600, wire), "two seconds, to the frame");
        let words = &words[..2 * 2 * frame_hz as usize];
        for (c, hz) in [1000.0, 3000.0].into_iter().enumerate() {
            let x = bits(words, wire, c);
            let (size, phase) = at(&x, hz, 11_289_600.0);
            // Half of full scale, at -20 dB, at a modulation of 50 % for full scale.
            assert!((size / 0.025 - 1.0).abs() < 0.001 && phase.abs() < 0.001, "{wire:?} {hz} Hz: {size}, {phase}");
            assert!(at(&x, hz * 1.7, 11_289_600.0).0 < 1e-5, "noise");
        }
        sent.push([0, 1].map(|c| bits(words, wire, c)));
    }
    assert!(sent[0] == sent[1], "both ways carry the same bits");
}

/// A limiter with one gain for both channels stands before the modulator, as it does before the quantiser. Left: full-scale samples whose
/// waveform goes 3 dB higher between them. Right: a quiet tone, nothing, or (mono) the same as left.
#[test]
fn one_gain_for_both_channels_before_the_modulator() {
    let run = |limiter: &str, channels: u32, right: f64| {
        let mut list = outputs();
        list[1].max_rate_hz = 768_000;
        list[1].limits = OutputLimits::new(-60.0, 0.0, 0.0).unwrap();
        list[1].processes = vec![limiter.into()];
        list[1].dsd = Some(DsdOutput { wire: Format::DsdU32, highest: 1024, both_families: true, modulator: "simple-2".into(), direct: false });
        list[1].format = Some("dsd256".into());
        let level = list[1].limits.start();
        let mut b = Bench::new(list);
        let frames = 44_100 * 2;
        let full = 8_388_607;
        let samples = (0..frames).flat_map(|n| {
            let left = if n % 4 < 2 { full } else { -full };
            [left, (right * (TAU * 1000.0 * n as f64 / 44_100.0).sin() * full as f64).round() as i32].into_iter().take(channels as usize)
        });
        b.server.ok(&path("a"), &encode_samples(&Spec::new(44_100, 24, channels, frames), samples.collect(), Lies::default()).bytes);
        activate(&mut b.engine, FULL, level).unwrap();
        b.play(&["a"]);
        b.play_out();
        assert_eq!(b.status().last_error, None);
        let words = b.sent(1);
        assert_eq!(words.len() - ending(11_289_600, Format::DsdU32), 2 * 2 * 352_800, "two seconds, to the frame");
        // The second in the middle.
        [0, 1].map(|c| bits(&words, Format::DsdU32, c)[5_644_800..16_934_400].to_vec())
    };
    let size = |x: &[f64], hz: f64| at(x, hz, 11_289_600.0).0;
    let near = |a: f64, b: f64| assert!((a / b - 1.0).abs() < 0.002, "{a} for {b}");
    // Full scale is 50 % modulation, and left would be 3 dB over. It stays a little under full scale, because its sudden start goes
    // higher still. How far down is each from what it would be?
    let down = |[l, r]: &[Vec<f64>; 2]| (size(l, 11_025.0) * 2f64.sqrt(), size(r, 1000.0) / 0.25);
    let (left, right) = down(&run("limiter-patient", 2, 0.5));
    assert!((0.69..0.7072).contains(&left), "{left}");
    near(right, left);
    let (alone, right) = down(&run("limiter-patient-separate", 2, 0.5));
    near(alone, left);
    near(right, 1.0);
    // A silent channel stays silent.
    let [l, r] = run("limiter-patient", 2, 0.0);
    near(size(&l, 11_025.0) * 2f64.sqrt(), left);
    assert!(size(&r, 11_025.0) < 1e-5 && size(&r, 1000.0) < 1e-5);
    // Mono goes to both sides.
    for x in run("limiter-patient", 1, 0.0) {
        near(size(&x, 11_025.0) * 2f64.sqrt(), left);
    }
}

#[test]
fn every_dsd_rate_has_its_exact_length() {
    for (format, source, frames, want) in [("dsd64", 44_100u32, 30_001usize, 60_002usize), ("dsd64", 192_000, 100_001, 50_001), ("dsd128", 96_000, 50_001, 100_002), ("dsd1024", 48_000, 20_001, 640_032)] {
        let mut b = dsd(Format::DsdU32, format);
        tones(&b, "a", source, 0, frames);
        b.play(&["a"]);
        b.play_out();
        assert_eq!(b.status().last_error, None);
        let dsd_hz = format[3..].parse::<u32>().unwrap() * source / source.div_ceil(48_000).next_power_of_two();
        assert_eq!((b.sent(1).len() - ending(dsd_hz, Format::DsdU32)) / 2, want, "{format} from {source} Hz");
    }
}

#[test]
fn a_pause_is_quiet_and_a_dry_ring_has_the_pattern() {
    let wire = Format::DsdU32;
    let mut b = dsd(wire, "dsd256");
    tones(&b, "a", 44_100, 0, 44_100 * 9);
    b.play(&["a"]);
    b.advance(1.0);
    b.engine.pause().unwrap();
    b.settle();
    b.advance(1.5);
    let held = b.status();
    assert_eq!(held.state, State::Paused);
    let words = b.sent(1);
    let x = bits(&words[words.len() - 2 * 176_400..], wire, 0);
    assert!(at(&x, 1000.0, 11_289_600.0).0 < 1e-5 && (x.iter().sum::<f64>() / x.len() as f64).abs() < 1e-4, "the pause is not silent");
    b.engine.resume().unwrap();
    b.settle();
    b.advance(1.0);
    // The silence in the ring and at the target is heard first.
    assert!((0.15..1.0).contains(&(b.status().position_s - held.position_s)));
    // More at once than the ring holds.
    b.assert_no_underrun();
    b.engine.sender().fake().advance(3_000_000_000).unwrap();
    assert!(b.engine.underrun_frames() > 0);
    let words = b.sent(1);
    assert!(words.windows(1000).any(|w| w.iter().all(|w| *w == SILENCE)), "there is no pattern");
    assert!(!words.windows(8).any(|w| w.iter().all(|w| *w == 0)), "zeros are full scale");
}

#[test]
fn dsd_is_a_choice_where_the_dac_takes_it() {
    let pick = |k, n: &str| (k, id(n));
    let mut b = dsd(Format::Dop, "pcm768");
    tones(&b, "a", 44_100, 0, 44_100 * 3);
    let formats = b.engine.dsp_options(FULL).pop().unwrap().1;
    let refused: Vec<_> = formats.iter().filter(|o| o.refused.is_some()).map(|o| o.id).collect();
    assert_eq!(refused, [id("dsd1024"), id("dsd512")], "DoP ends at DSD256");
    b.play(&["a"]);
    b.advance(1.0);
    // The modulator has no say in PCM.
    b.engine.set_dsp(FULL, &[pick(DspKind::Modulator, "simple-2")], Apply::Now).unwrap();
    assert_eq!(b.status().output_rate_hz, Some(705_600));
    b.engine.set_dsp(FULL, &[pick(DspKind::Format, "dsd128")], Apply::Now).unwrap();
    b.settle();
    let s = b.status();
    assert_eq!((s.state, s.play_serial, s.output_rate_hz, s.last_error), (State::Playing, 1, Some(5_644_800), None));
    // The shaper has no say in DSD, and a filter there must be.
    b.engine.set_dsp(FULL, &[pick(DspKind::Shaper, "tpdf")], Apply::NextTrack).unwrap();
    assert!(!b.engine.dsp(FULL).pending);
    match b.engine.set_dsp(FULL, &[pick(DspKind::Filter1x, "none")], Apply::Now) {
        Err(EngineError::OptionRefused(why)) => assert!(why.contains("no filter is chosen for music of 44100 Hz: DSD needs a filter"), "{why}"),
        other => panic!("{other:?}"),
    }
    assert_eq!(b.engine.set_dsp(PLAIN, &[pick(DspKind::Format, "dsd64")], Apply::Now), Err(EngineError::NoSuchOption(DspKind::Format)));
    assert!(b.engine.dsp_options(PLAIN).iter().all(|(k, _)| *k != DspKind::Modulator));
    b.play_out();
    assert_eq!(b.status().last_error, None);
}

/// Every way in which a stream comes to carry something other than music. The way out of each is looked at word by word: zeros,
/// which are silence in PCM, are the loudest there is in DSD.
#[test]
fn no_case_puts_zeros_into_a_dsd_stream() {
    type Case = (&'static str, fn(&mut Bench));
    fn dry(b: &mut Bench) {
        b.engine.sender().fake().advance(2_000_000_000).unwrap();
        assert!(b.engine.underrun_frames() > 0);
    }
    let cases: [Case; 12] = [
        ("start and end", |b| b.play_out()),
        ("paused from the start", |b| {
            b.engine.stop();
            let items = b.items(&["a", "b"]);
            b.engine.set_queue(&items, Some(Start { play: false, ..start("a") })).unwrap();
            b.settle();
            b.advance(1.0);
            b.engine.resume().unwrap();
            b.play_out();
        }),
        ("late DSP", dry),
        ("late DSP in a pause", |b| {
            b.engine.pause().unwrap();
            dry(b);
        }),
        ("pause", |b| {
            b.engine.pause().unwrap();
            b.settle();
            b.advance(1.0);
            b.engine.resume().unwrap();
            b.settle();
            b.advance(0.5);
        }),
        ("a late next track", |b| {
            let gate = Gate::new();
            let f = b.make("late", 1.0, 44_100, 16, 2);
            b.server.route(&path("late"), Reply::After { body: arc(&f.bytes), gate: gate.clone() });
            let items = b.items(&["a", "late"]);
            b.engine.set_queue(&items, None).unwrap();
            while b.engine.waits() == 0 {
                b.engine.sender().fake().advance(20_000_000).unwrap();
                std::thread::sleep(std::time::Duration::from_millis(3));
            }
            b.engine.sender().fake().advance(100_000_000).unwrap();
            gate.open();
            b.settle();
            b.play_out();
        }),
        ("seek and level", |b| {
            b.engine.seek(id("a"), 0.2).unwrap();
            // One that preloads refuses this.
            let _ = b.engine.set_volume(outputs()[1].limits.level(-60.0).unwrap());
            b.settle();
            b.advance(0.5);
        }),
        ("stop", |b| {
            b.engine.stop();
            b.advance(0.5);
        }),
        ("mute", |b| {
            b.engine.mute_and_retire().unwrap();
            b.advance(0.5);
            b.activate(FULL);
        }),
        ("a play given up for another", |b| {
            let items = b.items(&["b"]);
            b.engine.set_queue(&items, Some(start("b"))).unwrap();
            b.engine.sender().fake().advance(100_000_000).unwrap();
            b.settle();
            b.play_out();
        }),
        ("another filter", |b| {
            b.engine.set_dsp(FULL, &[(DspKind::Filter1x, id("kaiser-long"))], Apply::Now).unwrap();
            b.settle();
            b.advance(0.5);
        }),
        ("another DSD", |b| {
            b.engine.set_dsp(FULL, &[(DspKind::Format, id("dsd64"))], Apply::Now).unwrap();
            b.engine.sender().fake().advance(100_000_000).unwrap();
            b.settle();
            b.play_out();
        }),
    ];
    // DSD128: nothing here depends on the rate. One that preloads plays in real time, so its tracks are short, and native DSD will do.
    for (wire, music, preload) in [(Format::DsdU32, u32::MAX, false), (Format::Dop, 0x00FF_FF00, false), (Format::DsdU32, u32::MAX, true)] {
        for (name, case) in &cases {
            // A target that preloads never finds the ring dry, and cannot be paused.
            if preload && (name.starts_with("late DSP") || *name == "pause") {
                continue;
            }
            let mut list = outputs();
            list[1].max_rate_hz = 768_000;
            list[1].dsd = Some(DsdOutput { wire, highest: 256, both_families: true, modulator: "simple-2".into(), direct: false });
            list[1].format = Some("dsd128".into());
            (list[1].preload, list[1].quick_pause) = (preload, wire == Format::Dop);
            let mut b = Bench::new(list);
            b.activate(FULL);
            tones(&b, "a", 44_100, 0, if preload && *name != "a late next track" { 22_050 } else { 88_200 });
            tones(&b, "b", 44_100, 0, if preload { 11_025 } else { 44_100 });
            b.play(&["a", "b"]);
            b.advance(0.3);
            case(&mut b);
            assert_eq!(b.status().last_error, None, "{name}");
            let mut looked_at = 0;
            for n in 1..=b.opened() {
                let words = b.sent(n);
                looked_at += words.len();
                if let Some(i) = words.iter().position(|w| *w as u32 & music == 0) {
                    panic!("{name}, {wire:?}, preload {preload}: word {i} of {} is zero", words.len());
                }
            }
            assert!(looked_at > 50_000, "{name}: only {looked_at} words");
        }
    }
}

#[test]
fn a_dsd_format_names_its_dsd_rates() {
    for wire in [Format::DsdU32, Format::Dop] {
        let b = dsd(wire, "dsd64");
        for o in b.engine.dsp_options(FULL).pop().unwrap().1 {
            let is_dsd = o.id.as_str().starts_with("dsd");
            assert_eq!(o.group, if is_dsd { "DSD" } else { "PCM" });
            assert!(is_dsd || o.rates_hz.iter().all(|r| *r <= 1_536_000), "{o:?}");
            if is_dsd && o.refused.is_none() {
                let n: u32 = o.id.as_str()[3..].parse().unwrap();
                assert_eq!(o.rates_hz, [n * 44_100, n * 48_000], "never the rate of the frames");
            }
        }
    }
}

#[test]
fn a_modulator_that_holds_bits_back_loses_none() {
    for wire in [Format::DsdU32, Format::Dop] {
        let play = |modulator: &str| {
            let mut b = dsd(wire, "dsd64");
            b.engine.set_dsp(FULL, &[(DspKind::Modulator, id(modulator))], Apply::Now).unwrap();
            // The target and the ring take 0.8 s at once: the next track has time to load.
            tones(&b, "a", 44_100, 0, 50_001);
            tones(&b, "b", 44_100, 50_001, 60_001);
            b.play(&["a", "b"]);
            b.play_out();
            assert_eq!((b.status().play_serial, b.status().last_error), (2, None));
            let words = b.sent(1);
            words[..words.len() - ending(2_822_400, wire)].to_vec()
        };
        // The same bits at the same place, to the last one of the music.
        assert_same(&play("late"), &play("simple-2"));
    }
}

/// The loudest moment up to 20 kHz, in dB under a sine at 0 dBFS: as in dsp-seam's `examples/clicks.rs`.
fn loudest(x: &[f64], h: &[f64]) -> f64 {
    let peak = (0..x.len() - h.len()).step_by(h.len() / 60).map(|n| x[n..].iter().zip(h).map(|(x, h)| x * h).sum::<f64>().abs()).fold(0.0, f64::max);
    20.0 * (peak / 0.5).max(1e-12).log10()
}

#[test]
fn a_stream_ends_without_a_click() {
    let rate = 2_822_400.0;
    let n = (8.0 * rate / 20_000.0) as usize | 1;
    let low_pass: Vec<f64> = (0..n)
        .map(|i| {
            let (t, w) = (i as f64 - (n / 2) as f64, TAU * (i as f64 + 0.5) / n as f64);
            let x = TAU * 20_000.0 / rate * t;
            (if t == 0.0 { 1.0 } else { x.sin() / x }) * (0.42 - 0.5 * w.cos() + 0.08 * (2.0 * w).cos()) * 40_000.0 / rate
        })
        .collect();
    // docs/dsp/chain-changes.md: median and worst of 40 ends, -65 and -61 dB, -75 and -63 dB; cut at once -37 and -28, -36 and -27 dB.
    for (wire, modulator, median, worst) in [(Format::DsdU32, "simple-2", -63.0, -58.0), (Format::DsdU32, "seven-pair", -72.0, -58.0), (Format::Dop, "seven-pair", -72.0, -58.0)] {
        let mut b = dsd(wire, "dsd64");
        b.engine.set_dsp(FULL, &[(DspKind::Modulator, id(modulator))], Apply::Now).unwrap();
        let (mut ended, mut cut) = (Vec::new(), Vec::new());
        for trial in 0..20 {
            // 20 ms of music that fades to nothing, then 5 ms and a little more of silence.
            let (music, all) = (882, 882 + 220 + trial * 19);
            let of = |i: usize, c: usize| if i < music { 0.7 * (TAU * (200.0 + 97.0 * (2 * trial + c) as f64) * i as f64 / 44_100.0).sin() * (0.5 + 0.5 * (TAU / 2.0 * i as f64 / music as f64).cos()) } else { 0.0 };
            let samples = (0..2 * all).map(|i| (of(i / 2, i % 2) * 8_388_608.0).round() as i32).collect();
            b.server.ok(&path("a"), &encode_samples(&Spec::new(44_100, 24, 2, all), samples, Lies::default()).bytes);
            let before = if trial == 0 { 0 } else { b.sent(1).len() };
            b.play(&["a"]);
            b.play_out();
            // A hole in the stream would be a click of its own.
            b.assert_no_underrun();
            let words = b.sent(1)[before..].to_vec();
            let (quiet, end) = (64 * (music + 132), 64 * all);
            for c in 0..2 {
                let mut x = bits(&words, wire, c);
                // Behind it the sender goes on with the pattern of silence, and so it does at once if the stream is cut.
                let pattern: Vec<f64> = bits(&vec![SILENCE; 6 * n / 16], Format::DsdU32, 0);
                x.extend(&pattern[..3 * n / 32 * 32]);
                ended.push(loudest(&x[quiet..], &low_pass));
                x.truncate(end);
                x.extend(&pattern[..3 * n / 32 * 32]);
                cut.push(loudest(&x[quiet..], &low_pass));
            }
        }
        ended.sort_by(f64::total_cmp);
        cut.sort_by(f64::total_cmp);
        println!("{wire:?} {modulator}: ended {:.1} / {:.1}, cut {:.1} / {:.1} dB", ended[20], ended[39], cut[20], cut[39]);
        assert!(ended[20] < median && ended[39] < worst, "{wire:?} {modulator}: {:.1} / {:.1} dB", ended[20], ended[39]);
        assert!(cut[20] > -45.0, "the measurement finds a click");
    }
}

/// What the target takes at once when a stream starts must be in the ring by then, whatever the rate and the buffer: else a piece of silence
/// goes out in the middle of the music.
#[test]
fn a_stream_starts_with_all_the_target_takes() {
    for (wire, format) in [(Format::DsdU32, "pcm192"), (Format::DsdU32, "pcm768"), (Format::DsdU32, "dsd64"), (Format::DsdU32, "dsd256"), (Format::Dop, "dsd64")] {
        for rate in [44_100, 48_000] {
            for buffer_ms in [100, 400] {
                let mut list = outputs();
                list[1].max_rate_hz = 768_000;
                list[1].dsd = Some(DsdOutput { wire, highest: 1024, both_families: true, modulator: "simple-2".into(), direct: false });
                list[1].format = Some(format.into());
                let mut b = Bench::with_buffer(list, buffer_ms);
                b.activate(FULL);
                b.track("a", 0.8, rate, 16, 2);
                b.play(&["a"]);
                b.tick();
                assert!(!b.sent(1).is_empty(), "the target has asked");
                b.play_out();
                assert_eq!(b.engine.underrun_frames(), 0, "{wire:?} {format} {rate} Hz, {buffer_ms} ms");
            }
        }
    }
}

/// DSD of the two tones, as a file holds it inside 24-bit frames of `rate`: the markers 05 and FA by turns over 16 bits of each channel.
fn carrier(rate: u32, frames: usize) -> Vec<i32> {
    let mut r = dsp_api::Registry::new();
    dsp_basic::register(&mut r);
    let made = r.modulator("simple-2").unwrap()(&dsp_api::Setup { rate_hz: 16 * rate, bits: 1, channels: 2 }).unwrap();
    let bytes: Vec<Vec<u8>> = made
        .into_iter()
        .enumerate()
        .map(|(c, mut m)| {
            let x: Vec<f64> = (0..16 * frames).map(|n| tone(n, c, 16 * rate)).collect();
            let mut bytes = vec![0; 2 * frames];
            m.process(&x, &mut bytes);
            bytes
        })
        .collect();
    let frame = |n: usize| [0, 1].map(|c: usize| ([0x05, -6][n % 2] << 16) | (bytes[c][2 * n] as i32) << 8 | bytes[c][2 * n + 1] as i32);
    (0..frames).flat_map(frame).collect()
}

fn serve(b: &Bench, name: &str, rate: u32, samples: &[i32]) {
    b.server.ok(&path(name), &encode_samples(&Spec::new(rate, 24, 2, samples.len() / 2), samples.to_vec(), Lies::default()).bytes);
}

/// The bits in the frames of a file.
fn inside(samples: &[i32], channel: usize) -> Vec<f64> {
    samples.iter().skip(channel).step_by(2).flat_map(|s| (0..16).rev().map(move |i| if s >> i & 1 == 1 { 1.0 } else { -1.0 })).collect()
}

/// An output that looks for DSD inside FLAC, at 32 bits and -3 dB.
fn dop_input(change: impl FnOnce(&mut engine_core::OutputConfig)) -> Bench {
    let mut list = outputs();
    let o = &mut list[0];
    (o.max_rate_hz, o.dop_input, o.limits) = (192_000, true, OutputLimits::new(-3.0, -3.0, -3.0).unwrap());
    change(o);
    let level = o.limits.start();
    let mut b = Bench::new(list);
    activate(&mut b.engine, PLAIN, level).unwrap();
    b
}

fn native(highest: u32) -> Option<DsdOutput> {
    Some(DsdOutput { wire: Format::DsdU32, highest, both_families: true, modulator: "simple-2".into(), direct: false })
}

fn streams(b: &Bench) -> Vec<(Format, u32)> {
    b.engine.sender().fake().calls().iter().filter(|c| c.name == "start" && c.result.is_ok()).map(|c| (c.format, c.rate_hz)).collect()
}

#[test]
fn dsd_inside_flac_passes_untouched_and_pcm_stays_pcm() {
    for wire in [Format::DsdU32, Format::Dop] {
        let mut b = dop_input(|o| {
            // The limiter and the correction are for PCM.
            (o.processes, o.source_processes, o.format) = (vec!["limiter".into()], vec!["half-low".into()], Some("follow".into()));
            o.dsd = Some(DsdOutput { wire, direct: true, ..native(64).unwrap() });
        });
        // An odd number of frames: half of the last native word is empty.
        let x = carrier(176_400, 30_001);
        serve(&b, "a", 176_400, &x);
        serve(&b, "c", 176_400, &x[..2 * 20_000]);
        let y = b.track("b", 0.2, 176_400, 24, 2);
        b.play(&["a", "c", "b"]);
        b.play_out();
        assert_eq!(b.status().last_error, None);
        b.assert_no_underrun();
        let frame_hz = if wire == Format::Dop { 176_400 } else { 88_200 };
        assert_eq!(streams(&b), [(wire, frame_hz), (Format::PcmS32, 176_400)]);
        let words = b.sent(1);
        let dsd = 2 * 50_001usize.div_ceil(wire.dsd_bytes() / 2);
        assert_eq!(words.len(), dsd + y.len());
        for channel in 0..2 {
            let mut want = inside(&x, channel);
            want.extend(inside(&x[..2 * 20_000], channel));
            let got = bits(&words[..dsd], wire, channel);
            assert!(got[..want.len()] == want, "{wire:?}: other bits");
            assert!(got[want.len()..].chunks(8).all(|b| b == [-1.0, 1.0, 1.0, -1.0, 1.0, -1.0, -1.0, 1.0]), "{wire:?}: the last word is filled with silence");
        }
        let gain = 0.5 * 10f64.powf(-3.0 / 20.0) * 256.0;
        assert!(words[dsd..].iter().zip(&y).all(|(w, x)| (*w as f64 - *x as f64 * gain).abs() < 2.0), "{wire:?}: the level of PCM");
    }
}

#[test]
fn a_pause_and_a_seek_in_untouched_dsd() {
    for quick_pause in [false, true] {
        let mut b = dop_input(|o| (o.dsd, o.format, o.quick_pause) = (Some(DsdOutput { direct: true, ..native(64).unwrap() }), Some("follow".into()), quick_pause));
        let x = carrier(176_400, 176_400 * 2);
        serve(&b, "a", 176_400, &x);
        b.play(&["a"]);
        b.advance(0.5);
        b.engine.pause().unwrap();
        b.settle();
        b.advance(1.5);
        let held = b.status().position_s;
        b.engine.resume().unwrap();
        b.play_out();
        b.assert_no_underrun();
        let words = b.sent(1);
        let from = words.iter().position(|w| *w == SILENCE).unwrap();
        assert!((from as f64 / 2.0 / 88_200.0 - held).abs() < 0.001, "the place holds where the music stopped");
        let to = from + words[from..].iter().position(|w| *w != SILENCE).unwrap() / 2 * 2;
        let heard = [&words[..from], &words[to..]].concat();
        assert!(bits(&heard, Format::DsdU32, 0) == inside(&x, 0), "a bit is lost or added");
        assert!(words.iter().all(|w| *w != 0), "zeros are full scale");

        b.play(&["a"]);
        b.advance(0.3);
        b.engine.seek(id("a"), 1.5).unwrap();
        b.play_out();
        assert_eq!(b.status().last_error, None);
        let words = b.sent(1);
        let tail = &words[words.len() - 2 * 44_100..];
        assert!(bits(tail, Format::DsdU32, 1) == inside(&x[x.len() / 4 * 3..], 1), "the last half second is the music's");
    }
}

#[test]
fn dsd_inside_flac_becomes_pcm() {
    let rate = 176_400;
    let x = carrier(rate, 100_000);
    let play = |change: &dyn Fn(&mut engine_core::OutputConfig), cuts: &[usize]| {
        let mut b = dop_input(|o| {
            o.limits = OutputLimits::new(-60.0, 0.0, 0.0).unwrap();
            change(o);
        });
        let names = ["a", "b", "c"];
        for (n, w) in cuts.windows(2).enumerate() {
            serve(&b, names[n], rate, &x[2 * w[0]..2 * w[1]]);
        }
        b.play(&names[..cuts.len() - 1]);
        b.play_out();
        b.assert_no_underrun();
        assert_eq!((b.status().last_error, streams(&b).len()), (None, 1));
        (streams(&b)[0], b.sent(1))
    };
    let whole: &[usize] = &[0, 100_000];
    // 0 dBFS of the music is 50 % modulation, which is half of full scale in PCM. The tones are at half of that.
    for (up, words) in [(1, play(&|_| {}, whole)), (4, play(&|o| (o.filter_hires, o.max_rate_hz) = ("kaiser".into(), 705_600), whole))] {
        assert_eq!((words.0, words.1.len()), ((Format::PcmS32, up * rate), 2 * 100_000 * up as usize));
        for (c, hz) in [1000.0, 3000.0].into_iter().enumerate() {
            let y: Vec<f64> = words.1.iter().skip(c).step_by(2).map(|w| *w as f64 / 2_147_483_648.0).collect();
            let edge = 5_000 * up as usize;
            let (size, _) = at(&y[edge..][..rate as usize / 2 * up as usize], hz, (up * rate) as f64);
            assert!((size - 0.25).abs() < 1e-3, "{hz} Hz at {size}");
        }
    }
    // Tracks run into each other: the same words as one file. The correction runs at the first PCM rate.
    let (_, one) = play(&|_| {}, whole);
    assert_same(&play(&|_| {}, &[0, 30_001, 30_050, 100_000]).1, &one);
    let (_, half) = play(&|o| o.source_processes = vec!["half-low".into()], whole);
    assert!(half.iter().zip(&one).all(|(h, o)| (*h as i64 * 2 - *o as i64).abs() <= 2));
    let (_, swapped) = play(&|o| o.source_processes = vec!["swap".into()], &[0, 50_000, 100_000]);
    assert_same(&swapped, &one.chunks_exact(2).flat_map(|f| [f[1], f[0]]).collect::<Vec<_>>());

    // Another filter for the bits: this one is twice as loud, and one that does not exist is refused.
    let (_, loud) = play(&|o| o.dsd_to_pcm = "dsd-matched-6db".into(), whole);
    assert!(loud.iter().zip(&one).all(|(l, o)| (*l as i64 - *o as i64 * 2).abs() <= 2));
    for name in ["dsd-unmatched", "dsd-keep-rate"] {
        assert!(std::panic::catch_unwind(|| drop(dop_input(|o| o.dsd_to_pcm = name.into()))).is_err(), "{name}");
    }

    // Without `dop_input` the file is PCM like any other, and passes as it is.
    let (_, plain) = play(&|o| o.dop_input = false, whole);
    assert_same(&plain, &on_the_wire(&x, 24, 2));
}

#[test]
fn dsd_inside_flac_becomes_dsd_at_another_rate() {
    // The rate of the frames, the DAC's highest DSD, 48 kHz times too, the format, and what goes out.
    for (rate, highest, both_families, format, want) in
        [(176_400u32, 256, true, "dsd64", 2_822_400u32), (176_400, 256, true, "dsd256", 11_289_600), (176_400, 128, true, "follow", 5_644_800), (192_000, 128, true, "follow", 6_144_000), (192_000, 64, false, "dsd64", 2_822_400)]
    {
        let mut b = dop_input(|o| {
            (o.filter, o.filter_hires, o.format) = ("kaiser".into(), "kaiser".into(), Some(format.into()));
            o.limits = OutputLimits::new(-60.0, 0.0, -6.0).unwrap();
            o.dsd = Some(DsdOutput { both_families, ..native(highest).unwrap() });
        });
        let frames = 80_001;
        let x = carrier(rate, frames);
        // In two tracks: no seam.
        serve(&b, "a", rate, &x[..2 * 30_001]);
        serve(&b, "b", rate, &x[2 * 30_001..]);
        b.play(&["a", "b"]);
        assert_eq!(b.status().output_rate_hz, Some(want));
        b.play_out();
        b.assert_no_underrun();
        assert_eq!((b.status().last_error, streams(&b)), (None, vec![(Format::DsdU32, want / 32)]));
        let words = b.sent(1);
        let made = (frames as u64 * want as u64).div_ceil(rate as u64).div_ceil(32) as usize;
        assert_eq!(words.len(), 2 * made + ending(want, Format::DsdU32), "{rate} to {want}");
        for (c, hz) in [1000.0, 3000.0].into_iter().enumerate() {
            let y = bits(&words, Format::DsdU32, c);
            let (size, _) = at(&y[want as usize / 50..][..want as usize / 10], hz, want as f64);
            // The level of the file, less the volume: 0 dBFS is 50 % modulation in both.
            assert!((size - 0.25 * 10f64.powf(-6.0 / 20.0)).abs() < 1e-3, "{rate} to {want}: {hz} Hz at {size}");
        }
    }
}

/// 0.28 s of the tones as DSD inside FLAC, and what goes out.
fn through(change: impl Fn(&mut engine_core::OutputConfig)) -> Vec<i32> {
    let mut b = dop_input(|o| {
        o.limits = OutputLimits::new(-60.0, 0.0, 0.0).unwrap();
        change(o);
    });
    serve(&b, "a", 176_400, &carrier(176_400, 50_000));
    b.play(&["a"]);
    b.play_out();
    assert_eq!(b.status().last_error, None);
    b.sent(1)
}

/// Every filter for the bits keeps the level of a tone, or doubles it where it says so.
#[test]
fn every_filter_makes_pcm_of_dsd_inside_flac() {
    for preset in dsp_from_dsd::PRESETS.iter().filter(|p| !p.conversion.is_empty()) {
        let words = through(|o| o.dsd_to_pcm = preset.name.into());
        assert_eq!(words.len(), 2 * 50_000, "{}", preset.name);
        let y: Vec<f64> = words.iter().step_by(2).map(|w| *w as f64 / 2_147_483_648.0).collect();
        let (size, _) = at(&y[10_000..][..17_640], 1000.0, 176_400.0);
        let want = if preset.gain_6db { 0.5 } else { 0.25 };
        assert!((size / want - 1.0).abs() < 0.01, "{}: {size}", preset.name);
    }
}

#[test]
fn every_filter_makes_other_dsd_of_dsd_inside_flac() {
    let to = |name: &str| {
        let name = name.to_string();
        move |o: &mut engine_core::OutputConfig| {
            (o.filter, o.filter_hires) = ("kaiser".into(), "kaiser".into());
            (o.dsd, o.format, o.dsd_to_dsd) = (native(128), Some("dsd128".into()), name.clone());
        }
    };
    for (name, _, _) in dsp_dsd_to_dsd::options() {
        let y = bits(&through(to(&name)), Format::DsdU32, 0);
        let (size, _) = at(&y[564_480..][..564_480], 1000.0, 5_644_800.0);
        assert!((size / 0.25 - 1.0).abs() < 0.01, "{name}: {size}");
    }
    assert!(std::panic::catch_unwind(|| drop(dop_input(to("dsd-dsd-matched-wide")))).is_err(), "it has one width only");
}

#[test]
fn what_dsd_inside_flac_cannot_do_is_told() {
    let refused = |change: fn(&mut engine_core::OutputConfig)| std::panic::catch_unwind(|| drop(dop_input(change))).is_err();
    fn direct() -> Option<DsdOutput> {
        Some(DsdOutput { direct: true, ..native(64).unwrap() })
    }
    assert!(!refused(|o| o.dsd = direct()));
    assert!(refused(|o| (o.dsd, o.dop_input) = (direct(), false)), "there is nothing it could pass on");
    assert!(refused(|o| (o.dsd, o.limits) = (direct(), OutputLimits::new(-60.0, 0.0, -20.0).unwrap())), "the volume would do nothing");
    assert!(refused(|o| o.format = Some("follow".into())), "the DAC takes no DSD");
    assert!(refused(|o| (o.dsd, o.format, o.dop_input) = (native(64), Some("follow".into()), false)), "every file is PCM then");
    // DSD stays DSD, and at the rate of its bits this correction does not work.
    assert!(refused(|o| (o.dsd, o.format, o.source_processes) = (native(64), Some("follow".into()), vec!["half-low".into()])));

    let mut b = dop_input(|o| (o.dsd, o.format) = (direct(), Some("follow".into())));
    let mut x = carrier(176_400, 176_400);
    serve(&b, "whole", 176_400, &x);
    let trimmed = Item { trim_db: -2.0, ..b.item("whole") };
    b.engine.set_queue(&[trimmed], Some(start("whole"))).unwrap();
    let e = b.until(|s| s.state == State::Stopped).last_error.unwrap();
    assert!(e.code == PlayErrorCode::DspFailed && e.detail.contains("untouched"), "{e:?}");
    // One frame without its marker, in the middle: noise at full scale if it went on.
    x[2 * 100_000] = 0;
    serve(&b, "a", 176_400, &x);
    b.play(&["a"]);
    let e = b.until(|s| s.state == State::Stopped).last_error.unwrap();
    assert!(e.code == PlayErrorCode::DspFailed && e.detail.contains("damaged"), "{e:?}");
    assert!(b.sent(1).iter().all(|w| *w != 0));
}

#[test]
fn a_choice_for_dsd_inside_flac() {
    let mut b = dop_input(|o| {
        (o.filter, o.filter_hires, o.max_rate_hz) = ("kaiser".into(), "kaiser".into(), 705_600);
        o.dsd = native(128);
    });
    let formats = b.engine.dsp_options(PLAIN).pop().unwrap().1;
    assert!(formats.iter().any(|o| o.id == id("follow") && o.refused.is_none()));
    assert!(dsd(Format::DsdU32, "dsd64").engine.dsp_options(FULL).pop().unwrap().1.iter().all(|o| o.id != id("follow")), "only where DSD is looked for");
    serve(&b, "a", 176_400, &carrier(176_400, 176_400 * 3));
    b.play(&["a"]);
    b.advance(0.5);
    assert_eq!(b.status().output_rate_hz, Some(705_600));
    for (kind, name, rate) in [(DspKind::Format, "follow", 5_644_800), (DspKind::Format, "dsd64", 2_822_400), (DspKind::Format, "pcm192", 176_400)] {
        b.engine.set_dsp(PLAIN, &[(kind, id(name))], Apply::Now).unwrap();
        b.settle();
        b.advance(0.2);
        let s = b.status();
        assert_eq!((s.state, s.output_rate_hz, s.last_error), (State::Playing, Some(rate), None), "{name}");
        // A filter for PCM has no say while DSD stays DSD.
        if name != "pcm192" {
            b.engine.set_dsp(PLAIN, &[(DspKind::FilterHires, id("kaiser-long"))], Apply::NextTrack).unwrap();
            assert!(!b.engine.dsp(PLAIN).pending);
        }
    }
    b.play_out();
    assert_eq!(b.status().last_error, None);
}
