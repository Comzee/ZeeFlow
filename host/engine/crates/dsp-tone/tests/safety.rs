// SPDX-License-Identifier: MIT
//! No setup sends out more than full scale unless told to, and the host's one-channel form is the same thing.
mod common;
use common::*;
use dsp_api::{Kind, Process, Registry};
use dsp_tone::matrix::Matrix;
use dsp_tone::setup::Setup;
use dsp_tone::{all_channels, channels, register};
use std::path::{Path, PathBuf};

fn setup(text: &str) -> Setup {
    Setup::parse(text, Path::new(".")).unwrap()
}
/// Highest steady level of both outputs with a full-scale tone in both inputs, in phase and out of phase.
fn loudest(m: &mut Matrix, rate: u32, tones: &[f64]) -> f64 {
    let n = rate as usize;
    let mut top = 0f64;
    for f in tones {
        for sign in [1.0, -1.0] {
            m.reset();
            let mut l: Vec<f64> = (0..n).map(|i| (omega(*f, rate) * i as f64).sin()).collect();
            let mut r: Vec<f64> = l.iter().map(|x| sign * x).collect();
            m.process_in_place(&mut [&mut l, &mut r]);
            top = l[n / 2..].iter().chain(&r[n / 2..]).fold(top, |a, x| a.max(x.abs()));
        }
    }
    db(top)
}

#[test]
fn boosts_are_taken_off_and_told() {
    for (text, need) in [
        ("pipe in0 > peak f=60 q=4 g=9 > out0\npipe in1 > out1", 9.0),
        ("pipe in0 + in1 > out0\npipe in1 > out1", 6.0206),
        ("options curve=exact\npipe in0 > hshelf f=9000 g=5 > out0\npipe in1 > gain -20dB > out1", 5.0),
        ("options fir=linear\npipe in0 > lshelf f=80 g=7 > out0\npipe in1 > out1", 7.0),
        ("pipe in0 > biquad b0=1 b1=0 b2=0 a0=1 a1=-1.99989 a2=0.9999 > gain -80dB > out0\npipe in1 > out1", 50.0),
    ] {
        let mut m = Matrix::new(&setup(text), 48_000, 2, 2, 0.0).unwrap();
        let h = m.headroom().clone();
        println!("{text:?}: reaches {:.2?}, {:.3} dB taken off", h.reach_db, h.trim_db);
        assert!((h.trim_db + need).abs() < 0.12, "{h:?}");
        assert!(loudest(&mut m, 48_000, &[30.0, 60.0, 1000.0, 15_000.0]) < 0.01);
    }
    let same = "options curve=exact\npipe in0 > peak f=100 q=1 g=-3 > out0\npipe in1 > out1";
    assert_eq!(Matrix::new(&setup(same), 48_000, 2, 2, 0.0).unwrap().headroom().trim_db, 0.0, "a file with its own pre-gain is left alone");
    assert!(Matrix::new(&setup("pipe in0 > gain 90dB > out0"), 48_000, 2, 2, 0.0).is_err());
}

/// A room response has fine structure; a coarse grid would miss its peaks.
#[test]
fn the_peaks_of_a_long_response_are_found() {
    let mut noise = Noise(8);
    let taps: Vec<f64> = (0..20_000).map(|i| 0.1 * noise.next() * (-i as f64 / 5000.0).exp()).collect();
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("safety");
    std::fs::create_dir_all(&dir).unwrap();
    let mut wav = b"RIFF....WAVEfmt \x10\0\0\0\x03\0\x01\0".to_vec();
    wav.extend(48_000u32.to_le_bytes());
    wav.extend((8 * 48_000u32).to_le_bytes());
    wav.extend([8, 0, 64, 0]);
    wav.extend(b"data");
    wav.extend((8 * taps.len() as u32).to_le_bytes());
    wav.extend(taps.iter().flat_map(|t| t.to_le_bytes()));
    std::fs::write(dir.join("room.wav"), wav).unwrap();
    let m = Matrix::new(&Setup::parse("pipe in0 > wav \"room.wav\" > out0", &dir).unwrap(), 48_000, 1, 1, 0.0).unwrap();
    let want = (0..240_000).step_by(7).map(|k| 0.1 * k as f64).map(|f| db(dft(&taps[..20_000], 0, omega(f, 48_000)).norm())).fold(f64::MIN, f64::max);
    println!("found {:.2} dB, a slow search over part of the band {want:.2} dB", m.headroom().reach_db[0]);
    assert!(m.headroom().reach_db[0] > want - 0.3);
}

/// Gain that makes up for a filter must not go out when the filter is switched off.
/// A file that ends while it still rings has peaks as narrow as one over its length: between two bins of a transform twice as long
/// they stand 0.9 dB higher than at either.
#[test]
fn the_peak_of_a_file_cut_short_is_found() {
    let n = 1 << 15;
    let taps: Vec<f64> = (0..n).map(|i| (std::f64::consts::TAU * 3000.25 / n as f64 * i as f64).cos() * 4.0 / n as f64).collect();
    let mut s = setup("pipe in0 > out0\npipe in1 > out1");
    s.pipes[0].stages.push(dsp_tone::setup::Stage::Response(std::sync::Arc::new(dsp_tone::ir::Ir { rate: 48_000, taps, lead: 0 })));
    let m = Matrix::new(&s, 48_000, 2, 2, 0.0).unwrap();
    let [found, straight] = m.headroom().reach_db[..] else { panic!() };
    assert!((found - db(2.0)).abs() < 0.001 && straight.abs() < 1e-9, "{found}, and {straight} beside it");
}

#[test]
fn bypass_is_never_louder_than_full_scale() {
    let mut m = Matrix::new(&setup("pipe in0 > gain 12dB > lshelf f=300 g=-12 > hshelf f=300 g=-12 > out0\npipe in1 > out1"), 48_000, 2, 2, 0.0).unwrap();
    println!("{:?}", m.headroom());
    m.set_filters(false);
    m.reset();
    assert!(loudest(&mut m, 48_000, &[1000.0]) < 1e-9);
}

const APART: &str = "options fir=linear prering=5ms\npipe in0 > peak f=100 q=1 g=5 > out0\npipe in1 > gain -1 > out1\nlevel out0 distance=2m gain=1dB\nlevel out1 distance=2.2m\n";

/// `trim=peaks`: not even the signal made to hit every sample of the response can pass full scale, and it just reaches it.
#[test]
fn no_signal_passes_full_scale_with_trim_peaks() {
    let eq = "lshelf f=100 q=0.7 g=6 > peak f=3000 q=2 g=-5 > hshelf f=9000 g=3";
    for (what, text) in [
        ("apart", format!("pipe in0 > {eq} > out0\npipe in1 > {eq} > delay 1ms > out1")),
        ("as FIR", format!("options fir=linear\npipe in0 > {eq} > out0\npipe in1 > out1")),
        ("middle and side", "pipe 0.5*in0 + 0.5*in1 > lshelf f=80 g=3 > out0 + out1\npipe 0.5*in0 - 0.5*in1 > out0 - out1".to_string()),
        ("cross-feed", "pipe in0 > out0\npipe in1 > out1\ncrossfeed out0 out1 middle=kept".to_string()),
    ] {
        let mut m = Matrix::new(&setup(&format!("options trim=peaks\n{text}")), 44_100, 2, 2, 0.0).unwrap();
        let n = 30_000;
        let answers: Vec<Vec<f64>> = (0..2).map(|ch| {
            let mut x = [vec![0.0; n], vec![0.0; n]];
            x[ch][0] = 1.0;
            m.reset();
            let [a, b] = &mut x;
            m.process_in_place(&mut [a, b]);
            x[0].clone()
        }).collect();
        // Every sample has the sign that pushes the last output of the left channel further up.
        let [mut l, mut r] = [0, 1].map(|ch| (0..n).map(|i| 1f64.copysign(answers[ch][n - 1 - i])).collect::<Vec<f64>>());
        m.reset();
        m.process_in_place(&mut [&mut l, &mut r]);
        let top = l.iter().chain(&r).fold(0.0, |a: f64, v| a.max(v.abs()));
        println!("{what}: trim {:.2} dB, the worst signal reaches {:+.4} dB", m.headroom().trim_db, db(top));
        assert!(db(top) < 1e-4 && db(l[n - 1]) > -2.0);
    }
}

#[test]
fn one_channel_at_a_time_is_the_same_as_both() {
    let s = setup(APART);
    let (parts, trim) = channels(&s, 96_000, 2).unwrap();
    assert!((trim + 6.0).abs() < 0.01, "5 dB in the pipe, 1 dB in the level: {trim}");
    let x = [Noise(1).vec(30_000), Noise(2).vec(30_000)];
    let mut whole = x.clone();
    let [l, r] = &mut whole;
    Matrix::new(&s, 96_000, 2, 2, 0.0).unwrap().process_in_place(&mut [l, r]);
    dsp_tone::output::OutputStage::new(&s, 96_000, 2).unwrap().process(&mut [l, r]);
    let delay = parts[0].delay();
    for ((mut p, mut x), want) in parts.into_iter().zip(x).zip(&whole) {
        assert_eq!(p.delay(), delay, "both channels stay in step");
        x.chunks_mut(701).for_each(|b| p.process(b));
        assert_eq!(&x, want);
    }
    for (mixed, why) in [("pipe in0 > out1\npipe in1 > out0", "mixes"), ("pipe in0 > out0\npipe in1 > out1\ncrossfeed out0 out1", "mixes"), ("loudness out0 out1", "volume"), ("pipe in0 > out0", "silent")] {
        let e = channels(&setup(mixed), 48_000, 2).err().unwrap().0;
        assert!(e.contains(why), "{e}");
    }
}

#[test]
fn setups_are_parts_of_the_registry() {
    let dir: PathBuf = Path::new(env!("CARGO_TARGET_TMPDIR")).join("registry");
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("mine.tone");
    std::fs::write(&file, APART).unwrap();
    let mut r = Registry::new();
    register(&mut r, &[("my-room", &file)]).unwrap();
    assert!(r.about(Kind::Process, "my-room").unwrap().summary.contains("6.0 dB off"));
    for rate_hz in [44_100, 192_000, 768_000] {
        assert_eq!(r.process("my-room").unwrap()(&dsp_api::registry::Setup { rate_hz, bits: 32, channels: 2 }).unwrap().len(), 2);
    }
    assert!(register(&mut r, &[("my-room", &file)]).is_err(), "taken");
    assert!(register(&mut r, &[("my room", &file)]).is_err(), "not a name");
    assert!(register(&mut r, &[("other", &dir.join("none"))]).unwrap_err().0.contains("other"));
}

#[test]
fn a_setup_that_mixes_channels_is_one_part_for_both() {
    let dir: PathBuf = Path::new(env!("CARGO_TARGET_TMPDIR")).join("mixed");
    std::fs::create_dir_all(&dir).unwrap();
    let text = "pipe 0.5*in0 + 0.5*in1 > peak f=2500 q=1 g=4 > out0 + out1\npipe 0.5*in0 - 0.5*in1 > out0 - out1\ncrossfeed out0 out1 middle=kept\nlevel out0 distance=2m\nlevel out1 distance=2.2m";
    let file = dir.join("mixed.tone");
    std::fs::write(&file, text).unwrap();
    let mut r = Registry::new();
    register(&mut r, &[("mixed", &file)]).unwrap();
    let summary = &r.about(Kind::Process, "mixed").unwrap().summary;
    assert!(summary.contains("dB off") && summary.contains("limiter-patient"), "{summary}");
    let make = r.linked_process("mixed").expect("a linked process");
    for rate_hz in [44_100, 768_000] {
        let mut part = make(&dsp_api::registry::Setup { rate_hz, bits: 32, channels: 2 }).unwrap();
        let x = [Noise(1).vec(20_000), Noise(2).vec(20_000)];
        let [mut a, mut b] = x.clone();
        for (a, b) in a.chunks_mut(701).zip(b.chunks_mut(701)) {
            part.process(&mut [a, b]);
        }
        let [mut l, mut r] = x;
        Matrix::new(&setup(text), rate_hz, 2, 2, 0.0).unwrap().process_in_place(&mut [&mut l, &mut r]);
        dsp_tone::output::OutputStage::new(&setup(text), rate_hz, 2).unwrap().process(&mut [&mut l, &mut r]);
        assert!(a == l && b == r, "{rate_hz} Hz: the same as the matrix and the output stage by themselves");
    }
    // Nobody tells a process the volume.
    std::fs::write(&file, "loudness out0 out1").unwrap();
    assert!(register(&mut r, &[("loud", &file)]).unwrap_err().0.contains("volume"));
    assert!(all_channels(&setup("pipe in0 + in1 > out0"), 48_000, 2).err().unwrap().0.contains("silent"));
}

/// 5.1 to stereo is a setup of six channels, four of which end up silent on purpose.
#[test]
fn a_mixdown_is_a_part_for_all_its_channels() {
    let dir: PathBuf = Path::new(env!("CARGO_TARGET_TMPDIR")).join("mixdown");
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("mixdown.tone");
    std::fs::write(&file, "pipe -7.8dB*in0 - -2.6dB*in3 > out0\npipe -7.8dB*in1 > out1\npipe -12.6dB*in2 > out0 + out1\npipe -13.8dB*in4 > out0\npipe -13.8dB*in5 > out1").unwrap();
    let mut r = Registry::new();
    register(&mut r, &[("stereo", &file)]).unwrap();
    let summary = &r.about(Kind::Process, "stereo").unwrap().summary;
    assert!(summary.contains("For 6 channels") && summary.contains("Silent: out2, out3, out4, out5"), "{summary}");
    let make = r.linked_process("stereo").unwrap();
    assert!(make(&dsp_api::registry::Setup { rate_hz: 48_000, bits: 32, channels: 2 }).is_none(), "not for a stereo track");
    let mut part = make(&dsp_api::registry::Setup { rate_hz: 48_000, bits: 32, channels: 6 }).unwrap();
    let mut x: Vec<Vec<f64>> = (0..6).map(|c| (0..100).map(|i| (i == 10 * c) as u8 as f64).collect()).collect();
    part.process(&mut x.iter_mut().map(|v| &mut v[..]).collect::<Vec<_>>());
    assert!((db(x[1][20]) - db(x[1][10]) + 12.6 - 7.8).abs() < 1e-9 && x[0][30] < 0.0 && x[0][10] == 0.0);
    assert!(x[2..].iter().flatten().all(|v| *v == 0.0));
}

#[test]
fn the_test_tone_is_pink_and_takes_turns() {
    for rate in [44_100u32, 192_000] {
        let play = |text: &str, seconds: usize, block: usize| {
            let mut stage = dsp_tone::output::OutputStage::new(&setup(text), rate, 2).unwrap();
            let mut x = [vec![0.7; seconds * rate as usize], vec![0.0; seconds * rate as usize]];
            let [a, b] = &mut x;
            a.chunks_mut(block).zip(b.chunks_mut(block)).for_each(|(a, b)| stage.process(&mut [a, b]));
            x
        };
        let both = play("testtone level=-30dB\nlevel out1 gain=-3dB", 12, 1024);
        let tail = |ch: usize| rms_db(both[ch][2 * rate as usize..].iter().copied());
        println!("{rate}: {:.2} and {:.2} dB", tail(0), tail(1));
        assert!((tail(0) + 30.0).abs() < 0.3 && (tail(0) - tail(1) - 3.0).abs() < 1e-9, "the same noise, at the levels that are to be set");
        assert!(both[0][..rate as usize / 100].iter().all(|v| v.abs() < 1e-6), "it comes up slowly");
        // Equal power in every octave: 125 Hz against 4 kHz, by a band-pass.
        let octave = |hz: f64| {
            let s = dsp_tone::section::Section::new(dsp_tone::section::Kind::BandPass, hz, dsp_tone::section::Width::Octaves(1.0), 0.0).unwrap();
            let mut y = both[0].clone();
            dsp_tone::biquad::Cascade::new(s.design(rate as f64, dsp_tone::section::Curve::Analog).unwrap()).process(&mut y);
            rms_db(y[2 * rate as usize..].iter().copied())
        };
        assert!((octave(125.0) - octave(4000.0)).abs() < 0.7, "{} {}", octave(125.0), octave(4000.0));
        let turns = play("testtone level=-30dB each=1s", 4, 997);
        assert!(turns == play("testtone level=-30dB each=1s", 4, 4096), "blocks do not matter");
        for (second, piece) in (0..4).zip(turns[0].chunks(rate as usize).zip(turns[1].chunks(rate as usize))) {
            let silent = |x: &[f64]| x.iter().all(|v| *v == 0.0);
            assert!(silent(piece.0) == (second % 2 == 1) && silent(piece.1) == (second % 2 == 0), "second {second}");
        }
    }
}

/// A removed boost would give back its trim, at the volume of the moment and without a word: the files count once.
#[test]
fn files_are_read_once_when_a_setup_is_registered() {
    let dir: PathBuf = Path::new(env!("CARGO_TARGET_TMPDIR")).join("once");
    std::fs::create_dir_all(&dir).unwrap();
    let wav = |taps: &[f32]| {
        let mut w = b"RIFF....WAVEfmt \x10\0\0\0\x03\0\x01\0".to_vec();
        w.extend(48_000u32.to_le_bytes());
        w.extend((4 * 48_000u32).to_le_bytes());
        w.extend([4, 0, 32, 0]);
        w.extend(b"data");
        w.extend((4 * taps.len() as u32).to_le_bytes());
        w.extend(taps.iter().flat_map(|t| t.to_le_bytes()));
        w
    };
    let write = |name: &str, what: &[u8]| std::fs::write(dir.join(name), what).unwrap();
    let files = || {
        write("eq.txt", b"Preamp: -1 dB\nFilter 1: ON PK Fc 100 Hz Gain 9 dB Q 1");
        write("room.wav", &wav(&[0.9, 0.2, -0.1]));
        write("dac.txt", b"20 0\n1000 0\n20000 -3");
        write("target.txt", b"20 0\n1000 0\n20000 -1");
    };
    let stages = "eq \"eq.txt\" > wav \"room.wav\"";
    let rest = "correct out0 out1 \"dac.txt\" target=\"target.txt\"";
    write("apart.tone", format!("options expand=yes\npipe in0 > {stages} > out0\npipe in1 > {stages} > out1\n{rest}").as_bytes());
    write("mixed.tone", format!("options expand=yes\npipe in0 + in1 > {stages} > out0 + out1\n{rest}").as_bytes());
    let play = |r: &Registry| {
        let s = dsp_api::registry::Setup { rate_hz: 96_000, bits: 32, channels: 2 };
        let mut apart = Noise(3).vec(30_000);
        r.process("apart").unwrap()(&s).unwrap()[0].process(&mut apart);
        let (mut a, mut b) = (Noise(1).vec(30_000), Noise(2).vec(30_000));
        r.linked_process("mixed").unwrap()(&s).unwrap().process(&mut [&mut a, &mut b]);
        (apart, a, b)
    };
    let names = [("apart", dir.join("apart.tone")), ("mixed", dir.join("mixed.tone"))];
    let names = names.each_ref().map(|(n, p)| (*n, p.as_path()));
    files();
    let mut r = Registry::new();
    register(&mut r, &names).unwrap();
    let before = play(&r);
    assert!(before.0.iter().any(|x| x.abs() > 0.01));

    write("eq.txt", b"Preamp: 0 dB\nFilter 1: ON PK Fc 100 Hz Gain -9 dB Q 1");
    write("room.wav", &wav(&[0.1]));
    write("dac.txt", b"20 6\n1000 0\n20000 6");
    std::fs::remove_file(dir.join("target.txt")).unwrap();
    assert!(play(&r) == before, "changed and vanished files have no effect on what is registered");

    // The next start of the program sees them: one is missing, and that is said.
    assert!(register(&mut Registry::new(), &names).unwrap_err().0.contains("target.txt"));
    write("target.txt", b"20 0\n20000 0");
    let mut next = Registry::new();
    register(&mut next, &names).unwrap();
    assert!(play(&next) != before);
}
