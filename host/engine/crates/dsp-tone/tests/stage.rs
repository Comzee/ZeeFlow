// SPDX-License-Identifier: MIT
//! The way to a headphone: never dangerous, the middle untouched, the ears as designed, on and off alike in level.

mod common;
use common::{Noise, db, dft, omega, sweep};
use dsp_api::{LinkedProcess, Process};
use dsp_level::analysis::Analyser;
use dsp_tone::correction::Measured;
use dsp_tone::headphone::{HeadphoneSpec, estimate, filter};
use dsp_tone::section::{Curve, Kind, Section, Width};
use dsp_tone::setup::Setup;
use dsp_tone::stage::{Stage, StageSpec};
use dsp_tone::timed::{Stage as Kept, Timed};
use dsp_tone::{AllChannels, all_channels, from_db};
use num_complex::Complex64 as C;
use std::path::{Path, PathBuf};

type Pair = [Vec<f64>; 2];

/// A folder with measurements: a usual headphone, and one that asks for every boost and cut there is.
fn folder(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    std::fs::create_dir_all(&dir).unwrap();
    let write = |file: &str, db: &dyn Fn(f64) -> f64| std::fs::write(dir.join(file), sweep(20.0, 20_000.0, 300).map(|f| format!("{f} {}\n", db(f))).collect::<String>()).unwrap();
    write("usual.txt", &|f| 6.0 * (-((f / 60.0).log2() / 1.5).powi(2)).exp() + 5.0 * (-((f / 3000.0).log2() / 0.8).powi(2)).exp() - 9.0 * (-((f / 8500.0).log2() / 0.08).powi(2)).exp());
    write("wild.txt", &|f| 40.0 * (3.0 * f.log2()).sin());
    dir
}
fn setup(text: &str, dir: &Path) -> Setup {
    Setup::parse(text, dir).and_then(Setup::with_files).unwrap()
}
fn build(text: &str, rate: u32, dir: &Path) -> AllChannels {
    all_channels(&setup(text, dir), rate, 2).unwrap().0
}

/// Runs both channels through, in blocks of changing size.
fn run(part: &mut impl LinkedProcess, x: &Pair, seed: u64) -> Pair {
    let (mut y, mut sizes, mut at) = (x.clone(), Noise(seed), 0);
    while at < y[0].len() {
        let n = (1 + (sizes.next().abs() * 900.0) as usize).min(y[0].len() - at);
        let [l, r] = &mut y;
        part.process(&mut [&mut l[at..at + n], &mut r[at..at + n]]);
        at += n;
    }
    y
}
fn largest(x: &Pair) -> f64 {
    // Not `max`, which would pass over a number that is none.
    x.iter().flatten().fold(0.0, |a: f64, v| if v.abs() <= a { a } else { v.abs() })
}

const KINDS: [&str; 8] = [
    "stage out0 out1",
    "stage out1 out0 room=yes",
    "stage out0 out1 strength=0.5 room=yes",
    "options trim=off\nheadphone out0 out1 \"wild.txt\" boost=12dB",
    "headphone out0 \"usual.txt\"\nheadphone out1 \"wild.txt\" boost=12\nstage out0 out1 room=yes",
    "options trim=off\npipe in0 > gain 40dB > out0\npipe in1 > gain -40dB > out1\nstage out0 out1",
    "options trim=off\nstage out0 out1\nlevel out0 out1 gain=60dB",
    "options trim=off\nstage out0 out1 room=yes\ncorrect out0 out1 \"wild.txt\" boost=20",
];

/// The stage, the stage with its room, and both behind a correction that asks for every boost and cut there is.
fn timed_parts(rate: u32, dir: &Path) -> [Timed; 4] {
    let wild = [Measured::read(&dir.join("wild.txt")).unwrap()];
    [(Kept::Timed, &wild[..0]), (Kept::TimedRoom, &wild[..0]), (Kept::Off, &wild[..]), (Kept::TimedRoom, &wild[..])].map(|(stage, m)| Timed::new(rate, stage, m, None).unwrap())
}

/// Whatever goes in, nothing over full scale and nothing that is not a number comes out.
fn attack<P: LinkedProcess>(part: &mut P, rate: u32, name: &str, change: impl Fn(&mut P, bool)) {
    let n = rate as usize / 8;
    let mut noise = Noise(7);
    let mut signals: Vec<(&str, Pair)> = vec![
        ("noise", [noise.vec(n), noise.vec(n)]),
        ("signs", [0, 1].map(|_| noise.vec(n).iter().map(|v| v.signum()).collect())),
        ("against each other", [1.0, -1.0].map(|s| (0..n).map(|i| if (omega(97.0, rate) * i as f64).sin() > 0.0 { s } else { -s }).collect())),
        ("ten times too loud", [0, 1].map(|_| noise.vec(n).iter().map(|v| 10.0 * v).collect())),
    ];
    for hz in [60.0, 500.0, 1100.0, 5000.0] {
        signals.push(("a quarter turn apart", [0.0, 1.0].map(|turn| (0..n).map(|i| (omega(hz, rate) * i as f64 + turn * std::f64::consts::FRAC_PI_2).cos()).collect())));
    }
    let broken = [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 1e300, -1e300, 9e5, -9e5, f64::MIN_POSITIVE / 8.0];
    signals.push(("broken", [0, 1].map(|_| (0..n).map(|i| if noise.next() > 0.9 { broken[i % 8] } else { noise.next() }).collect())));
    // The signal made for this filter: each sample with the sign that adds up at one ear.
    part.reset();
    let m = (rate as usize / 16).max(part.delay() + 1);
    let answers = [0, 1].map(|input| {
        let mut x = [vec![0.0; m], vec![0.0; m]];
        x[input][0] = 1e-3;
        run(part, &x, 3)
    });
    for ear in [0, 1] {
        let mut x = [0, 1].map(|input| answers[input][ear].iter().rev().map(|v| v.signum()).collect::<Vec<_>>());
        x.iter_mut().for_each(|x| x.resize(2 * m, 0.0));
        signals.push(("made for it", x));
    }
    let mut most = 0.0;
    for (signal, x) in &signals {
        // Not reset on purpose: joined tracks.
        change(part, noise.next() > -0.6);
        let top = largest(&run(part, x, 5));
        assert!(top <= 1.0, "{top} at {rate} Hz from {signal} with {name}");
        if top > most { most = top }
    }
    assert!(most > 0.5, "it does play");
}

#[test]
fn nothing_passes_full_scale() {
    let dir = folder("stage-safety");
    for rate in [22_050u32, 44_100, 192_000] {
        for text in KINDS {
            attack(&mut build(text, rate, &dir), rate, text, |part, on| part.set_headphones(on));
        }
    }
    for rate in [32_000, 44_100, 192_000] {
        for part in &mut timed_parts(rate, &dir) {
            attack(part, rate, "timed", |_, _| ());
        }
    }
}

/// With `trim=peaks` room is made for every signal there can be, so the limiter has nothing to do, and after a loud sound silence is silent.
#[test]
fn trim_peaks_leaves_the_limiter_nothing_to_do() {
    let dir = folder("stage-peaks");
    for text in ["options trim=peaks\nstage out0 out1 room=yes", "options trim=peaks\nstage out0 out1\nheadphone out0 out1 \"usual.txt\""] {
        let mut part = build(text, 44_100, &dir);
        let (d, m) = (part.delay(), 60_000);
        let answers = [0, 1].map(|input| {
            let mut x = [vec![0.0; m], vec![0.0; m]];
            x[input][0] = 1e-3;
            run(&mut part, &x, 3)
        });
        let mut x = [0, 1].map(|input| answers[input][0].iter().rev().map(|v| v.signum()).collect::<Vec<_>>());
        x.iter_mut().for_each(|x| x.resize(3 * m, 0.0));
        part.reset();
        let y = run(&mut part, &x, 4);
        let g = part.guard().unwrap();
        println!("{text:?}: {:.2} dB off; the signal made for it comes out at {:.4}; limiter {:.4} dB", part.ears().unwrap().trim_db(), largest(&y), g.deepest_db());
        assert!(largest(&y) > 0.98 && g.deepest_db().abs() < 1e-3);
        assert!(y.iter().all(|y| y[2 * m + d..].iter().all(|v| v.abs() < 1e-12)));
    }
}

/// A sample that is no number counts as silence, nothing remembers it, and the size of the blocks changes no bit.
#[test]
fn broken_samples_are_silence() {
    fn check(part: &mut impl LinkedProcess, name: &str) {
        let mut noise = Noise(11);
        let mut x: Pair = [0, 1].map(|_| (0..20_000).map(|_| 0.01 * noise.next()).collect());
        let mut y = x.clone();
        for i in (100..15_000).step_by(37) {
            x[i % 2][i] = [f64::NAN, f64::INFINITY, 1e300][i % 3];
            y[i % 2][i] = 0.0;
        }
        let a = run(part, &x, 1);
        part.reset();
        assert_eq!(a, run(part, &y, 2), "{name}: also the same for other block sizes, and after a reset");
    }
    let dir = folder("stage-broken");
    for text in KINDS {
        check(&mut build(text, 48_000, &dir), text);
    }
    for part in &mut timed_parts(48_000, &dir) {
        check(part, "timed");
    }
}

/// A few damaged samples in quiet music are not heard as full-scale clicks, whatever their size.
#[test]
fn damage_is_not_loud() {
    let dir = folder("stage-damage");
    for text in ["stage out0 out1 room=yes", "stage out0 out1\nheadphone out0 out1 \"usual.txt\" boost=12"] {
        let mut noise = Noise(13);
        let mut x: Pair = [0, 1].map(|_| (0..20_000).map(|_| 0.003 * noise.next()).collect());
        let mut part = build(text, 44_100, &dir);
        let before = largest(&run(&mut part, &x, 1));
        for (i, v) in [30.0, -1e3, 1e5, 9.9e5, -1e300, f64::MAX].iter().enumerate() {
            x[i % 2][1000 + 3000 * i] = *v;
        }
        let after = largest(&run(&mut part, &x, 1));
        assert!(after < 1.5 * before && after < 0.02, "{before} {after}");
    }
}

/// The filter that runs has the curve that was worked out, at every rate.
#[test]
fn the_filter_has_the_curve_of_the_correction() {
    let dir = folder("stage-fir");
    let h = &setup("headphone out0 out1 \"usual.txt\"", &dir).headphone[0];
    let c = h.load().unwrap();
    for rate in [44_100, 48_000, 192_000, 768_000] {
        let fir = filter(&c, rate).unwrap();
        let worst = sweep(30.0, 16_000.0, 300).map(|f| ((db(fir.response(f).norm()) - c.db(f)).abs(), f)).fold((0.0, 0.0), |a, b| if b.0 > a.0 { b } else { a });
        println!("{rate} Hz: {} taps, off by {:.3} dB at most, at {:.0} Hz", fir.taps.len(), worst.0, worst.1);
        assert!(worst.0 < 0.05 && fir.gain().peak_db < 4.1);
    }
}

/// The middle comes out bit for bit, at both ears; also with the correction, both ears stay alike.
#[test]
fn mono_stays_mono_and_the_middle_is_untouched() {
    let dir = folder("stage-mono");
    for rate in [44_100, 192_000] {
        let x = Noise(5).vec(30_000);
        let mut part = build("stage out0 out1", rate, &dir);
        let [l, r] = run(&mut part, &[x.clone(), x.clone()], 9);
        let d = part.delay();
        assert!(l[..d].iter().all(|v| *v == 0.0) && l[d..] == x[..x.len() - d] && l == r, "bit for bit");
        let [l, r] = run(&mut build("stage out0 out1\nheadphone out0 out1 \"usual.txt\"", rate, &dir), &[x.clone(), x.clone()], 9);
        assert_eq!(l, r);
        // The room makes the ears differ on purpose, and leaves the sum of their powers.
        let [l, r] = run(&mut build("stage out0 out1 room=yes", rate, &dir), &[x.clone(), x.clone()], 9);
        assert!(l != r);
    }
}

/// The running stage against its design, from 20 Hz to the band edge, at every rate; and the voice in the middle.
#[test]
fn it_does_what_was_designed_at_every_rate() {
    for room in [false, true] {
        for rate in [22_050, 32_000, 44_100, 48_000, 88_200, 96_000, 192_000, 352_800, 705_600, 768_000] {
            let spec = StageSpec { strength: 1.0, room };
            let mut s = Stage::new(spec, rate).unwrap();
            let n = rate as usize / 16;
            let (mut l, mut r) = (vec![0.0; n], vec![0.0; n]);
            l[0] = 1.0;
            s.process(&mut l, &mut r);
            // Path error in dB re the middle, and between the ears in dB: to 5 kHz, to 10 kHz, to 20 kHz.
            let mut worst = [[f64::MIN; 2]; 3];
            for f in sweep(20.0, 20_000.0, 150).filter(|f| *f < 0.45 * rate as f64) {
                let w = omega(f, rate);
                let [[near, _], [far, _]] = spec.ears(f);
                let (a, b) = (dft(&l, s.delay(), w), dft(&r, s.delay(), w));
                let path = db((a - near).norm().max((b - far).norm()));
                let ears = (db((a / b).norm()) - db((near / far).norm())).abs();
                for (o, top) in worst.iter_mut().zip([5000.0, 10_000.0, 20_000.0]) {
                    if f <= top { *o = [o[0].max(path), o[1].max(ears)] }
                }
            }
            println!("room {room}, {rate} Hz: up to 5, 10, 20 kHz a path is off by {:.0}, {:.0}, {:.0} dB, the level between the ears by {:.2}, {:.2}, {:.2} dB", worst[0][0], worst[1][0], worst[2][0], worst[0][1], worst[1][1], worst[2][1]);
            if !room && rate >= 44_100 {
                assert!(worst[0][1] < 0.1 && worst[1][1] < 0.6 && worst[1][0] < -30.0, "{worst:?}");
            }
            assert!(worst[0][0] < -24.0 && worst[2][0] < if rate >= 88_200 { -26.0 } else { -12.0 }, "{worst:?}");
        }
    }
}

/// `speakers-30-timed`: time and level between the ears are those of two loudspeakers, a voice in the middle only 0.4 dB softer, also with the room.
#[test]
fn the_timed_stage_is_that_of_two_loudspeakers() {
    // Hz, dB, microseconds, from design/timed_design.py, which uses other formulas.
    let speakers = [(200.0, 0.06, 391.8), (400.0, 0.77, 402.5), (800.0, 3.99, 352.2), (1000.0, 4.86, 319.7), (1200.0, 4.93, 299.1), (4000.0, 5.92, 28.1), (8000.0, 7.88, 21.0)];
    for rate in [32_000, 44_100, 96_000, 705_600] {
        let mut part = Timed::new(rate, Kept::Timed, &[], None).unwrap();
        let (at, n) = (rate as usize / 100, rate as usize / 50 + part.delay());
        let mut x = [vec![0.0; n], vec![0.0; n]];
        x[0][at] = 0.1;
        let [near, far] = run(&mut part, &x, 1);
        for (hz, level, us) in speakers {
            let r = dft(&far, at, omega(hz, rate)) / dft(&near, at, omega(hz, rate));
            let (level_off, us_off) = (-db(r.norm()) - level, -r.arg() / omega(hz, 1) * 1e6 - us);
            // At 1200 Hz more level is the price for no larger hump.
            assert!(level_off.abs() < 0.4 && us_off.abs() < 3.0, "{rate} {hz}: {level_off} dB, {us_off} us");
        }
        for stage in [Kept::Timed, Kept::TimedRoom] {
            let mut part = Timed::new(rate, stage, &[], None).unwrap();
            let x: Vec<f64> = Noise(5).vec(n).iter().map(|v| 0.9 * v).collect();
            let [l, r] = run(&mut part, &[x.clone(), x.clone()], 9);
            let g = l[part.delay()] / x[0];
            assert!(l == r && (db(g) + 0.40).abs() < 0.03 && l[part.delay()..].iter().zip(&x).all(|(y, x)| (y - g * x).abs() < 1e-15), "{rate} {g}");
        }
    }
    assert!([22_050, 2_822_400].iter().all(|r| Timed::new(*r, Kept::Timed, &[], None).is_err()));
}

/// The room's reflections change the tone of the middle at each ear, one up where the other goes down: together never by more than this.
#[test]
fn the_room_keeps_the_tone_of_both_ears_together() {
    for rate in [32_000, 44_100, 48_000, 88_200, 96_000, 192_000, 768_000] {
        let mut s = Stage::new(StageSpec { strength: 1.0, room: true }, rate).unwrap();
        let n = rate as usize / 16;
        let (mut l, mut r) = (vec![0.0; n], vec![0.0; n]);
        (l[0], r[0]) = (1.0, 1.0);
        s.process(&mut l, &mut r);
        let mut most = [0.0f64; 2];
        // One auditory band at a time.
        for centre in sweep(60.0, 15_000.0, 60) {
            let wide = 24.7 * (4.37e-3 * centre + 1.0);
            let power = (0..24).map(|i| omega(centre + wide * ((i as f64 + 0.5) / 24.0 - 0.5), rate)).map(|w| [dft(&l, 0, w).norm_sqr() / 24.0, dft(&r, 0, w).norm_sqr() / 24.0]).fold([0.0; 2], |a, b| [a[0] + b[0], a[1] + b[1]]);
            let both = 5.0 * (0.5 * (power[0] + power[1])).log10() * 2.0;
            most = [most[0].max(both.abs()), most[1].max(power.map(|p| (10.0 * p.log10()).abs()).into_iter().fold(0.0, f64::max))];
        }
        println!("{rate} Hz: the middle in auditory bands moves by {:.2} dB at both ears together, by {:.2} dB at one", most[0], most[1]);
        assert!(most[0] < 0.35 && most[1] < 0.5);
    }
}

/// Six seconds of noise with the long-term spectrum of music, most of it in the middle.
fn like_music(rate: u32) -> Pair {
    let coloured = |seed: u64| {
        let mut x = Noise(seed).vec(6 * rate as usize);
        for (kind, hz) in [(Kind::HighPass1, 40.0), (Kind::LowPass1, 150.0)] {
            let s = Section::new(kind, hz, Width::Q(0.7), 0.0).unwrap().design(rate as f64, Curve::Analog).unwrap();
            dsp_tone::biquad::Cascade::new(s).process(&mut x);
        }
        x
    };
    let (m, s) = (coloured(1), coloured(2));
    [1.0, -1.0].map(|sign| m.iter().zip(&s).map(|(m, s)| m + sign * 0.4 * s).collect())
}
fn loudness(rate: u32, y: &Pair) -> f64 {
    let mut meter = Analyser::new(rate, &[1.0, 1.0]);
    meter.feed(&[&y[0], &y[1]]);
    meter.finish().loudness().unwrap()
}

/// On and off are equally loud by a second view, the meter of broadcasting (ITU-R BS.1770), and equally late.
#[test]
fn on_and_off_are_alike_in_level_and_in_step() {
    let (dir, rate) = (folder("stage-alike"), 48_000);
    let x = like_music(rate);
    for text in ["stage out0 out1", "stage out0 out1 room=yes", "headphone out0 out1 \"usual.txt\"", "stage out0 out1\nheadphone out0 out1 \"usual.txt\" boost=0"] {
        let mut part = build(text, rate, &dir);
        let late = part.delay();
        let loud = |y: &Pair| loudness(rate, y);
        let on = loud(&run(&mut part, &x, 1));
        part.set_headphones(false);
        part.reset();
        let y = run(&mut part, &x, 1);
        let ears = part.ears().unwrap();
        println!("{text:?}: {:.2} dB taken off, the plain sound at {:.2} dB; the other meter finds it {:+.2} dB louder", ears.trim_db(), ears.without_db(), loud(&y) - on);
        assert!((loud(&y) - on).abs() < 0.8 && ears.without_db() <= 0.0);
        let g = from_db(ears.without_db());
        assert!(y[1][late..].iter().zip(&x[1]).all(|(y, x)| (y - g * x).abs() < 1e-15), "off is a copy, as late as the other");
    }
}

/// `headphone-level-kept`: music stays as loud, the level of the measuring microphone does not matter, a narrow dip is not filled up narrowly,
/// and both ears get the same.
#[test]
fn the_other_correction_keeps_the_level() {
    let (dir, rate) = (folder("stage-kept"), 48_000);
    let m = Measured::read(&dir.join("usual.txt")).unwrap();
    let x = like_music(rate).map(|x| x.iter().map(|v| 0.25 * v).collect());
    let quiet = |stage, m: &Measured| loudness(rate, &run(&mut Timed::new(rate, stage, std::slice::from_ref(m), None).unwrap(), &x, 1)) - loudness(rate, &x);
    let louder = [quiet(Kept::Off, &m), quiet(Kept::Timed, &m)];
    println!("louder than without by {louder:.2?} dB");
    assert!(louder.iter().all(|d| d.abs() < 0.8));

    let curve = |m: &Measured, target: Option<&Measured>, at: &[f64]| -> Vec<f64> {
        let mut part = Timed::new(rate, Kept::Off, std::slice::from_ref(m), target).unwrap();
        let mut x = [vec![0.0; 24_000], vec![0.0; 24_000]];
        (x[0][0], x[1][0]) = (0.1, 0.1);
        let y = run(&mut part, &x, 2);
        assert!(y[0] == y[1]);
        at.iter().map(|hz| db(10.0 * dft(&y[0], part.delay(), omega(*hz, rate)).norm())).collect()
    };
    let at: Vec<f64> = sweep(20.0, 20_000.0, 60).collect();
    let flat = Measured { db: vec![92.0; m.hz.len()], ..m.clone() };
    let (a, b) = (curve(&m, None, &at), curve(&m, Some(&flat), &at));
    assert!(a.iter().zip(&b).all(|(a, b)| (a - b).abs() < 1e-3 && *a < 4.51), "{a:.2?} {b:.2?}");
    assert!(a[0] - a[at.len() / 2] < 0.0 || a.iter().any(|v| *v < -2.0), "it does correct");
    let dip = Measured::parse("20 0\n2000 0\n7000 0\n8000 0\n8500 -14\n9100 0\n12000 0\n20000 0").unwrap();
    let y = curve(&dip, None, &[7800.0, 8500.0, 9300.0]);
    assert!(y[1] < 3.0 && y[1] - 0.5 * (y[0] + y[2]) < 0.5, "{y:.2?}");
}

/// Its line is a whole setup, read once.
#[test]
fn the_other_correction_is_a_setup_of_its_own() {
    use dsp_api::{Registry, registry::Setup as Stream};
    let dir = folder("stage-kept-line");
    let add = |text: &str| {
        let mut r = Registry::new();
        std::fs::write(dir.join("my.tone"), text).unwrap();
        dsp_tone::register(&mut r, &[("my", &dir.join("my.tone"))]).map(|_| r)
    };
    for bad in ["", " \"none.txt\"", " \"usual.txt\" stage=front", " \"usual.txt\" boost=3", " \"usual.txt\"\noptions trim=off", " stage=timed"] {
        assert!(add(&format!("headphone-level-kept{bad}")).is_err(), "{bad}");
    }
    let r = add("# mine\nheadphone-level-kept \"usual.txt\" \"wild.txt\" target=\"usual.txt\" stage=timed-room  # both").unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    let make = |rate_hz, channels| r.linked_process("my").unwrap()(&Stream { rate_hz, bits: 32, channels });
    assert!(make(44_100, 2).is_some() && make(705_600, 2).is_some() && make(44_100, 1).is_none());
}

/// Switched while a low tone plays: what the change adds outside the tone must stay inaudible.
#[test]
fn it_goes_on_and_off_without_a_click() {
    let (dir, rate, n) = (folder("stage-click"), 48_000, 48_000);
    let x: Pair = [1.0, 0.2].map(|g| (0..n).map(|i| 0.7 * g * (omega(50.0, rate) * i as f64).sin()).collect());
    let mut part = build("stage out0 out1 room=yes\nheadphone out0 out1 \"usual.txt\"", rate, &dir);
    let mut y = x.clone();
    for i in 0..n / 100 {
        // Also asked for again and again while the fade runs.
        part.set_headphones(i / 60 % 2 == 0 || i % 60 == 1);
        let [l, r] = &mut y;
        let at = 100 * i..100 * (i + 1);
        part.process(&mut [&mut l[at.clone()], &mut r[at]]);
    }
    for y in &mut y {
        let pass = Section::new(Kind::HighPass, 1000.0, Width::Q(0.707), 0.0).unwrap().design(rate as f64, Curve::Analog).unwrap();
        dsp_tone::biquad::Cascade::new(std::iter::repeat_n(pass, 4).flatten()).process(y);
        let residue = db(y[n / 10..].iter().fold(0.0, |a, v| a.max(v.abs())));
        println!("switched eight times: loudest residue above 1 kHz {residue:.1} dBFS");
        assert!(residue < -78.0);
    }
}

/// The estimate against design/headphone_fit.py, which the studies were made with.
#[test]
fn the_correction_is_that_of_the_studies() {
    let hz: Vec<f64> = (0..240).map(|i| 20.0 * (i as f64 / 24.0).exp2()).collect();
    let m = |k: f64| Measured { db: hz.iter().map(|f| 5.0 * (k * f.log2()).sin() + 3.0 * (0.7 * f.log2()).cos() - 8.0 * (-0.5 * ((f / 8000.0).log2() / 0.1).powi(2)).exp()).collect(), hz: hz.clone(), degrees: None };
    let print = |c: &dsp_tone::correction::Correction| AT.map(|f| c.db(f));
    for (files, rigs, boost, want) in [(vec![m(2.0)], 1, 4.0, ONE), (vec![m(2.0), m(2.3), m(1.8)], 2, 12.0, THREE)] {
        let got = print(&estimate(&files, None, &HeadphoneSpec { rigs, most_boost: boost }).unwrap());
        println!("{got:.2?}");
        assert!(got.iter().zip(want).all(|(a, b)| (a - b).abs() < 0.05), "wanted {want:?}");
    }
    let bad = |hz: &[f64]| estimate(&[Measured { hz: hz.to_vec(), db: vec![0.0; hz.len()], degrees: None }], None, &HeadphoneSpec::default()).is_err();
    let huge = Measured { db: hz.iter().map(|f| 1e307 * (9.0 * f.log2()).sin()).collect(), hz: hz.clone(), degrees: None };
    assert!(estimate(&[huge], None, &HeadphoneSpec::default()).is_err());
    assert!(bad(&[1000.0, 2000.0]) && bad(&[20.0, 10.0]) && bad(&[]) && bad(&[f64::NAN, 20_000.0]));
}
// Made by design/headphone_golden.py.
const AT: [f64; 12] = [25.0, 50.0, 100.0, 200.0, 500.0, 1000.0, 2000.0, 4000.0, 6000.0, 8000.0, 10_000.0, 14_000.0];
const ONE: [f64; 12] = [2.286, 4.000, -2.558, -3.198, 1.336, -6.213, -0.440, 4.000, 2.762, 2.434, 0.403, 0.525];
const THREE: [f64; 12] = [2.575, 3.773, -0.820, -2.538, -2.754, -1.288, -2.152, 0.898, 3.760, 6.895, 3.834, 1.468];

/// Points of the loudness model that are known: both ears are 1.5 times as loud as one, which is worth 5 to 8 dB of level.
#[test]
fn the_loudness_model_knows_two_ears() {
    let one = C::new(1.0, 0.0);
    let no = C::new(0.0, 0.0);
    let both = |_: f64| [[one, no], [no, one]];
    assert!(dsp_tone::alike::louder_db(&both, &both).abs() < 1e-9);
    let half = |_: f64| [[0.5 * one, no], [no, 0.5 * one]];
    assert!((dsp_tone::alike::louder_db(&half, &both) + 6.0206).abs() < 1e-6);
    let left = |_: f64| [[one, no], [no, no]];
    let d = dsp_tone::alike::louder_db(&left, &both);
    println!("one ear instead of two is like {d:.1} dB");
    assert!((-8.0..-5.0).contains(&d));
}

/// Every example on the page is built and runs.
#[test]
fn the_examples_on_the_page_run() {
    let dir = folder("stage-page");
    let text = include_str!("../../../../../docs/dsp/stage.md");
    for name in ["my headphone.txt", "harman over-ear 2018.txt", "a.txt", "b.txt", "c1.txt", "c2.txt", "target.txt"] {
        std::fs::copy(dir.join("usual.txt"), dir.join(name)).unwrap();
    }
    let examples: Vec<&str> = text.split("```setup\n").skip(1).map(|s| s.split("```").next().unwrap()).collect();
    assert_eq!(examples.len(), 4);
    for e in examples {
        let x = Noise(3).vec(20_000);
        assert!(largest(&run(&mut build(e, 48_000, &dir), &[x.clone(), x], 1)) > 0.3, "{e}");
    }
}

/// A setup for a headphone comes with its partner; the three without a file are there too.
#[test]
fn a_setup_comes_with_the_plain_sound() {
    use dsp_api::{Kind, Registry, registry::Setup as Stream};
    let dir = folder("stage-register");
    std::fs::write(dir.join("my.tone"), "stage out0 out1\nheadphone out0 out1 \"usual.txt\"").unwrap();
    let mut r = Registry::new();
    dsp_tone::register_stages(&mut r);
    dsp_tone::register(&mut r, &[("my", &dir.join("my.tone"))]).unwrap();
    let delay = |name: &str, rate_hz, channels| r.linked_process(name).unwrap()(&Stream { rate_hz, bits: 32, channels }).map(|p| p.delay());
    for (a, b) in [("speakers-30", "speakers-30-off"), ("my", "my-off")] {
        for rate in [44_100, 768_000, 2_822_400] {
            assert!(delay(a, rate, 2).is_some() && delay(a, rate, 2) == delay(b, rate, 2));
        }
        assert!(delay(a, 48_000, 6).is_some() && delay(a, 48_000, 1).is_none());
    }
    for name in ["speakers-30-timed", "speakers-30-timed-room"] {
        assert!(delay(name, 44_100, 2).is_some() && delay(name, 44_100, 1).is_none());
    }
    println!("{}", r.about(Kind::Process, "my").unwrap().summary);
    assert!(r.about(Kind::Process, "my").unwrap().summary.contains("dB off"));
    // With a test tone there is no partner: it would play the noise too.
    std::fs::write(dir.join("noise.tone"), "stage out0 out1\ntesttone level=-20dB").unwrap();
    dsp_tone::register(&mut r, &[("noise", &dir.join("noise.tone"))]).unwrap();
    assert!(r.has(Kind::Process, "noise") && !r.has(Kind::Process, "noise-off"));
    // A name that is taken is told, not covered up.
    assert!(dsp_tone::register(&mut r, &[("my-off", &dir.join("my.tone"))]).is_err());
}

/// What cannot be meant is refused with words.
#[test]
fn mistakes_are_told() {
    let dir = folder("stage-mistakes");
    let refused = |text: &str| Setup::parse(text, &dir).and_then(Setup::with_files).and_then(|s| all_channels(&s, 48_000, 2)).is_err();
    for text in [
        "stage out0", "stage out0 out0", "stage out0 out1 strength=1.1", "stage out0 out1 strength=nan", "stage out0 out1 rooms=yes", "stage out0 out1\nstage out0 out1", "stage out0 out2",
        "headphone out0 \"usual.txt\"", "headphone out0 out1", "headphone out0 out1 \"none.txt\"", "headphone out0 out1 \"usual.txt\" rigs=2", "headphone out0 out1 \"usual.txt\" boost=13",
        "headphone out0 out1 \"usual.txt\" boost=-1", "headphone out0 out1 \"usual.txt\"\nheadphone out1 \"usual.txt\"", "stage out0 out1\nheadphone out0 out2 \"usual.txt\"", "stage out0 out1\nloudness out0 out1",
    ] {
        assert!(refused(text), "{text}");
    }
    assert!(!refused("stage out0 out1\nheadphone out0 out1 \"usual.txt\" \"usual.txt\" rigs=2 boost=0dB target=\"usual.txt\""));
    // Whoever builds the parts by hand must not lose the lines without a word.
    assert!(dsp_tone::matrix::Matrix::new(&setup("pipe in0 > out0\npipe in1 > out1\nstage out0 out1", &dir), 48_000, 2, 2, 0.0).is_err());
}
