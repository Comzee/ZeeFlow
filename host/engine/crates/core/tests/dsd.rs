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
    list[1].dsd = Some(DsdOutput { wire, highest: 1024, modulator: "simple-2".into() });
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
        list[1].dsd = Some(DsdOutput { wire: Format::DsdU32, highest: 1024, modulator: "simple-2".into() });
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
    let cases: [Case; 11] = [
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
        ("another DSD", |b| {
            b.engine.set_dsp(FULL, &[(DspKind::Format, id("dsd64"))], Apply::Now).unwrap();
            b.engine.sender().fake().advance(100_000_000).unwrap();
            b.settle();
            b.play_out();
        }),
    ];
    // One that preloads plays in real time, so its tracks are short, and native DSD will do.
    for (wire, music, preload) in [(Format::DsdU32, u32::MAX, false), (Format::Dop, 0x00FF_FF00, false), (Format::DsdU32, u32::MAX, true)] {
        for (name, case) in &cases {
            // A target that preloads never finds the ring dry, and cannot be paused.
            if preload && (name.starts_with("late DSP") || *name == "pause") {
                continue;
            }
            let mut list = outputs();
            list[1].max_rate_hz = 768_000;
            list[1].dsd = Some(DsdOutput { wire, highest: 256, modulator: "simple-2".into() });
            list[1].format = Some("dsd256".into());
            list[1].preload = preload;
            let mut b = Bench::new(list);
            b.activate(FULL);
            tones(&b, "a", 44_100, 0, 88_200);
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
            // 20 ms of music that fades to nothing, then 5 ms and a little more of silence. A second of silence before it: the target and the
            // ring take 0.8 s at once, and a hole while the track still loads would be a click of its own.
            let (lead, music, all) = (44_100, 882, 882 + 220 + trial * 19);
            let of = |i: usize, c: usize| if i < music { 0.7 * (TAU * (200.0 + 97.0 * (2 * trial + c) as f64) * i as f64 / 44_100.0).sin() * (0.5 + 0.5 * (TAU / 2.0 * i as f64 / music as f64).cos()) } else { 0.0 };
            let samples = std::iter::repeat_n(0, 2 * lead).chain((0..2 * all).map(|i| (of(i / 2, i % 2) * 8_388_608.0).round() as i32)).collect();
            b.server.ok(&path("a"), &encode_samples(&Spec::new(44_100, 24, 2, lead + all), samples, Lies::default()).bytes);
            let before = if trial == 0 { 0 } else { b.sent(1).len() };
            b.play(&["a"]);
            b.play_out();
            b.assert_no_underrun();
            let words = b.sent(1)[before..].to_vec();
            let (quiet, end) = (64 * (lead + music + 132), 64 * (lead + all));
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
