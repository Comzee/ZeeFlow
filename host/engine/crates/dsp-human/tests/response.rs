// SPDX-License-Identifier: MIT
//! What docs/dsp/human.md promises, seen through the registry and in the taps.
use dsp_api::{FirDesign, Registry};
use dsp_human::{Human, Loss, R26_HZ};
use std::f64::consts::{PI, TAU};

const RATES: [(u32, u32); 6] = [(44_100, 705_600), (48_000, 768_000), (88_200, 705_600), (96_000, 768_000), (176_400, 705_600), (192_000, 768_000)];

fn design(source: u32, loss: Option<Loss>) -> Human {
    if source < 88_200 { Human::Cd(loss) } else { Human::Hires(loss) }
}

/// Level in dB and delay against the centre in microseconds.
fn at(fir: &dsp_api::Fir, output: u32, hz: f64) -> (f64, f64) {
    let (mut re, mut im) = (0.0, 0.0);
    for (i, t) in fir.taps.iter().enumerate() {
        let (s, c) = (TAU * hz * (i as f64 - fir.centre) / output as f64).sin_cos();
        re += t * c;
        im -= t * s;
    }
    (20.0 * (re.hypot(im) / fir.up as f64).log10(), -im.atan2(re) / (TAU * hz) * 1e6)
}

/// What the R26 does to it: one pole, and the steps it holds.
fn r26(output: u32, hz: f64) -> f64 {
    let held = PI * hz / output as f64;
    20.0 * (held.sin() / held).log10() - 10.0 * (1.0 + (hz / R26_HZ).powi(2)).log10()
}

#[test]
fn flat_and_on_time_to_19_khz_alone_or_behind_the_r26() {
    for (source, output) in RATES.into_iter().chain([(44_100, 352_800), (96_000, 384_000)]) {
        for loss in [None, Some(Loss { pole_hz: R26_HZ, dac_hz: output })] {
            let fir = design(source, loss).design(source, output).unwrap();
            let behind = |hz| if loss.is_some() { r26(output, hz) } else { 0.0 };
            for hz in [20.0, 1_000.0, 5_000.0, 10_000.0, 15_000.0, 18_000.0, 19_000.0] {
                let (db, late) = at(&fir, output, hz);
                assert!((db + behind(hz)).abs() < 0.005 && late.abs() < 0.05, "{source} {loss:?} at {hz} Hz: {db} dB, {late} us");
            }
            let db = at(&fir, output, 20_000.0).0 + behind(20_000.0);
            assert!((-0.05..0.005).contains(&db), "{source} at 20 kHz: {db}");
        }
    }
}

#[test]
fn the_plain_ones_never_lift_and_all_are_closed_above_their_edge() {
    for (source, output) in RATES {
        let fir = design(source, None).design(source, output).unwrap();
        for k in 0..400 {
            let hz = 100.0 * k as f64 + 1.0;
            assert!(at(&fir, output, hz).0 < 0.001, "{source} at {hz} Hz");
        }
        let from = if source < 88_200 { source as f64 - 18_900.0 } else { 44_150.0 };
        for k in 0..300 {
            let hz = from + (output as f64 / 2.0 - from) * k as f64 / 300.0;
            assert!(at(&fir, output, hz).0 < -240.0, "{source} at {hz} Hz");
        }
    }
}

#[test]
fn the_samples_of_a_cd_pass_unchanged() {
    for (source, output) in &RATES[..2] {
        let fir = Human::Cd(None).design(*source, *output).unwrap();
        let centre = fir.centre as usize;
        for (i, t) in fir.taps.iter().enumerate().filter(|(i, _)| i.abs_diff(centre) % 16 == 0) {
            assert!((t - if i == centre { 1.0 } else { 0.0 }).abs() < 1e-12, "{source}: tap {i} is {t}");
        }
    }
}

#[test]
fn it_rings_for_less_than_half_a_millisecond() {
    for (source, output) in RATES {
        let fir = design(source, None).design(source, output).unwrap();
        let centre = fir.centre as usize;
        let loud: Vec<usize> = (0..fir.taps.len()).filter(|i| fir.taps[*i].abs() > 1e-3 * fir.taps[centre]).collect();
        let ms = |n: usize| n as f64 * 1e3 / output as f64;
        let (before, after) = if source < 88_200 { (0.28, 0.50) } else { (0.13, 0.15) };
        assert!(ms(centre - loud[0]) < before && ms(loud[loud.len() - 1] - centre) < after, "{source}");
    }
}

/// Also across the families, where a second filter follows: tones keep their level and place, whatever the blocks.
#[test]
fn tones_come_out_right_from_the_stream() {
    let mut r = Registry::new();
    dsp_human::register(&mut r);
    for (name, source, output) in [
        ("human", 44_100, 705_600), ("human", 44_100, 768_000), ("human", 48_000, 705_600), ("human", 44_100, 96_000),
        ("human", 48_000, 96_000), ("human-hires", 88_200, 768_000), ("human-hires", 192_000, 705_600), ("human-hires", 96_000, 192_000),
    ] {
        let mut pair = r.filter(name).unwrap()(source, output, 2).unwrap();
        let sample = |i: u32, rate: u32| [113u64, 9_871, 18_963].iter().map(|f| 0.25 * (TAU * ((i as u64 * f) % rate as u64) as f64 / rate as f64).cos()).sum::<f64>();
        let x: Vec<f64> = (0..source / 5).map(|i| sample(i, source)).collect();
        let (mut whole, mut parts) = (Vec::new(), Vec::new());
        pair[0].process(&x, &mut whole);
        pair[0].flush(&mut whole);
        x.chunks(277).for_each(|b| pair[1].process(b, &mut parts));
        pair[1].flush(&mut parts);
        assert_eq!(whole, parts);
        for i in output / 16..output / 8 {
            let error = whole[i as usize] - sample(i, output);
            assert!(error.abs() < 1e-7, "{name} {source} to {output} at {i}: {error:e}");
        }
    }
}

#[test]
fn what_it_cannot_do_is_refused() {
    let mut r = Registry::new();
    dsp_human::register(&mut r);
    for (name, source, output) in [
        ("human", 44_100, 48_000), ("human", 44_100, 44_100), ("human", 88_200, 705_600), ("human", 0, 705_600), ("human", 44_100, u32::MAX),
        ("human-hires", 44_100, 705_600), ("human-hires", 192_000, 48_000), ("human-r26", 44_100, 176_400), ("human-r26-hires", 88_200, 176_400),
    ] {
        assert!(r.filter(name).unwrap()(source, output, 2).is_none(), "{name} {source} {output}");
    }
    assert!(r.filter("human").unwrap()(44_100, 705_600, 0).is_none());
}
