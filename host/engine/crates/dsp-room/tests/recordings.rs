// SPDX-License-Identifier: MIT
//! From the test file played in a room and recorded at every place to the same correction as from perfect impulse responses.

mod common;

use common::{Random, Room, evenness, folder, responses_apart, wav};
use dsp_room::{Correction, Options, correct, sweep};
use rustfft::{FftPlanner, num_complex::Complex64 as C};
use std::path::Path;

const RATE: u32 = 8000;

fn convolve(x: &[f64], h: &[f64]) -> Vec<f64> {
    let n = (x.len() + h.len()).next_power_of_two();
    let spectrum = |v: &[f64]| { let mut v: Vec<C> = v.iter().map(|x| C::new(*x, 0.0)).collect(); v.resize(n, C::default()); FftPlanner::new().plan_fft_forward(n).process(&mut v); v };
    let mut y: Vec<C> = spectrum(x).iter().zip(spectrum(h)).map(|(a, b)| a * b / n as f64).collect();
    FftPlanner::new().plan_fft_inverse(n).process(&mut y);
    y.iter().take(x.len() + h.len()).map(|c| c.re).collect()
}
/// What a recorder hears that starts `ahead` seconds before the test file, with hiss, and whose clock runs `speed` times as fast.
fn recording(room: &Room, place: usize, ahead: f64, speed: f64, hiss: f64) -> Vec<f64> {
    recording_at(room, place, ahead, speed, hiss, RATE)
}
/// The same when the file is played at `played` hertz; `speed` then counts samples of the recorder for each of the player.
fn recording_at(room: &Room, place: usize, ahead: f64, speed: f64, hiss: f64, played: u32) -> Vec<f64> {
    let [l, r] = sweep::signal(played);
    let y: Vec<f64> = convolve(&l, &room.response(place, 0, played)).iter().zip(convolve(&r, &room.response(place, 1, played))).map(|(a, b)| 0.3 * (a + b)).collect();
    let mut random = Random(place as u64 + 7);
    (0..((y.len() as f64 + (ahead + 1.0) * played as f64) * speed) as usize)
        .map(|i| {
            let t = i as f64 / speed - ahead * played as f64;
            let (n, a) = (t.floor(), t - t.floor());
            // Four points, third order: enough for the bass at this rate.
            let p = |k: f64| if n + k < 0.0 { 0.0 } else { y.get((n + k) as usize).copied().unwrap_or(0.0) };
            let (p0, p1, p2, p3) = (p(-1.0), p(0.0), p(1.0), p(2.0));
            p1 + 0.5 * a * (p2 - p0 + a * (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3 + a * (3.0 * (p1 - p2) + p3 - p0))) + hiss * random.next()
        })
        .collect()
}
fn made(folder: &Path) -> Correction {
    correct(folder, &Options::parse(&["low=35"], folder).unwrap()).unwrap()
}
#[test]
fn recordings_of_the_test_file_give_the_same_correction() {
    let room = Room::new(1, 5);
    let perfect = folder("perfect");
    for p in 0..5 {
        for (s, side) in ["left", "right"].iter().enumerate() {
            wav(&perfect.join(format!("{side}-{}.wav", p + 1)), RATE, &room.response(p, s, RATE));
        }
    }
    let want = evenness(&perfect, &made(&perfect).tone);
    let before = evenness(&perfect, "pipe in0 > out0\npipe in1 > out1");
    assert!(want[0] < 0.5 * before[0] && want[1] < 0.5 * before[1], "{before:?} {want:?}");
    let as_good = |got: &Correction, more: f64| {
        let is = evenness(&perfect, &got.tone);
        assert!(is[0] < want[0] + more && is[1] < want[1] + more, "{before:?} without, {want:?} from the truth, {is:?} from the recordings\n{}", got.report);
    };

    // Every place begins at another moment, the recorder's clock is 60 millionths off, and there is hiss.
    let f = folder("recorded");
    for p in 0..5 {
        wav(&f.join(format!("place-{}.wav", p + 1)), RATE, &recording(&room, p, 0.4 + 0.37 * p as f64, 1.0 + 60e-6, 3e-4));
    }
    let got = made(&f);
    let same = Options::default();
    let (mean, most) = responses_apart((&perfect, &same), (&f, &same));
    assert!(mean < 0.06 && most < 0.5, "{mean} dB, at most {most}: more than the hiss in the hollows");
    as_good(&got, 0.15);
    assert!(got.report.contains("same music in both"), "both sweeps are in one recording, so the sum is known");


    // One recording was stopped in the bass of the second sweep, in another a door slams in the bass of the first.
    let mut cut = recording(&room, 1, 0.4, 1.0, 3e-4);
    cut.truncate(20 * RATE as usize);
    wav(&f.join("place-2.wav"), RATE, &cut);
    let mut slam = recording(&room, 3, 0.4, 1.0, 3e-4);
    let mut random = Random(77);
    let from = 6 * RATE as usize;
    slam[from..from + 3000].iter_mut().enumerate().for_each(|(i, x)| *x += 0.9 * (-(i as f64) / 600.0).exp() * random.next());
    wav(&f.join("place-4.wav"), RATE, &slam);
    let got = made(&f);
    assert!(got.report.contains("LEFT OUT place 2: the recording ends before both sweeps are through"), "{}", got.report);
    assert!(got.report.contains("from 4 places") && got.report.contains("same music in both"), "a slammed door costs no place\n{}", got.report);
    as_good(&got, 0.5);
}

/// Stopped after the bass of the second sweep, so without the last chirp: that place goes, and the others keep their timing. With
/// too few others it stays, and the report says what is lost.
#[test]
fn a_missing_last_chirp_costs_one_place_and_not_the_timing() {
    let room = Room::new(1, 4);
    let f = folder("no-last-chirp");
    for p in 0..4 {
        let mut x = recording(&room, p, 0.4, 1.0, 3e-4);
        if p == 1 { x.truncate(30 * RATE as usize) }
        wav(&f.join(format!("place-{}.wav", p + 1)), RATE, &x);
    }
    let r = made(&f).report;
    assert!(r.contains("LEFT OUT place 2: the recording ends before the last chirp") && r.contains("same music in both"), "{r}");
    std::fs::remove_file(f.join("place-4.wav")).unwrap();
    let r = made(&f).report;
    assert!(r.contains("NOTE place 2: the recording ends before the last chirp") && r.contains("from 3 places") && !r.contains("same music in both"), "{r}");
}

/// The other way: any sweep, recorded for each loudspeaker, with the file that was played beside it.
#[test]
fn any_other_sweep_serves_with_its_reference() {
    let room = Room::new(1, 4);
    let (f, perfect) = (folder("reference"), folder("reference-perfect"));
    let [l, _] = sweep::signal(RATE);
    let played = &l[(2.5 * RATE as f64) as usize..(14.6 * RATE as f64) as usize];
    wav(&f.join("reference.wav"), RATE, played);
    for p in 0..4 {
        for (s, side) in ["left", "right"].iter().enumerate() {
            let h = room.response(p, s, RATE);
            wav(&perfect.join(format!("{side}-{}.wav", p + 1)), RATE, &h);
            wav(&f.join(format!("{side}-{}.wav", p + 1)), RATE, &convolve(played, &h));
        }
    }
    let same = |f: &Path| correct(f, &Options::parse(&["low=35", "timing=same"], f).unwrap()).unwrap();
    let (want, got) = (same(&perfect), same(&f));
    let o = Options { timing: dsp_room::Timing::Same, ..Options::default() };
    assert!(responses_apart((&perfect, &o), (&f, &o)).1 < 0.1);
    let [a, b] = [&want, &got].map(|c| evenness(&perfect, &c.tone));
    assert!((a[0] - b[0]).abs() < 0.15 && (a[1] - b[1]).abs() < 0.15, "{a:?} {b:?}");
}

#[test]
fn what_is_written_is_loaded_and_the_old_setup_is_kept() {
    let f = common::measured("written", 1, 4);
    let first = dsp_room::correct_folder(&f, &["low=35"]).unwrap();
    assert_eq!(std::fs::read_to_string(f.join("room.tone")).unwrap(), first.tone);
    assert_eq!(std::fs::read_to_string(f.join("room-report.txt")).unwrap(), first.report);
    dsp_room::correct_folder(&f, &["low=35", "boost=0"]).unwrap();
    assert_eq!(std::fs::read_to_string(f.join("room.old.tone")).unwrap(), first.tone);
    let mut registry = dsp_api::Registry::new();
    dsp_tone::register(&mut registry, &[("my-room", &f.join("room.tone"))]).unwrap();
    assert!(registry.has(dsp_api::Kind::Process, "my-room"));
}

/// The direct sound of loudspeakers that lose 2.6 dB (a known shelf) towards the treble is read through reflections that come 4 ms
/// later, and `tilt=yes` gives the opposite shelf. Without it the treble is only reported. Loudspeakers without a slope get none.
#[test]
fn the_slope_of_the_direct_sound_is_read_and_mended_only_if_asked() {
    const FS: u32 = 48_000;
    let room = Room::new(1, 4);
    for (name, given) in [("slope", -2.6), ("level", 0.0)] {
        let f = folder(&format!("direct-{name}"));
        let shelf = dsp_tone::setup::Setup::parse(&format!("pipe in0 > hshelf f=2828 q=0.4 g={given} > out0\npipe in1 > out1\noptions trim=off"), Path::new(".")).unwrap();
        for p in 0..4 {
            for (s, side) in ["left", "right"].iter().enumerate() {
                let mut x = room.response(p, s, FS);
                let first = x.iter().position(|x| x.abs() > 0.2).unwrap();
                // The room's direct sound is spread over two samples, which costs treble: here it is one pulse. Then three reflections.
                x[first..first + 2].fill(0.0);
                x[first] = 1.0;
                for (k, (ms, a)) in [(5.1, 0.6), (7.3, -0.4), (11.0, 0.3)].iter().enumerate() {
                    x[first + ((ms + 0.17 * (p + k + s) as f64) * 48.0) as usize] += a;
                }
                dsp_tone::channels(&shelf, FS, 2).map(|(mut c, _)| dsp_api::Process::process(&mut c[0], &mut x)).unwrap();
                wav(&f.join(format!("{side}-{}.wav", p + 1)), FS, &x);
            }
        }
        let with = |words: &[&str]| correct(&f, &Options::parse(words, &f).unwrap()).unwrap();
        let (plain, asked) = (with(&["low=35"]), with(&["low=35", "tilt=yes"]));
        assert!(!plain.tone.contains("hshelf"));
        // The limit for boosts holds for the shelf too, and the report tells the gain of the whole setup.
        assert!(!with(&["low=35", "tilt=yes", "boost=0"]).tone.contains("hshelf"));
        for (words, most) in [(&["low=35", "tilt=yes"][..], 3.0), (&["low=35", "tilt=yes", "boost=1"], 1.0)] {
            let made = with(words);
            assert!(-made.trim_db <= most + 0.02, "{words:?}: {}", made.trim_db);
            assert!(made.report.contains(&format!("The most that is added anywhere: {:.1} dB.", 0.0 - made.trim_db)), "{}", made.report);
        }
        let line = asked.report.lines().find(|l| l.contains("dB per octave")).unwrap();
        let slope: f64 = line.split_whitespace().nth(1).unwrap().parse().unwrap();
        assert!((slope - 0.215 * given).abs() < 0.15, "{name}: {line}");
        let gain = asked.tone.split("hshelf f=2828 q=0.4 g=").nth(1).map(|t| t.split_whitespace().next().unwrap().parse::<f64>().unwrap());
        match gain {
            None => assert_eq!(given, 0.0, "{line}"),
            Some(g) => assert!((g + given).abs() < 0.6 && given != 0.0, "{g} for {given}: {line}"),
        }
    }
}

/// Played at 48 kHz and recorded at 44.1: the usual case with a hand-held recorder.
#[test]
fn the_recorder_may_have_another_rate_than_the_player() {
    let room = Room::new(1, 3);
    let (f, perfect) = (folder("other-rate"), folder("other-rate-perfect"));
    for p in 0..3 {
        for (s, side) in ["left", "right"].iter().enumerate() {
            wav(&perfect.join(format!("{side}-{}.wav", p + 1)), 48_000, &room.response(p, s, 48_000));
        }
        wav(&f.join(format!("place-{}.wav", p + 1)), 44_100, &recording_at(&room, p, 0.5, 44_100.0 / 48_000.0 * (1.0 - 40e-6), 1e-4, 48_000));
    }
    let same = Options::default();
    let (mean, most) = responses_apart((&perfect, &same), (&f, &same));
    assert!(mean < 0.06 && most < 0.5, "{mean} dB, at most {most}");
    let (want, got) = (made(&perfect), made(&f));
    let [a, b] = [&want, &got].map(|c| evenness(&perfect, &c.tone));
    assert!((a[0] - b[0]).abs() < 0.15 && (a[1] - b[1]).abs() < 0.15, "{a:?} {b:?}");
    assert!(got.report.contains("same music in both"));
}

/// Loudspeakers in the open with nothing to mend in the bass, but a slope in the treble: refused is refused, for the shelf too.
#[test]
fn a_refusal_holds_for_the_shelf() {
    const FS: u32 = 48_000;
    let f = folder("refused-shelf");
    let shelf = dsp_tone::setup::Setup::parse("pipe in0 > hshelf f=2828 q=0.4 g=-3 > out0\npipe in1 > out1\noptions trim=off", Path::new(".")).unwrap();
    for p in 1..=3 {
        for side in ["left", "right"] {
            let mut x = vec![0.0; 48_000];
            x[300 + p] = 1.0;
            dsp_tone::channels(&shelf, FS, 2).map(|(mut c, _)| dsp_api::Process::process(&mut c[0], &mut x)).unwrap();
            wav(&f.join(format!("{side}-{p}.wav")), FS, &x);
        }
    }
    let made = correct(&f, &Options::parse(&["low=10", "tilt=yes"], &f).unwrap()).unwrap();
    assert!(made.report.contains("RESULT: nothing is corrected") && !made.tone.contains("hshelf") && made.trim_db == 0.0, "{}{}", made.report, made.tone);
}
