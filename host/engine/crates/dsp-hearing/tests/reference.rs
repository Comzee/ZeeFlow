// SPDX-License-Identifier: MIT
//! The model against the same formulas written a second time in Python (`design/ear_reference.py`), and against what is known of hearing.

#[path = "reference/table.rs"]
mod table;
use dsp_hearing::Ear;
use dsp_hearing::check::{self, Kind};

struct Dice(u64);
impl Dice {
    fn throw(&mut self) -> f64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        (self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 11) as f64 / (1u64 << 53) as f64
    }
    fn hiss(&mut self) -> f64 {
        self.throw() - self.throw()
    }
}

const TAU: f64 = std::f64::consts::TAU;

fn passage(rate: u32, frames: usize) -> Vec<[f64; 2]> {
    let mut dice = Dice(1234567);
    let partials = [110.0, 220.7, 331.0, 555.0, 880.0, 1320.0, 2217.0, 3520.0, 5000.0, 7900.0, 11000.0];
    (0..frames)
        .map(|n| {
            let (t, hiss) = (n as f64 / rate as f64, dice.hiss());
            let mut x = [0.0; 2];
            for (i, f) in partials.iter().enumerate() {
                let i = i as f64;
                x[0] += 0.2 / (i + 1.5) * (TAU * f * t + i).sin();
                x[1] += 0.2 / (i + 1.5) * (TAU * f * 1.001 * t + 2.0 * i).sin();
            }
            let beat = (-60.0 * (t % 0.25)).exp();
            [x[0] + 0.1 * hiss * beat, x[1] + 0.08 * hiss * beat]
        })
        .collect()
}

fn words(x: &[[f64; 2]]) -> Vec<i32> {
    x.iter().flatten().map(|x| (x * 2f64.powi(31)).round_ties_even() as i32).collect()
}

fn version(a: &[[f64; 2]], rate: u32, name: &str) -> Vec<[f64; 2]> {
    let mut dice = Dice(99);
    let before = |n: usize| if n == 0 { [0.0; 2] } else { a[n - 1] };
    let click = (0.24 * rate as f64) as usize;
    a.iter().enumerate().map(|(n, x)| match name {
        "softer by 0.2 dB" => x.map(|x| x * 10f64.powf(-0.01)),
        "noise of 13 bits" => x.map(|x| x + dice.hiss() * 2f64.powi(-12)),
        "a click ahead of a beat" => x.map(|x| x + if (click..click + 3).contains(&n) { 0.002 } else { 0.0 }),
        "a tone at 3 kHz, -95 dBFS" => x.map(|x| x + 10f64.powf(-95.0 / 20.0) * (TAU * 3000.0 * n as f64 / rate as f64).sin()),
        "5 frames late" => if n < 5 { [0.0; 2] } else { a[n - 5] },
        "treble up" => { let b = before(n); [x[0] + 0.3 * (x[0] - b[0]), x[1] + 0.3 * (x[1] - b[1])] }
        _ => panic!("{name}"),
    }).collect()
}

#[test]
fn both_versions_of_the_model_say_the_same() {
    for &(rate, name, noise, burst, level, blend, gain) in table::TABLE {
        let ear = Ear::new(rate, 110.0).unwrap();
        let a = passage(rate, (0.7 * rate as f64) as usize);
        let (a, b) = (words(&a), words(&version(&a, rate, name)));
        let h = ear.compare(&a, &b, 0.0);
        let near = |x: f64, want: f64, what: &str| assert!(x == want || (x - want).abs() < 0.002, "{rate} {name}: {what} {x}, the reference has {want}");
        near(h.noise.db, noise, "noise");
        near(h.burst.db, burst, "burst");
        near(h.level.db, level, "level");
        // Where the middle adds nothing both have only rounding left, far below anything.
        near(h.blend.db.max(-120.0), blend.max(-120.0), "blend");
        near(ear.loudness(&b).gain_to(&ear.loudness(&a)).unwrap(), gain, "gain");
    }
}

#[test]
fn the_same_twice_is_no_difference() {
    let ear = Ear::new(44_100, 120.0).unwrap();
    let a = words(&passage(44_100, 30_000));
    let h = ear.compare(&a, &a, 0.0);
    assert_eq!(h.worst_db(), f64::NEG_INFINITY);
    assert_eq!(h.blend.db, f64::NEG_INFINITY);
    assert_eq!(ear.loudness(&a).gain_to(&ear.loudness(&a)), Some(0.0));
    assert_eq!(ear.lag(&a, &a), 0);
}

/// Known answers: 0.2 dB on broadband sound is the edge of what anyone tells apart; the last bit of 24 is far below the threshold; 0.5 dB is above it.
#[test]
fn known_differences_lie_where_they_should() {
    let ear = Ear::new(44_100, 110.0).unwrap();
    let mut dice = Dice(5);
    let hiss: Vec<i32> = (0..88_200).map(|_| (dice.hiss() * 0.1 * 2f64.powi(31)) as i32).collect();
    let softer = |db: f64| check::made(&hiss, 2, 32, 44_100, Kind::Level, db);
    let level = |db: f64| ear.compare(&hiss, &softer(db), 0.0).level.db;
    assert!((-1.5..1.0).contains(&level(0.2)), "0.2 dB: {:.2}", level(0.2));
    assert!((6.5..9.0).contains(&level(0.5)), "0.5 dB: {:.2}", level(0.5));
    let last_bit = ear.compare(&hiss, &check::made(&hiss, 2, 32, 44_100, Kind::Noise, 24.0), 0.0).worst_db();
    assert!(last_bit < -15.0, "24 bits: {last_bit:.1}");
    let quiet = vec![0; 88_200];
    let noise = |bits: f64| ear.compare(&quiet, &check::made(&quiet, 2, 32, 44_100, Kind::Noise, bits), 0.0).worst_db();
    assert!(noise(13.0) > 10.0 && noise(24.0) < -15.0, "13 bits in silence {:.1}, 24 bits {:.1}", noise(13.0), noise(24.0));
}

#[test]
fn a_delay_is_found_to_the_frame() {
    for rate in [44_100, 705_600] {
        let ear = Ear::new(rate, 110.0).unwrap();
        let a = passage(rate, (0.2 * rate as f64) as usize);
        let most = (0.0019 * rate as f64) as usize;
        for late in [1, 7, most] {
            let b: Vec<_> = (0..a.len()).map(|n| if n < late { [0.0; 2] } else { a[n - late].map(|x| -0.9 * x) }).collect();
            assert_eq!(ear.lag(&words(&a), &words(&b)), late as i64, "{rate} Hz, turned over");
            assert_eq!(ear.lag(&words(&b), &words(&a)), -(late as i64));
        }
    }
}

#[test]
fn what_cannot_be_measured_is_refused() {
    assert!(Ear::new(8000, 110.0).is_none() && Ear::new(44_100, 10.0).is_none() && Ear::new(44_100, f64::NAN).is_none());
    let ear = Ear::new(48_000, 110.0).unwrap();
    // Too short, silent, or one side silent: no guess.
    assert_eq!(ear.compare(&[1; 100], &[2; 100], 0.0).worst_db(), f64::NEG_INFINITY);
    let (quiet, loud) = (vec![0; 20_000], words(&passage(48_000, 10_000)));
    assert_eq!(ear.loudness(&quiet).gain_to(&ear.loudness(&loud)), None);
    assert_eq!(ear.loudness(&loud).gain_to(&ear.loudness(&quiet)), None);
    assert!(check::steps(&ear, &quiet, 2, 32, 48_000, Kind::Noise).is_none() || check::steps(&ear, &quiet, 2, 32, 48_000, Kind::Noise).unwrap()[0].over_db > 14.0);
}

#[test]
fn the_steps_go_from_plain_to_hard() {
    let (rate, ear) = (44_100, Ear::new(44_100, 110.0).unwrap());
    let music = words(&passage(rate, 44_100));
    for kind in Kind::ALL {
        let steps = check::steps(&ear, &music, 2, 32, rate, kind).unwrap();
        println!("{}: {steps:?}", kind.id());
        assert!(steps[0].over_db >= 14.0 && steps[0].over_db > steps[1].over_db && steps[1].over_db > steps[2].over_db, "{steps:?}");
    }
    // Nothing above 3 kHz: a low-pass changes nothing, so the check is one of level.
    let dull: Vec<_> = (0..44_100usize).map(|n| [0.3 * (TAU * 440.0 * n as f64 / 44_100.0).sin(); 2]).collect();
    assert_eq!(check::steps(&ear, &words(&dull), 2, 32, rate, Kind::LowPass).unwrap()[0].kind, Kind::Level);
}

/// The low-pass takes away what is above it, leaves alone what is below, and does not come late.
#[test]
fn the_low_pass_is_one() {
    for (rate, hz) in [(44_100, 16_000.0), (192_000, 10_000.0)] {
        let tone = |f: f64| -> Vec<i32> { (0..rate as usize / 2).map(|n| (0.5 * (TAU * f * n as f64 / rate as f64).sin() * 2f64.powi(23)) as i32).collect() };
        let error = |f: f64, want: f64| {
            let (x, y) = (tone(f), check::made(&tone(f), 1, 24, rate, Kind::LowPass, hz));
            let middle = rate as usize / 8..rate as usize * 3 / 8;
            let worst = middle.map(|n| (y[n] as f64 - want * x[n] as f64 * 256.0).abs()).fold(0.0, f64::max);
            20.0 * (worst / 2f64.powi(30)).log10()
        };
        assert!(error(hz - 1100.0, 1.0) < -70.0, "{rate}: {:.1}", error(hz - 1100.0, 1.0));
        assert!(error(hz + 100.0, 0.0) < -70.0, "{rate}: {:.1}", error(hz + 100.0, 0.0));
    }
}
