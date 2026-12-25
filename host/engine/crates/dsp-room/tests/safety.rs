// SPDX-License-Identifier: MIT
//! Nothing that comes in, however broken, may make anything loud: the first tests that were written for this crate's output.

mod common;

use common::{MODES, RATE, Random, Room, folder, measured, responses_apart, wav};
use dsp_api::LinkedProcess;
use dsp_room::{Options, correct};
use dsp_tone::setup::Setup;
use std::path::Path;

fn with(folder: &Path, words: &[&str]) -> Result<dsp_room::Correction, dsp_room::Error> {
    correct(folder, &Options::parse(words, folder)?)
}
/// Gain in dB of each channel of a setup at `rate`, from its impulse response, trim included, and the highest gain without the trim.
fn gains(tone: &str, rate: u32) -> (f64, f64) {
    let setup = Setup::parse(tone, Path::new(".")).unwrap();
    let mut top = f64::MIN;
    let (mut all, trim) = dsp_tone::all_channels(&setup, rate, 2).unwrap();
    let n = 2 * rate as usize;
    let (mut l, mut r) = (vec![0.0; n], vec![0.0; n]);
    (l[0], r[0]) = (1.0, 1.0);
    all.process(&mut [&mut l, &mut r]);
    for x in [&l, &r] {
        for i in 0..240 {
            let f = 10.0 * 2f64.powf(i as f64 / 24.0);
            if f > 0.45 * rate as f64 { break }
            let w = std::f64::consts::TAU * f / rate as f64;
            // Goertzel.
            let (mut a, mut b) = (0.0, 0.0);
            for v in x.iter() { (a, b) = (v + 2.0 * w.cos() * a - b, a) }
            top = top.max(10.0 * (a * a + b * b - 2.0 * w.cos() * a * b).log10());
        }
    }
    (top, top - trim)
}

#[test]
fn no_setting_lifts_more_than_it_says_and_nothing_goes_over_full_scale() {
    let mut boosted = 0.0f64;
    for (seed, words, most) in [(1, &["boost=3"][..], 3.0), (2, &["boost=6", "bass=6"], 6.0), (3, &["boost=0", "bass=6"], 0.0), (4, &["boost=6", "low=60", "bands=16", "high=300"], 6.0), (5, &["boost=1", "timing=unknown", "low=10"], 1.0)] {
        // Rooms that want a boost: a broad hollow at every place.
        let f = measured(&format!("limit-{seed}"), seed, 4);
        let hollow = Setup::parse("pipe in0 > peak f=80 q=0.7 g=-10 > out0\npipe in1 > out1", Path::new(".")).unwrap();
        for file in std::fs::read_dir(&f).unwrap().map(|e| e.unwrap().path()) {
            let mut x = dsp_tone::wav::read(&file, 0).unwrap().samples;
            dsp_api::Process::process(&mut dsp_tone::channels(&hollow, RATE, 2).unwrap().0[0], &mut x);
            wav(&file, RATE, &x);
        }
        let made = with(&f, words).unwrap();
        for rate in [44_100, 96_000] {
            let (full, free) = gains(&made.tone, rate);
            assert!(full < 0.01, "{words:?} at {rate}: {full} dB over full scale");
            assert!(free < most + 0.05, "{words:?} at {rate}: lifts by {free} dB");
            boosted = boosted.max(free);
        }
    }
    assert!(boosted > 1.0, "the limits were never reached, so this test says nothing");
}

/// Music that is built against the filter goes over full scale behind any filter with cuts; `zeeflow-host` tests that the limiter
/// holds it. Here: it stays bounded.
// SOURCE: own | design/headroom.py: 6 to 10 dB in invented rooms, the same as for cuts made by hand
#[test]
fn the_worst_music_there_is_stays_bounded() {
    let f = measured("worst", 2, 4);
    let made = with(&f, &["boost=6"]).unwrap();
    let setup = Setup::parse(&made.tone, Path::new(".")).unwrap();
    let (mut all, _) = dsp_tone::all_channels(&setup, 48_000, 2).unwrap();
    let (mut l, mut r) = (vec![0.0; 96_000], vec![0.0; 96_000]);
    (l[0], r[0]) = (1.0, 1.0);
    all.process(&mut [&mut l, &mut r]);
    for x in [l, r] {
        let sum = x.iter().map(|x| x.abs()).sum::<f64>();
        assert!(sum < 4.0, "{sum}: more than 12 dB over full scale");
    }
}

/// Broken samples in the music go through the setup the tool wrote, and what follows is music again.
#[test]
fn broken_music_does_not_make_the_correction_loud() {
    let f = measured("music", 1, 4);
    let made = with(&f, &[]).unwrap();
    assert!(!made.bands.is_empty());
    let setup = Setup::parse(&made.tone, Path::new(".")).unwrap();
    for broken in [f64::NAN, f64::INFINITY, -f64::INFINITY, 1e300, -1e300] {
        let (mut all, _) = dsp_tone::all_channels(&setup, 44_100, 2).unwrap();
        let mut rest = Vec::new();
        for block in 0..40 {
            let mut l: Vec<f64> = (0..1024).map(|i| 0.5 * ((block * 1024 + i) as f64 * 0.01).sin()).collect();
            let mut r = l.clone();
            if block == 3 { l[100] = broken; r[900] = broken }
            all.process(&mut [&mut l, &mut r]);
            if block > 30 { rest.extend(l); rest.extend(r) }
        }
        assert!(rest.iter().all(|x| x.is_finite() && x.abs() < 0.8), "after {broken}");
    }
}

/// One broken file each: the place is left out with a reason, and the correction is that of the others.
#[test]
fn a_broken_measurement_is_left_out_and_changes_nothing() {
    let good = with(&measured("three", 1, 5), &[]).unwrap();
    let x = Room::new(1, 6).response(5, 0, RATE);
    let mut nan = x.clone();
    nan[700] = f64::NAN;
    let mut infinite = x.clone();
    infinite[2] = f64::INFINITY;
    let mut huge = x.clone();
    huge[900] = 1e300;
    let mut hiss = Random(5);
    let cases: [(&str, Vec<f64>, &str); 7] = [
        ("nan", nan, ""),
        ("infinite", infinite, ""),
        ("huge", huge, "far above full scale"),
        ("silent", vec![0.0; 10_000], "silent"),
        ("short", x[..900].to_vec(), "too short"),
        ("empty", vec![], ""),
        ("sweep", (0..12_000).map(|_| hiss.next()).collect(), "no impulse response"),
    ];
    for (name, broken, why) in cases {
        let f = measured(&format!("broken-{name}"), 1, 5);
        wav(&f.join("left-6.wav"), RATE, &broken);
        wav(&f.join("right-6.wav"), RATE, &x);
        let made = with(&f, &[]).unwrap();
        let line = made.report.lines().find(|l| l.starts_with("LEFT OUT place 6")).unwrap_or_else(|| panic!("{name}: {}", made.report)).to_string();
        assert!(line.contains(why), "{name}: {line}");
        assert_eq!(made.tone, good.tone, "{name}");
    }
    // Bytes that are no WAV file at all, and one whose header lies about its length.
    let f = measured("bytes", 1, 5);
    std::fs::write(f.join("left-6.wav"), b"RIFF\xff\xff\xff\xffWAVEdata\xff\xff\xff\xff").unwrap();
    wav(&f.join("right-6.wav"), RATE, &x);
    assert_eq!(with(&f, &[]).unwrap().tone, good.tone);
    // One loudspeaker of a place is missing.
    std::fs::remove_file(f.join("left-6.wav")).unwrap();
    let made = with(&f, &[]).unwrap();
    assert!(made.report.contains("the left loudspeaker is missing") && made.tone == good.tone);
}

/// Recorded at another level, or with a thump in it. design/doubts.py says how surely other mistakes are found.
#[test]
fn a_place_unlike_the_others_is_left_out() {
    let good = with(&measured("alike", 1, 5), &[]).unwrap();
    for (name, change) in [("loud", 0), ("thump", 1)] {
        let f = measured(&format!("unlike-{name}"), 1, 5);
        let room = Room::new(1, 6);
        for (s, side) in ["left", "right"].iter().enumerate() {
            let mut x = room.response(5, s, RATE);
            match change {
                0 => x.iter_mut().for_each(|x| *x *= 5.0),
                _ => x.iter_mut().enumerate().skip(400).for_each(|(i, x)| *x += 0.15 * (-(i as f64 - 400.0) / 2000.0).exp() * (i as f64 * 0.11).sin()),
            }
            wav(&f.join(format!("{side}-6.wav")), RATE, &x);
        }
        let made = with(&f, &[]).unwrap();
        assert!(made.report.contains("LEFT OUT place 6"), "{name}: {}", made.report);
        assert_eq!(made.tone, good.tone, "{name}");
    }
}

/// Of three places the odd one is found too. Two are too few, so nothing is made, and the message names it.
#[test]
fn an_odd_one_of_three_is_named() {
    let f = measured("odd-of-three", 1, 3);
    for side in ["left", "right"] {
        std::fs::copy(f.join(format!("{side}-1.wav")), f.join(format!("{side}-2.wav"))).unwrap();
        let file = f.join(format!("{side}-3.wav"));
        let x: Vec<f64> = dsp_tone::wav::read(&file, 0).unwrap().samples.iter().map(|x| 0.1 * x).collect();
        wav(&file, RATE, &x);
    }
    let e = with(&f, &[]).err().expect("two places are not enough").0;
    assert!(e.contains("2 usable places") && e.contains("place 3: its bass differs"), "{e}");
    assert!(with(&measured("three-right", 1, 3), &[]).is_ok());
}

/// A file that is not used says nothing about the timing of the others.
#[test]
fn a_left_out_recording_does_not_decide_the_timing() {
    let f = folder("timing");
    let room = Room::new(1, 4);
    for p in 0..4 {
        for (s, side) in ["left", "right"].iter().enumerate() {
            // Each file begins at its own first sound, as many programs write them.
            let x = room.response(p, s, RATE);
            let first = x.iter().position(|x| x.abs() > 0.2).unwrap();
            wav(&f.join(format!("{side}-{}.wav", p + 1)), RATE, &x[first..]);
        }
    }
    let alone = with(&f, &[]).unwrap();
    assert!(alone.report.contains("do not share one clock"));
    wav(&f.join("place-99.wav"), 8000, &vec![0.0; 300_000]);
    let made = with(&f, &[]).unwrap();
    assert!(made.report.contains("LEFT OUT place 99"));
    assert_eq!(made.tone, alone.tone);
}

/// One loudspeaker wired the wrong way round is told, and the correction is made all the same. Both the wrong way round, or one odd
/// place, is no reason to speak.
#[test]
fn opposite_polarity_is_told() {
    let told = |name: &str, side: &str, places: std::ops::RangeInclusive<usize>| {
        let f = measured(&format!("polarity-{name}"), 1, 5);
        for p in places {
            for s in side.split(' ') {
                let file = f.join(format!("{s}-{p}.wav"));
                let x: Vec<f64> = dsp_tone::wav::read(&file, 0).unwrap().samples.iter().map(|x| -x).collect();
                wav(&file, RATE, &x);
            }
        }
        let made = with(&f, &[]).unwrap();
        assert!(!made.bands.is_empty());
        made.report.lines().find(|l| l.contains("opposite polarity")).map(str::to_string)
    };
    for side in ["left", "right"] {
        assert!(told(side, side, 1..=5).is_some_and(|l| l.contains("at 5 of 5 places")), "{side}");
    }
    assert_eq!(told("both", "left right", 1..=5), None);
    assert_eq!(told("one place", "right", 2..=2), None);
}

#[test]
fn too_little_or_nonsense_is_an_error_and_writes_nothing() {
    let few = measured("few", 1, 2);
    let why = with(&few, &[]).err().unwrap().0;
    assert!(why.contains("at least 3"), "{why}");
    assert!(dsp_room::correct_folder::<&str>(&few, &[]).is_err());
    assert!(!few.join("room.tone").exists());
    assert!(with(&folder("nothing"), &[]).is_err());
    assert!(with(Path::new("/there/is/no/such/folder"), &[]).is_err());
    for words in ["low=0", "low=NaN", "low=inf", "boost=7", "boost=-1", "high=1000", "bands=1e9", "bass=nan", "volume=3", "low", "tilt=1", "timing=late", ""] {
        assert!(Options::parse(&[words], Path::new(".")).is_err(), "{words}");
    }
    // The same place twice.
    let twice = measured("twice", 1, 3);
    std::fs::copy(twice.join("left-1.wav"), twice.join("L_1.wav")).unwrap();
    assert!(with(&twice, &[]).err().unwrap().0.contains("two files"));
}

#[test]
fn a_wrong_target_or_microphone_file_is_refused() {
    let f = measured("files", 1, 4);
    let flat = with(&f, &[]).unwrap();
    for (name, text, ok) in [
        ("flat", "20 0\n20000 0\n", true),
        ("sensitivity", "20 -37\n1000 -37\n20000 -37\n", true),
        ("broken", "20 nan\n20000 0\n", false),
        ("endless", "20 inf\n20000 0\n", false),
        ("wild", "20 1e300\n20000 0\n", false),
        ("another", "20 -40\n400 0\n20000 0\n", false),
        ("words", "this is a letter\n", false),
        ("empty", "", false),
    ] {
        std::fs::write(f.join("mic.txt"), text).unwrap();
        let made = with(&f, &["mic=mic.txt"]);
        assert_eq!(made.is_ok(), ok, "microphone {name}: {:?}", made.err());
        // Only the shape of a microphone's curve counts, not its level.
        if let Ok(m) = made { assert_eq!(m.tone, flat.tone, "{name}") }
    }
    std::fs::write(f.join("house.txt"), "20 60\n400 0\n").unwrap();
    assert!(with(&f, &["target=house.txt"]).err().unwrap().0.contains("15 are possible"));
    assert!(with(&f, &["target=there-is-none.txt"]).is_err());
    std::fs::write(f.join("house.txt"), "20 5\n100 3\n400 0\n").unwrap();
    let (full, free) = gains(&with(&f, &["target=house.txt"]).unwrap().tone, 48_000);
    assert!(full < 0.01 && free < 3.05);
}

/// What the measurement microphone hears wrong is taken off: a microphone that is 3 dB weak at 30 Hz gives, with its file, the
/// same responses as a perfect one.
#[test]
fn the_microphones_error_is_taken_off() {
    let good = measured("mic-true", 3, 4);
    let f = measured("mic-weak", 3, 4);
    // A microphone with a first-order high-pass at 30 Hz.
    for p in 1..=4 {
        for side in ["left", "right"] {
            let path = f.join(format!("{side}-{p}.wav"));
            let mut x = dsp_tone::wav::read(&path, 0).unwrap().samples;
            let k = (std::f64::consts::PI * 30.0 / RATE as f64).tan();
            let (b, a) = (1.0 / (1.0 + k), (1.0 - k) / (1.0 + k));
            let (mut x1, mut y1) = (0.0, 0.0);
            for v in &mut x { let y = b * (*v - x1) + a * y1; (x1, y1) = (*v, y); *v = y }
            wav(&path, RATE, &x);
        }
    }
    let curve: String = (0..80).map(|i| 5.0 * 2f64.powf(i as f64 / 8.0)).map(|f| { let k = (std::f64::consts::PI * 30.0 / RATE as f64).tan(); let w = (std::f64::consts::PI * f / RATE as f64).tan().abs(); format!("{f} {}\n", -10.0 * (1.0 + (k / w).powi(2)).log10()) }).collect();
    std::fs::write(f.join("mic.txt"), curve).unwrap();
    let with_file = Options::parse(&["mic=mic.txt"], &f).unwrap();
    let plain = Options::default();
    let (mean, most) = responses_apart((&good, &plain), (&f, &with_file));
    assert!(mean < 0.03 && most < 0.1, "{mean} dB, at most {most}");
    assert!(responses_apart((&good, &plain), (&f, &plain)).1 > 1.0, "the file changes nothing, so this test says nothing");
}

/// The resonances of the invented room, which every place shows, end sooner; and it is the same setup on every run.
#[test]
fn resonances_end_sooner_and_every_run_gives_the_same() {
    let f = measured("ring", 1, 5);
    let (a, b) = (with(&f, &[]).unwrap(), with(&f, &[]).unwrap());
    assert_eq!((&a.tone, &a.report), (&b.tone, &b.report));
    assert!(a.after.single < 0.7 * a.before.single && a.after.both < 0.7 * a.before.both, "{:?} {:?}", a.before, a.after);
    let mended: Vec<f64> = a.resonances.iter().filter(|r| r.tied.iter().any(|t| *t)).map(|r| r.mode.hz).collect();
    assert!(mended.len() >= 2, "{mended:?}");
    for hz in mended {
        assert!(MODES.iter().any(|(f, _)| (f - hz).abs() < 0.5), "{hz} Hz is no resonance of this room");
    }
}

/// No note may vanish: a cut goes no deeper than brings the loudest place down to the wanted level. The correction of both
/// loudspeakers together would gain by silencing one of them where they cancel; it once did, by 30 dB.
#[test]
fn no_cut_digs_a_hole() {
    let mut deepest = 0.0f64;
    for seed in 1..=4 {
        let f = measured(&format!("hole-{seed}"), seed, 4);
        // Here left and right cancel in the bass: the right loudspeaker has its wires exchanged.
        for p in 1..=4 {
            let path = f.join(format!("right-{p}.wav"));
            let x: Vec<f64> = dsp_tone::wav::read(&path, 0).unwrap().samples.iter().map(|x| -x).collect();
            wav(&path, RATE, &x);
        }
        let o = Options::parse(&["low=35", "timing=same"], &f).unwrap();
        let spots = dsp_room::measure::read(&f, &o).unwrap().spots;
        let made = correct(&f, &o).unwrap();
        let level = |x: &dsp_room::measure::Side, f: f64, w: f64| 10.0 * dsp_room::spectrum::band_power(&x.spectrum, f, w).log10();
        let middle = 0.5 * [0, 1].iter().map(|s| 10.0 * (spots.iter().map(|p| 10f64.powf(level(&p.sides[*s], 379.0, 0.68) / 10.0)).sum::<f64>() / 4.0).log10()).sum::<f64>();
        for side in 0..2 {
            for i in 0..100 {
                let hz = 50.0 * 2f64.powf(i as f64 / 40.0);
                let loudest = (-1..=1).flat_map(|n| spots.iter().map(move |p| (n, p))).map(|(n, p)| level(&p.sides[side], hz * 2f64.powf(n as f64 / 12.0), 1.0 / 12.0) - middle).fold(0.0, f64::max);
                let cut = -dsp_room::target::gain_db(made.bands.iter().filter(|b| b.side == side), hz);
                assert!(cut < loudest + 4.0, "seed {seed}, side {side}: {cut:.1} dB taken at {hz:.0} Hz, where the loudest place is {loudest:.1} dB too loud");
                deepest = deepest.max(cut);
            }
        }
    }
    assert!(deepest > 6.0, "nothing was cut, so this test says nothing");
}
