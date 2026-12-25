// SPDX-License-Identifier: MIT
//! Every filter, dither and modulator the program has, as the player core uses it: made at the highest rate it offers for music of 44.1 and
//! 96 kHz, fed one second of a tone, and measured. A part that says it offers a rate must work there.

use dsp_api::{Group, Kind, Registry, Setup};
use std::time::Instant;

fn tone(n: usize, rate: u32) -> f64 {
    0.25 * (std::f64::consts::TAU * 1000.0 * n as f64 / rate as f64).sin()
}

/// What makes a change in DSD possible without a seam: every modulator can go back to where it was, at any byte, and gives the same bits again.
#[test]
fn every_modulator_can_go_back() {
    let r = zeeflow_host::parts();
    for name in r.names(Kind::Modulator) {
        let Some(mut two) = [2_822_400, 11_289_600, 45_158_400].iter().find_map(|hz| r.modulator(&name).unwrap()(&Setup { rate_hz: *hz, bits: 1, channels: 2 })) else { continue };
        let (mut other, m) = (two.remove(1), &mut two[0]);
        // Loud enough now and then to make it stumble.
        let x: Vec<f64> = (0..1 << 17).map(|n| (n as f64 * 1e-3).sin() * if n % 50_000 < 2000 { 1.6 } else { 0.7 }).collect();
        let (mut place, mut bits, mut again) = (dsp_api::Kept::default(), vec![0u8; x.len() / 8], vec![0u8; x.len() / 8]);
        assert!(!m.restore(&place), "{name}: nothing is kept yet");
        let mut done = 0;
        for piece in [8, 1000, 8000, 40_000, 3 * 8, 2048] {
            m.process(&x[done..done + piece], &mut bits);
            done += piece;
            assert!(m.save(&mut place), "{name} cannot keep its state");
            m.process(&x[done..], &mut bits);
            // Another one of its kind goes on in its place as well.
            for m in [&mut **m, &mut *other] {
                assert!(m.restore(&place), "{name}");
                m.process(&x[done..], &mut again);
                assert!(bits[..(x.len() - done) / 8] == again[..(x.len() - done) / 8], "{name}: other bits from sample {done} on");
            }
            assert!(m.restore(&place));
        }
    }
}

/// docs/sound-settings.md says why these. A new part takes the place of one of them, or stands beside them without the mark.
#[test]
fn one_start_is_recommended_for_each_choice() {
    let r = zeeflow_host::parts();
    let marked = |kind, hires| r.names(kind).into_iter().filter(|n| r.about(kind, n).is_some_and(|a| a.is_recommended(hires))).collect::<Vec<_>>();
    assert_eq!(marked(Kind::Filter, false), ["deep-linear"]);
    assert_eq!(marked(Kind::Filter, true), ["bell-gentle-linear"]);
    assert_eq!(marked(Kind::Quantiser, false), ["triangular"]);
    assert_eq!(marked(Kind::Modulator, false), ["seven-pair"]);
    assert_eq!(marked(Kind::Process, false), ["limiter-patient"]);
}

/// The rate it goes up to, or `None` when it has nothing for this music.
fn works(r: &Registry, name: &str, source_hz: u32) -> Option<u32> {
    let about = r.about(Kind::Filter, name);
    if about.is_some_and(|a| if source_hz > 48_000 { !a.for_hires } else { !a.for_1x }) {
        return None;
    }
    let offers = about.and_then(|a| a.offers.clone());
    let began = Instant::now();
    let (up, mut filter) = [16, 8, 4, 2].into_iter().filter(|up| source_hz * up <= 768_000).find_map(|up| {
        let says = offers.as_ref().map(|o| o(source_hz, source_hz * up));
        let made = if says == Some(false) { None } else { r.filter(name).unwrap()(source_hz, source_hz * up, 2) };
        assert!(says != Some(true) || made.is_some(), "{name} says it offers {source_hz} to {} Hz, and does not", source_hz * up);
        Some((up as usize, made?.remove(1)))
    })?;
    let design = began.elapsed();
    let rate = source_hz * up as u32;
    let input: Vec<f64> = (0..source_hz as usize).map(|n| tone(n, source_hz)).collect();
    let mut out = Vec::new();
    for block in input.chunks(1764) {
        filter.process(block, &mut out);
    }
    filter.flush(&mut out);
    let out = &out[filter.delay().round() as usize..];
    assert!(out.len() >= input.len() * up, "{name}, {source_hz} Hz: {} samples of {}", out.len(), input.len() * up);
    let middle = rate as usize / 4..rate as usize * 3 / 4;
    let level = (out[middle.clone()].iter().map(|x| x * x).sum::<f64>() / middle.len() as f64 * 2.0).sqrt();
    assert!((level / 0.25 - 1.0).abs() < 0.01, "{name}, {source_hz} Hz: a tone of 0.25 comes out as {level}");
    println!("{name:28} {source_hz:6} to {rate:6} Hz, made in {design:.0?}");
    Some(rate)
}

#[test]
fn every_filter_works_where_it_says() {
    let r = zeeflow_host::parts();
    for name in r.names(Kind::Filter) {
        let rates = [44_100, 96_000].map(|s| works(&r, &name, s));
        assert!(rates.iter().any(Option::is_some), "{name} has nothing for any music");
    }
}

/// A DAC's limit asks for a lower rate, one rate for all music for the other family. The core gives music there to whoever says yes.
#[test]
fn every_filter_goes_down_and_across_where_it_says() {
    let r = zeeflow_host::parts();
    let mut said = 0;
    for name in r.names(Kind::Filter) {
        let about = r.about(Kind::Filter, &name).unwrap();
        for (source_hz, output_hz) in [(48_000, 705_600), (96_000, 48_000), (192_000, 44_100)] {
            if !(if source_hz > 48_000 { about.for_hires } else { about.for_1x }) || !about.offers.as_ref().unwrap()(source_hz, output_hz) {
                continue;
            }
            said += 1;
            let mut filter = r.filter(&name).unwrap()(source_hz, output_hz, 1).unwrap_or_else(|| panic!("{name}: {source_hz} to {output_hz} Hz")).remove(0);
            let input: Vec<f64> = (0..source_hz as usize / 4).map(|n| tone(n, source_hz)).collect();
            let (mut out, frames) = (Vec::new(), output_hz as usize / 4);
            input.chunks(1764).for_each(|block| filter.process(block, &mut out));
            filter.flush(&mut out);
            let out = &out[filter.delay().round() as usize..];
            assert!(out.len() >= frames, "{name}, {source_hz} to {output_hz} Hz: {} samples of {frames}", out.len());
            let middle = &out[frames / 5 * 2..frames / 5 * 3];
            let level = (middle.iter().map(|x| x * x).sum::<f64>() / middle.len() as f64 * 2.0).sqrt();
            assert!((level / 0.25 - 1.0).abs() < 0.01, "{name}, {source_hz} to {output_hz} Hz: a tone of 0.25 comes out as {level}");
        }
    }
    assert!(said > 150, "only {said} ways");
}

/// The player shows these rates, so each must be one the filter can be made for.
#[test]
fn every_offered_rate_can_be_made() {
    let r = zeeflow_host::parts();
    for name in r.names(Kind::Filter) {
        let about = r.about(Kind::Filter, &name).unwrap_or_else(|| panic!("{name} has no description"));
        assert_ne!(about.group, Group::Other, "{name} is in no group");
        let offers = about.offers.clone().unwrap_or_else(|| panic!("{name} does not say what it offers"));
        for source_hz in [44_100, 48_000, 88_200, 192_000] {
            for output_hz in [2, 4, 8, 16].map(|up| source_hz * up).into_iter().filter(|hz| *hz <= 768_000 && offers(source_hz, *hz)) {
                assert!(r.filter(&name).unwrap()(source_hz, output_hz, 1).is_some_and(|f| f.len() == 1), "{name}: {source_hz} to {output_hz} Hz");
            }
        }
    }
}

#[test]
fn every_dither_works_where_it_says() {
    let r = zeeflow_host::parts();
    for name in r.names(Kind::Quantiser) {
        let offers = r.about(Kind::Quantiser, &name).and_then(|a| a.offers.clone());
        let mut some = false;
        for rate_hz in [44_100, 48_000, 96_000, 192_000, 352_800, 768_000] {
            let made = r.quantiser(&name).unwrap()(&Setup { rate_hz, bits: 24, channels: 2 });
            assert_eq!(offers.as_ref().map(|o| o(rate_hz, rate_hz)).unwrap_or(made.is_some()), made.is_some(), "{name} at {rate_hz} Hz");
            let Some(mut made) = made else { continue };
            some = true;
            let input: Vec<f64> = (0..rate_hz as usize / 5).map(|n| tone(n, rate_hz)).collect();
            let mut words = vec![0; input.len()];
            made[1].process(&input, &mut words);
            assert!(words.iter().all(|w| w & 0xFF == 0), "{name}: more than 24 bits");
            let error = words.iter().zip(&input).map(|(w, x)| (*w as f64 / 2f64.powi(31) - x).abs()).fold(0.0, f64::max);
            assert!(error < 1e-3, "{name} at {rate_hz} Hz is off by {error}");
        }
        assert!(some, "{name} works at no rate");
    }
}

/// Processes that change quiet music on purpose, such as a gain or an equaliser: put the name of yours here. Every other one, a
/// limiter for example, must leave quiet music alone.
const CHANGES_QUIET_MUSIC: &[&str] = &[
    "declip-adaptive-half", // makes room for the peaks: half the level, always
    // Low-passes: even a quiet tone that starts at once has something above their edge. dsp-source-care has their curves.
    "wall18-linear", "wall18-minimum", "edge20-linear", "edge20-minimum", "soft30", "soft40", "soft50", "slope30", "slope40", "slope50", "band2x", "band4x", "band8x",
    // Ways to a headphone: reflections, the plain sound at the level of its partner, a voice in the middle 0.4 dB softer. `speakers-30` itself leaves it as it is.
    "speakers-30-room", "speakers-30-off", "speakers-30-timed", "speakers-30-timed-room",
];

#[test]
fn every_process_that_changes_music_works() {
    let r = zeeflow_host::parts();
    for name in CHANGES_QUIET_MUSIC {
        assert!(r.names(Kind::Process).iter().any(|n| n == name), "{name} is in CHANGES_QUIET_MUSIC, but is no process of the program");
        let mut some = false;
        for rate_hz in [44_100, 192_000, 768_000] {
            let setup = Setup { rate_hz, bits: 24, channels: 2 };
            let mut left: Vec<f64> = (0..rate_hz as usize / 5).map(|n| tone(n, rate_hz)).collect();
            let mut right = left.clone();
            if let Some(make) = r.linked_process(name) {
                let Some(mut p) = make(&setup) else { continue };
                left.chunks_mut(1000).zip(right.chunks_mut(1000)).for_each(|(l, r)| p.process(&mut [l, r]));
            } else {
                let Some(mut made) = r.process(name).unwrap()(&setup) else { continue };
                assert_eq!(made.len(), 2, "{name} at {rate_hz} Hz: one object for each channel");
                left.chunks_mut(1000).for_each(|b| made[0].process(b));
                right.chunks_mut(1000).for_each(|b| made[1].process(b));
            }
            some = true;
            assert!(left.iter().chain(&right).all(|x| x.is_finite()), "{name} at {rate_hz} Hz makes something that is no number");
        }
        assert!(some, "{name} works at no rate");
    }
}

/// The volume that keeps bass and treble: at every rate the program can meet, more bass when it is soft, and no sample over the ceiling when it jumps up.
#[test]
fn the_volume_with_loudness_works_at_every_rate() {
    let make = zeeflow_host::parts().volume_stage().expect("the program has one");
    assert!(make(&Setup { rate_hz: 22_050, bits: 0, channels: 2 }).is_none());
    for rate_hz in [32_000, 44_100, 48_000, 88_200, 96_000, 176_400, 192_000, 352_800, 384_000, 705_600, 768_000, 11_289_600, 12_288_000] {
        let mut channels = make(&Setup { rate_hz, bits: 0, channels: 2 }).unwrap_or_else(|| panic!("refused at {rate_hz} Hz"));
        assert_eq!(channels.len(), 2);
        for stage in &mut channels {
            let level = |volume_db| dsp_api::Level { volume_db, reference_db: Some(-3.0), ceiling_db: 0.0 };
            // A bass tone of 30 Hz at full scale, 30 dB under the right volume, then all of it at once.
            let n = rate_hz as usize / 5;
            let mut y: Vec<f64> = (0..2 * n).map(|i| (std::f64::consts::TAU * 30.0 * i as f64 / rate_hz as f64).sin()).collect();
            stage.jump(level(-33.0));
            stage.process(&mut y[..n]);
            let soft = 20.0 * y[n / 2..n].iter().fold(0.0f64, |m, x| m.max(x.abs())).log10();
            assert!((-33.0 + 14.0..-33.0 + 16.0).contains(&soft), "{rate_hz} Hz: {soft} dBFS");
            stage.set(level(0.0));
            stage.process(&mut y[n..]);
            let loud = y.iter().fold(0.0f64, |m, x| m.max(x.abs()));
            assert!(loud <= 1.0 && stage.now().gain == 1.0, "{rate_hz} Hz: {loud}");
        }
    }
}

#[test]
fn every_process_leaves_quiet_music_alone() {
    let r = zeeflow_host::parts();
    for name in r.names(Kind::Process).into_iter().filter(|n| !CHANGES_QUIET_MUSIC.contains(&n.as_str())) {
        for rate_hz in [44_100, 192_000, 768_000] {
            let setup = Setup { rate_hz, bits: 24, channels: 2 };
            // A fifth of a second behind the delay, however long that is.
            let music = |delay: usize| -> Vec<f64> { (0..rate_hz as usize / 5 + delay).map(|n| tone(n, rate_hz)).collect() };
            let (input, out, delay) = if let Some(make) = r.linked_process(&name) {
                let mut p = make(&setup).expect(&name);
                let input = music(p.delay());
                let (mut left, mut out) = (input.clone(), input.clone());
                left.chunks_mut(1000).zip(out.chunks_mut(1000)).for_each(|(l, r)| p.process(&mut [l, r]));
                assert_eq!(left, out, "{name}");
                (input, out, p.delay())
            } else {
                let mut p = r.process(&name).unwrap()(&setup).expect(&name).remove(1);
                let input = music(p.delay());
                let mut out = input.clone();
                out.chunks_mut(1000).for_each(|b| p.process(b));
                (input, out, p.delay())
            };
            let error = out[delay..].iter().zip(&input).map(|(y, x)| (y - x).abs()).fold(0.0, f64::max);
            assert!(error < 1e-9, "{name} at {rate_hz} Hz is off by {error}, or its delay is not {delay}. If it changes music on purpose, add it to CHANGES_QUIET_MUSIC");
        }
    }
}

/// The size of the part of `x` at 1 kHz.
fn size(x: &[f64], rate: f64) -> f64 {
    let n = x.len() as f64;
    let (s, c) = x.iter().enumerate().fold((0.0, 0.0), |(s, c), (i, x)| {
        let (w, a) = (1.0 - (std::f64::consts::TAU * i as f64 / n).cos(), std::f64::consts::TAU * 1000.0 * i as f64 / rate);
        (s + x * w * a.sin(), c + x * w * a.cos())
    });
    2.0 * f64::hypot(s, c) / n
}

#[test]
fn every_modulator_makes_half_modulation_of_full_scale() {
    let r = zeeflow_host::parts();
    let names = r.names(Kind::Modulator);
    assert!(!names.is_empty());
    for name in names {
        let offers = r.about(Kind::Modulator, &name).and_then(|a| a.offers.clone());
        for rate_hz in [2_822_400, 12_288_000, 45_158_400] {
            let made = r.modulator(&name).unwrap()(&Setup { rate_hz, bits: 1, channels: 2 });
            assert_eq!(offers.as_ref().map(|o| o(rate_hz, rate_hz)).unwrap_or(made.is_some()), made.is_some(), "{name} at {rate_hz} Hz");
            let Some(mut made) = made else { continue };
            // 20 ms, in the blocks the core uses.
            let input: Vec<f64> = (0..(rate_hz / 50) as usize / 32 * 32).map(|n| tone(n, rate_hz)).collect();
            let mut bytes = vec![0; input.len() / 8];
            for (x, y) in input.chunks(3200).zip(bytes.chunks_mut(400)) {
                made[1].process(x, y);
            }
            let bits = bits(&bytes);
            // Then a pause, and full scale: no word may be zeros, the loudest there is.
            for x in [0.0, 1.0, -1.0] {
                for _ in 0..20 {
                    made[1].process(&[x; 3200], &mut bytes[..400]);
                    assert!(bytes[..400].windows(4).all(|w| w != [0; 4]), "{name} at {rate_hz} Hz makes zeros of {x}");
                }
            }
            let level = size(&bits, rate_hz as f64);
            assert!((level / 0.125 - 1.0).abs() < 0.01, "{name} at {rate_hz} Hz: a tone of 0.25 comes out as {level}");
        }
    }
}

/// As +1 and -1, in the order of time.
fn bits(bytes: &[u8]) -> Vec<f64> {
    bytes.iter().flat_map(|b| (0..8).rev().map(move |i| if b >> i & 1 == 1 { 1.0 } else { -1.0 })).collect()
}

/// The loudest moment up to 20 kHz, in dB under a sine at 0 dBFS, as in dsp-seam's `examples/clicks.rs`.
fn loudest(bytes: &[u8], low_pass: &[f64]) -> f64 {
    let x = bits(bytes);
    let peak = (0..x.len() - low_pass.len()).step_by(low_pass.len() / 60).map(|n| x[n..].iter().zip(low_pass).map(|(x, h)| x * h).sum::<f64>().abs()).fold(0.0, f64::max);
    20.0 * (peak / 0.5).max(1e-12).log10()
}

#[test]
fn every_modulator_says_its_rates_and_its_group() {
    let r = zeeflow_host::parts();
    let mut titles = std::collections::HashSet::new();
    for name in r.names(Kind::Modulator) {
        let about = r.about(Kind::Modulator, &name).unwrap_or_else(|| panic!("{name} has no description"));
        assert!(about.group != Group::Other, "{name} is in no group");
        assert!(titles.insert(about.title.clone()), "two are called {:?}", about.title);
        let offers = about.offers.clone().unwrap_or_else(|| panic!("{name} does not say what it offers"));
        let mut some = false;
        for rate_hz in [64, 128, 256, 512, 1024].into_iter().flat_map(|n| [n * 44_100, n * 48_000]) {
            let made = r.modulator(&name).unwrap()(&Setup { rate_hz, bits: 1, channels: 2 });
            assert_eq!(offers(rate_hz, rate_hz), made.is_some(), "{name} at {rate_hz} Hz");
            some |= made.is_some();
        }
        assert!(some, "{name} works at no rate");
    }
}

/// The core takes `delay` bits off the start and fetches as many at the end, so a wrong one loses music. And neither the change from the
/// pattern of silence to the modulator nor the one back is to be heard: docs/dsp/chain-changes.md.
#[test]
fn every_modulator_says_its_delay_and_begins_and_ends_quietly() {
    use std::f64::consts::TAU;
    const PATTERN: u8 = dsp_seam::SILENCE_BYTE;
    let r = zeeflow_host::parts();
    for rate_hz in [2_822_400u32, 11_289_600, 45_158_400] {
        let rate = rate_hz as f64;
        let ms = rate_hz as usize / 1000 / 8 * 8;
        let n = (8.0 * rate / 20_000.0) as usize | 1;
        let low_pass: Vec<f64> = (0..n)
            .map(|i| {
                let (t, w) = (i as f64 - (n / 2) as f64, TAU * (i as f64 + 0.5) / n as f64);
                let x = TAU * 20_000.0 / rate * t;
                (if t == 0.0 { 1.0 } else { x.sin() / x }) * (0.42 - 0.5 * w.cos() + 0.08 * (2.0 * w).cos()) * 40_000.0 / rate
            })
            .collect();
        for name in r.names(Kind::Modulator) {
            let Some(mut made) = r.modulator(&name).unwrap()(&Setup { rate_hz, bits: 1, channels: 1 }) else { continue };
            let m = &mut *made[0];
            let (delay, what) = (m.delay(), format!("{name} at {rate_hz} Hz"));
            assert!(delay.is_multiple_of(32), "{what}: {delay}");

            // Where a tone of 15 kHz comes out.
            let len = 10 * ms;
            let wave = |i: usize| TAU * 15_000.0 * i as f64 / rate;
            let mut out = vec![0; (len + delay) / 8];
            m.process(&(0..len + delay).map(|i| 0.25 * wave(i).sin()).collect::<Vec<_>>(), &mut out);
            let (s, c) = bits(&out)[delay..].iter().enumerate().fold((0.0, 0.0), |(s, c), (i, b)| {
                let w = 1.0 - (TAU * i as f64 / len as f64).cos();
                (s + b * w * wave(i).sin(), c + b * w * wave(i).cos())
            });
            let late = -f64::atan2(c, s) / wave(1);
            assert!(late.abs() < 0.1, "{what}: its delay is {late:.2} bits more than the {delay} it says");

            // Silence, right from the start.
            m.reset();
            let mut out = vec![PATTERN; 3 * n / 8 + (5 * ms + n) / 8];
            let begins = 3 * n / 8;
            m.process(&vec![0.0; (out.len() - begins) * 8], &mut out[begins..]);
            let start = loudest(&out, &low_pass);
            assert!(start < -60.0, "{what} begins with {start:.1} dB");

            // Music that fades to nothing, some silence, and the end, against a cut at the same place.
            let ending = dsp_seam::end_bytes(rate_hz).next_multiple_of(4);
            let (mut ended, mut cut) = (f64::NEG_INFINITY, f64::NEG_INFINITY);
            for trial in 0..4 {
                m.reset();
                let (music, quiet) = (10 * ms, 3 * ms + trial * 1237 / 8 * 8);
                let fades = |i: usize| 0.7 * (wave(i) / 50.0 * (trial + 1) as f64).sin() * (0.5 + 0.5 * (TAU / 2.0 * i as f64 / music as f64).cos());
                let input: Vec<f64> = (0..music + quiet + delay).map(|i| if i < music { fades(i) } else { 0.0 }).collect();
                let last = input.len() / 8;
                let mut out = vec![PATTERN; last + ending + 3 * n / 8];
                m.process(&input, &mut out[..last]);
                let from = (music + delay + ms) / 8;
                cut = cut.max(loudest(&[&out[from..last], &vec![PATTERN; 3 * n / 8]].concat(), &low_pass));
                dsp_seam::end_dsd(m, rate_hz, &mut out[last..last + ending]);
                ended = ended.max(loudest(&out[from..], &low_pass));
            }
            println!("{what:40} delay {delay:4}, begins {start:6.1} dB, ends {ended:6.1} dB, cut {cut:6.1} dB");
            assert!(ended < -55.0 && ended < cut - 20.0, "{what} ends with {ended:.1} dB, cut {cut:.1} dB");
        }
    }
}

#[test]
fn the_step_to_dsd_is_exact() {
    let r = zeeflow_host::parts();
    for (source_hz, from_hz, base) in [(44_100, 705_600, 44_100), (192_000, 768_000, 48_000)] {
        for n in [64, 128, 256, 512, 1024] {
            let mut step = r.dsd_step().unwrap()(source_hz, from_hz, n * base, 2).unwrap().remove(1);
            let input: Vec<f64> = (0..from_hz as usize / 20).map(|i| tone(i, from_hz)).collect();
            let mut out = Vec::new();
            input.chunks(3528).for_each(|c| step.process(c, &mut out));
            step.flush(&mut out);
            let up = (n * base / from_hz) as usize;
            let out = &out[step.delay().round() as usize..][..input.len() * up];
            let worst = (out.len() / 4..out.len() * 3 / 4).map(|i| (out[i] - tone(i, n * base)).abs()).fold(0.0, f64::max);
            // Its middle may lie between two DSD samples: half of one early or late is nothing, 0.2 us at most.
            let half = 0.25 * std::f64::consts::TAU * 1000.0 * 0.5 / (n * base) as f64;
            assert!(worst < half * 1.001 + 1e-9, "DSD{n} from {source_hz} Hz is off by {worst}");
        }
    }
}

#[test]
fn a_tone_setup_with_a_mistake_says_where() {
    let folder = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"));
    std::fs::write(folder.join("good.tone"), "pipe in0 > peak f=100 q=1 g=5.8 > out0\npipe in1 > out1\n").unwrap();
    std::fs::write(folder.join("bad.tone"), "pipe in0 > peek f=100 > out0\n").unwrap();
    std::fs::write(folder.join("mixed.tone"), "pipe 0.5*in0 + 0.5*in1 > out0 + out1\n").unwrap();
    let add = |name: &str, file: &str| zeeflow_host::add_tone(&mut zeeflow_host::parts(), &[(name.into(), file.into())], folder);
    assert!(add("x", "mixed.tone").is_ok(), "one process for both channels");
    let lines = add("my-room", "good.tone").unwrap();
    assert!(lines.len() == 1 && lines[0].starts_with("my-room: ") && lines[0].contains("dB off"), "{lines:?}");
    for (name, file, why) in [("x", "bad.tone", "peek"), ("x", "missing.tone", "missing.tone"), ("limiter", "good.tone", "limiter")] {
        let e = add(name, file).unwrap_err();
        assert!(e.contains(why), "{file}: {e}");
    }
}

/// Every name of every crate is in the program's list, once. The one that is not: `periodic-16m` begins at 64 times the source, above the
/// highest rate a filter is asked for here.
#[test]
fn nothing_the_crates_offer_is_missing() {
    let all = zeeflow_host::parts();
    let convolver: dsp_api::registry::Convolver = std::sync::Arc::new(dsp_convolver::resamplers);
    let mut high = Registry::new();
    dsp_interpolate::register_high_rate(&mut high);
    let mut care = Registry::new();
    dsp_source_care::register(&mut care, &convolver);
    let mut source = Registry::new();
    dsp_source_care::register_source(&mut source);
    for (r, kind) in [(&care, Kind::Filter), (&care, Kind::Process), (&source, Kind::Process)] {
        assert!(r.names(kind).iter().all(|n| all.has(kind, n)));
    }
    for name in high.names(Kind::Filter) {
        let offers = high.about(Kind::Filter, &name).unwrap().offers.clone().unwrap();
        assert!(!all.has(Kind::Filter, &name) && [44_100, 48_000, 96_000, 192_000].iter().all(|s| !(1..=16).any(|up| offers(*s, s * up))), "{name}");
    }
    // Every crate in the folder that has a `register` is one the program calls. DSD sources have a list of their own: `dsd_to_pcm`, `dsd_to_dsd`.
    let crates = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let ours = std::fs::read_to_string(crates.join("zeeflow-host/src/lib.rs")).unwrap();
    for folder in std::fs::read_dir(crates).unwrap() {
        let name = folder.unwrap().file_name().into_string().unwrap();
        let code = std::fs::read_to_string(crates.join(&name).join("src/lib.rs")).unwrap_or_default();
        if name.starts_with("dsp-") && code.contains("pub fn register(") && !["dsp-from-dsd", "dsp-dsd-to-dsd"].contains(&name.as_str()) {
            assert!(ours.contains(&format!("{}::register(", name.replace('-', "_"))), "{name} is not in the program");
        }
    }
}

/// Both ways up to a DSD rate that `host.dsd_step` names.
#[test]
fn both_steps_to_dsd_keep_the_level() {
    for (name, method, _) in dsp_dsd_rate::options() {
        let mut r = zeeflow_host::parts();
        zeeflow_host::set_dsd_step(&mut r, method);
        let mut step = r.dsd_step().unwrap()(44_100, 705_600, 11_289_600, 1).unwrap().remove(0);
        let mut out = Vec::new();
        step.process(&(0..35_280).map(|i| tone(i, 705_600)).collect::<Vec<_>>(), &mut out);
        step.flush(&mut out);
        let level = size(&out[56_448..508_032], 11_289_600.0);
        assert!((level / 0.25 - 1.0).abs() < 1e-6, "{name}: {level}");
    }
}
