// SPDX-License-Identifier: MIT
//! Cross-feed, loudness and the correction of a measured response.
mod common;
use common::*;
use num_complex::Complex64 as C;
use std::f64::consts::{PI, TAU};
use dsp_api::Process;
use dsp_tone::correction::*;
use dsp_tone::crossfeed::{Crossfeed, CrossfeedSpec, Kind as Cross, PRESETS};
use dsp_tone::ir::Ir;
use dsp_tone::loudness::{Loudness, LoudnessSpec};
use dsp_tone::section::*;

/// Direct and crossed response of a cross-feed, from a pulse in the left channel.
fn paths(spec: CrossfeedSpec, rate: u32) -> impl Fn(f64) -> (C, C) {
    let mut c = Crossfeed::new(spec, rate).unwrap();
    let (mut l, mut r) = (vec![0.0; rate as usize / 10], vec![0.0; rate as usize / 10]);
    l[0] = 1.0;
    c.process(&mut l, &mut r);
    move |f| (dft(&l, 0, omega(f, rate)), dft(&r, 0, omega(f, rate)))
}

#[test]
fn crossfeed_has_the_level_asked_for_at_every_rate() {
    for spec in PRESETS {
        let reference = paths(spec, 768_000);
        for rate in [44_100, 192_000] {
            let at = paths(spec, rate);
            let (direct, crossed) = at(10.0);
            assert!((db(direct.norm()) - db(crossed.norm()) - spec.level_db).abs() < 0.01, "level difference in the bass");
            assert!(db((direct + crossed).norm()).abs() < 0.01, "mono bass keeps its level");
            for f in sweep(20.0, 20_000.0, 40) {
                let ((a, b), (x, y)) = (at(f), reference(f));
                assert!((db(a.norm()) - db(x.norm())).abs() < 0.005 && (db(b.norm()) - db(y.norm())).abs() < 0.005, "same at every rate, {f}");
            }
            // The crossed sound arrives later, as it does round a head: phase delay at 200 Hz.
            let (a, b) = at(200.0);
            let late = -(b * a.conj()).arg() / (TAU * 200.0) * 1e6;
            let mono: Vec<f64> = sweep(20.0, 20_000.0, 60).map(|f| at(f)).map(|(a, b)| db((a + b).norm())).collect();
            let spread = mono.iter().cloned().fold(f64::MIN, f64::max) - mono.iter().cloned().fold(f64::MAX, f64::min);
            println!("{spec:?} at {rate}: crossed path {late:.0} us later at 200 Hz; mono within {spread:.2} dB");
            assert!((100.0..500.0).contains(&late) && spread < 2.0);
        }
    }
    assert!(Crossfeed::new(CrossfeedSpec { hz: 100.0, level_db: 6.0, kind: Cross::Bauer }, 44_100).is_err());
}

#[test]
fn the_other_crossfeed_leaves_the_middle_alone() {
    for spec in PRESETS.map(|p| CrossfeedSpec { kind: Cross::MiddleKept, ..p }) {
        let at = paths(spec, 44_100);
        let (direct, crossed) = at(10.0);
        assert!((db(direct.norm()) - db(crossed.norm()) - spec.level_db).abs() < 0.01, "level difference in the bass");
        assert!(sweep(20.0, 20_000.0, 40).map(at).all(|(a, b)| ((a + b).norm() - 1.0).abs() < 1e-12));
        let x = Noise(3).vec(5000);
        let (mut l, mut r) = (x.clone(), x.clone());
        Crossfeed::new(spec, 44_100).unwrap().process(&mut l, &mut r);
        assert!(l == x && r == x, "bit for bit");
        println!("{spec:?}: a tone gains {:.2} dB at worst", spec.peak_gain_db().unwrap());
        assert!((0.0..2.0).contains(&spec.peak_gain_db().unwrap()));
    }
    assert!(PRESETS.iter().all(|p| p.peak_gain_db().unwrap() < 1e-9), "the known kind never gains");
}

/// Volume and loudness together, as a host runs them: full-scale bass, played at -50 dB, and the knob turned to 0 dB at once.
#[test]
fn turning_the_volume_up_never_sends_the_boost_ahead() {
    let rate = 48_000;
    let loudest = |heed: bool| {
        let mut l = Loudness::new(LoudnessSpec::default(), rate, -50.0).unwrap();
        let mut x: Vec<f64> = (0..rate as usize).map(|i| (omega(30.0, rate) * i as f64).sin()).collect();
        let mut top = 0f64;
        for (i, block) in x.chunks_mut(256).enumerate() {
            let wanted = if i < 60 { -50.0 } else { 0.0 };
            l.set_volume(wanted);
            let volume = if heed { f64::min(wanted, l.safe_volume_db()) } else { wanted };
            l.process(block);
            top = block.iter().fold(top, |a, x| a.max((x * dsp_tone::from_db(volume)).abs()));
        }
        assert_eq!(l.safe_volume_db(), f64::INFINITY, "the volume asked for is reached");
        db(top)
    };
    let (heeding, not) = (loudest(true), loudest(false));
    println!("loudest moment: {heeding:.2} dBFS with the safe volume, {not:.2} dBFS without");
    assert!(heeding < 0.01 && not > 10.0);
}

#[test]
fn loudness_follows_the_volume() {
    let spec = LoudnessSpec::default();
    let level = |volume: f64, f: f64| {
        let rate = 48_000;
        let mut l = Loudness::new(spec.clone(), rate, volume).unwrap();
        let mut x = vec![0.0; 48_000];
        x[0] = 1.0;
        l.process(&mut x);
        db(dft(&x, 0, omega(f, rate)).norm())
    };
    assert!(level(-10.0, 30.0).abs() < 1e-9 && level(0.0, 30.0).abs() < 1e-9, "nothing at and above `to`");
    assert!(level(-50.0, 1000.0).abs() < 1.0);
    for f in [30.0, 100.0, 15_000.0] {
        let (full, half, below) = (level(-50.0, f), level(-30.0, f), level(-70.0, f));
        println!("{f} Hz: {half:.2} dB at -30, {full:.2} dB at -50");
        assert!((below - full).abs() < 1e-9 && (half - 0.5 * full).abs() < 0.15 * full.abs().max(1.0));
        let wanted: f64 = spec.at(-50.0).map(|s| db(s.analog(f).norm())).sum();
        assert!((full - wanted).abs() < 0.01);
    }
}

/// A shelf written with a slope keeps it at every volume, one written with a Q keeps the Q.
#[test]
fn loudness_changes_the_level_and_not_the_steepness() {
    let shelf = |w, g| Section::new(Kind::LowShelf, 80.0, w, g).unwrap();
    for w in [Width::Slope(0.5), Width::Q(0.4)] {
        let spec = LoudnessSpec { from_db: -60.0, to_db: -20.0, sections: vec![shelf(w, 20.0)] };
        for (volume, g) in [(-70.0, 20.0), (-60.0, 20.0), (-50.0, 15.0), (-30.0, 5.0), (-20.0, 0.0)] {
            let have = spec.at(volume).next().unwrap();
            for f in sweep(10.0, 2000.0, 40) {
                assert!((db(have.analog(f).norm()) - db(shelf(w, g).analog(f).norm())).abs() < 1e-9, "{w:?} at {volume} dB, {f} Hz");
            }
        }
    }
}

/// What `check` lets through stays below full scale at every volume, not only at the two ends of the range.
#[test]
fn a_boost_never_passes_what_the_volume_takes_away() {
    let mut n = Noise(12);
    let (mut let_through, mut worst) = (0, f64::MIN);
    for _ in 0..300 {
        let mut u = |a: f64, b: f64| a + (b - a) * (0.5 + 0.5 * n.next());
        let sections: Vec<Section> = (0..2).filter_map(|i| {
            let kind = [Kind::LowShelf, Kind::HighShelf, Kind::Peak][u(0.0, 2.999) as usize];
            let width = if i == 0 && kind != Kind::Peak { Width::Slope(u(0.2, 1.6)) } else { Width::Q(u(0.3, 3.0)) };
            Section::new(kind, u(4.0, 9.0).exp2() * 10.0, width, u(-10.0, 30.0)).ok()
        }).collect();
        let full = peak_gain_db(&sections);
        let spec = LoudnessSpec { from_db: -full - u(0.0, 0.5), to_db: u(-20.0, 0.0), sections };
        if spec.check().is_ok() {
            let_through += 1;
            for i in 0..=33 {
                let volume = spec.from_db + (spec.to_db - spec.from_db) * i as f64 / 33.0;
                worst = worst.max(volume + peak_gain_db(&spec.at(volume).collect::<Vec<_>>()));
            }
        }
    }
    println!("{let_through} setups let through; the loudest reaches {worst:+.3} dB");
    assert!(let_through > 50 && worst < 0.01, "{worst}");
}

/// A volume knob turned quickly: what the change adds outside the tone itself must stay inaudible.
#[test]
fn loudness_moves_without_clicks() {
    let (rate, n) = (48_000, 48_000);
    let tone: Vec<f64> = (0..n).map(|i| (omega(50.0, rate) * i as f64).sin()).collect();
    // Energy above 1 kHz, by a steep high-pass of our own.
    let clicks = |x: &[f64]| {
        let mut x = x.to_vec();
        let pass = Section::new(Kind::HighPass, 1000.0, Width::Q(0.707), 0.0).unwrap().design(rate as f64, Curve::Analog).unwrap();
        dsp_tone::biquad::Cascade::new(std::iter::repeat_n(pass, 4).flatten()).process(&mut x);
        db(x[n / 4..].iter().fold(0.0f64, |a, v| a.max(v.abs())))
    };
    let mut l = Loudness::new(LoudnessSpec::default(), rate, -10.0).unwrap();
    let mut x = tone.clone();
    for (i, block) in x.chunks_mut(480).enumerate() {
        if i >= 25 {
            l.set_volume(-10.0 - ((i - 25) as f64 * 3.0).min(40.0));
        }
        l.process(block);
    }
    let top = db(x.iter().fold(0.0f64, |a, v| a.max(v.abs())));
    println!("knob turned from -10 to -50 dB in 0.13 s: loudest residue above 1 kHz {:.1} dBFS, tone at {top:.1} dBFS", clicks(&x));
    assert!(clicks(&x) < -120.0);
    // Afterwards nothing remembers the way.
    let mut fresh = Loudness::new(LoudnessSpec::default(), rate, -50.0).unwrap();
    l.reset();
    let (mut a, mut b) = (tone.clone(), tone);
    l.process(&mut a);
    fresh.process(&mut b);
    assert_eq!(a, b);
}

/// An invented converter: sample-and-hold droop at 44.1 kHz, a second-order analog filter at 60 kHz, a coupling
/// capacitor at 2 Hz, 0.3 ms of delay, inverted. None of it describes a product.
fn converter(f: f64) -> C {
    let x = PI * f / 44_100.0;
    let s = C::new(0.0, f / 60_000.0);
    let c = C::new(0.0, f / 2.0);
    let held = C::from_polar(x.sin() / x, -x);
    -held / (s * s + s * 1.4 + 1.0) * (c / (c + 1.0)) * C::from_polar(1.0, -TAU * f * 0.3e-3) * 0.7
}
fn measurement(noise_db: f64) -> Measured {
    let mut noise = Noise(9);
    let mut text = String::from("* a header line\nFreq(Hz), SPL(dB), Phase(degrees)\n");
    for f in sweep(5.0, 21_500.0, 2000) {
        let h = converter(f);
        text += &format!("{f:.4}, {:.5}, {:.4}\n", db(h.norm()) + noise_db * noise.next(), h.arg().to_degrees());
    }
    Measured::parse(&text).unwrap()
}
/// Level (re 1 kHz) over the band and phase (without delay) after correction.
fn after(h: &Ir, lo: f64, hi: f64) -> f64 {
    let at = |f: f64| db((converter(f) * h.response(f)).norm());
    let middle = at(1000.0);
    sweep(lo, hi, 300).map(|f| (at(f) - middle).abs()).fold(0.0, f64::max)
}

#[test]
fn a_converter_is_made_flat() {
    let m = measurement(0.0);
    for rate in [44_100, 192_000, 705_600] {
        for phase in [CorrectionPhase::Minimum, CorrectionPhase::Linear, CorrectionPhase::Measured] {
            let spec = CorrectionSpec { phase, ..Default::default() };
            let h = Correction::new(&m, None, &spec).unwrap().fir(&spec, rate).unwrap();
            let left = after(&h, 25.0, 19_000.0);
            println!("{rate}, {phase:?}: {} taps, {} early; from {:.2} dB to {left:.4} dB, 1 kHz moved by {:.4} dB", h.taps.len(), h.lead, after(&Ir::unit(rate), 25.0, 19_000.0), db(h.response(1000.0).norm()));
            assert!(left < 0.02 && db(h.response(1000.0).norm()).abs() < 0.05);
            if phase == CorrectionPhase::Minimum {
                assert_eq!(h.lead, 0);
            }
            if phase == CorrectionPhase::Linear {
                assert!(sweep(10.0, 20_000.0, 50).all(|f| h.response(f).arg().abs() < 1e-3));
            }
            if rate > 100_000 {
                assert!(db(h.response(45_000.0).norm()).abs() < 0.02, "nothing an octave above the band");
            }
        }
    }
    // With the phase corrected as well, only the delay is left: compare turns after taking a straight line out.
    let spec = CorrectionSpec { phase: CorrectionPhase::Measured, ..Default::default() };
    let h = Correction::new(&m, None, &spec).unwrap().fir(&spec, 192_000).unwrap();
    let bend = |fixed: bool| {
        let p = |f: f64| (converter(f) * if fixed { h.response(f) } else { C::new(1.0, 0.0) } * C::from_polar(1.0, TAU * f * 0.3e-3)).arg_from(PI);
        let slope = (p(19_000.0) - p(2000.0)) / 17_000.0;
        sweep(50.0, 19_000.0, 100).map(|f| (p(f) - p(2000.0) - slope * (f - 2000.0)).to_degrees().abs()).fold(0.0, f64::max)
    };
    println!("phase off a straight line, 50 Hz to 19 kHz: {:.2} degrees before, {:.2} after", bend(false), bend(true));
    assert!(bend(true) < 0.1 * bend(false));
}
trait ArgFrom {
    fn arg_from(self, turn: f64) -> f64;
}
impl ArgFrom for C {
    /// Angle after taking out a half turn (the converter is inverted), so that it does not jump at 180 degrees.
    fn arg_from(self, turn: f64) -> f64 {
        (self * C::from_polar(1.0, turn)).arg()
    }
}

/// The same three points as different programs and countries write them.
#[test]
fn measurements_are_read_from_every_kind_of_text() {
    let want = Measured { hz: vec![20.0, 1000.0, 20_000.0], db: vec![-1.5, 0.0, 2.25], degrees: Some(vec![10.0, 0.5, -20.0]) };
    for text in [
        "* REW\n20 -1.5 10\n1000 0 0.5\n20000 2.25 -20",
        "\u{feff}20\t-1.5\t10\r\n1000\t0\t0.5\r\n20000\t2.25\t-20\r\n",
        "Hz,dB,deg\n20,-1.5,10\n1000,0,0.5\n20000,2.25,-20",
        "20, -1.5, 10\n1000, 0, 0.5\n20000, 2.25, -20",
        "Hz;dB;Grad\n20;-1,5;10\n1000,0;0;0,5\n20000;2,25;-20",
        "20,000 -1,500 10,0\n1000,000 0,000 0,5\n20000,000 2,250 -20,0",
    ] {
        assert_eq!(Measured::parse(text).unwrap(), want, "{text}");
    }
}

#[test]
fn corrections_stay_within_their_limits() {
    let m = measurement(0.0);
    let lift = |spec: CorrectionSpec, target: Option<&Measured>, f: f64| Correction::new(&m, target, &spec).unwrap().db(f);
    let plain = CorrectionSpec::default();
    let full = lift(plain, None, 19_000.0);
    assert!((lift(CorrectionSpec { strength: 0.5, ..plain }, None, 19_000.0) - 0.5 * full).abs() < 1e-9);
    assert_eq!(lift(CorrectionSpec { most_boost: 1.0, ..plain }, None, 19_000.0), 1.0);
    let target = Measured::parse("20 0\n2000 0\n10000 -5\n20000 -20").unwrap();
    assert!((lift(plain, Some(&target), 10_000.0) - (lift(plain, None, 10_000.0) - 5.0)).abs() < 0.1);
    assert!(lift(CorrectionSpec { most_cut: 3.0, ..plain }, Some(&target), 20_000.0) >= -3.0);
    // Noise in the measurement is not copied into the filter.
    let rough = measurement(1.0);
    let spec = CorrectionSpec { smooth: 1.0 / 3.0, ..plain };
    let h = Correction::new(&rough, None, &spec).unwrap().fir(&spec, 44_100).unwrap();
    println!("measured with +-1 dB of noise, smoothed over a third of an octave: flat within {:.2} dB", after(&h, 25.0, 19_000.0));
    assert!(after(&h, 25.0, 19_000.0) < 0.5);
    for bad in [CorrectionSpec { band_hz: (100.0, 50.0), ..plain }, CorrectionSpec { band_hz: (30_000.0, 40_000.0), ..plain }, CorrectionSpec { strength: 2.0, ..plain }, CorrectionSpec { most_boost: -1.0, ..plain }] {
        assert!(Correction::new(&m, None, &bad).is_err());
    }
    let no_phase = Measured::parse("20 0\n20000 1").unwrap();
    assert!(Correction::new(&no_phase, None, &CorrectionSpec { phase: CorrectionPhase::Measured, ..plain }).is_err());
    assert!(Measured::parse("hello\n").is_err() && Measured::parse("100 NaN\n200 inf\n").is_err());
}

#[test]
fn a_limit_shortens_the_pre_ringing_of_a_correction() {
    let m = measurement(0.0);
    let early = |limit| {
        let spec = CorrectionSpec { phase: CorrectionPhase::Linear, limit, ..Default::default() };
        let h = Correction::new(&m, None, &spec).unwrap().fir(&spec, 192_000).unwrap();
        assert!(after(&h, 25.0, 19_000.0) < 0.02);
        let n = h.lead.saturating_sub(192); // 1 ms
        10.0 * (h.taps[..n].iter().map(|x| x * x).sum::<f64>() + 1e-30).log10()
    };
    let (free, limited) = (early(None), early(Some(0.001)));
    println!("energy more than 1 ms early: {free:.1} dB, with the limit {limited:.1} dB");
    assert!(limited < free && limited < -80.0);
}

/// Narrow peaks, corrected in the bass only: the curve has corners that ring softly for a second. None of that may turn
/// up before the music.
#[test]
fn a_room_filter_starts_at_time_zero() {
    let peaks = [(43.0, 5.0, 9.0), (71.0, 4.0, 6.0), (98.0, 12.0, -18.0)].map(|(f, q, g)| Section::new(Kind::Peak, f, Width::Q(q), g).unwrap());
    let text: String = sweep(20.0, 20_000.0, 480).map(|f| format!("{f:.3} {:.3}\n", 75.0 + peaks.iter().map(|p| db(p.analog(f).norm())).sum::<f64>())).collect();
    let spec = CorrectionSpec { band_hz: (20.0, 300.0), most_boost: 0.0, ..Default::default() };
    let c = Correction::new(&Measured::parse(&text).unwrap(), None, &spec).unwrap();
    for rate in [44_100, 705_600] {
        let h = c.fir(&spec, rate).unwrap();
        let off = sweep(10.0, 1000.0, 200).map(|f| (db(h.response(f).norm()) - c.db(f)).abs()).fold(0.0, f64::max);
        println!("{rate}: {} taps, {:.2} s, off the wanted curve by {off:.5} dB", h.taps.len(), h.taps.len() as f64 / rate as f64);
        assert_eq!(h.lead, 0);
        let top = sweep(70.0, 100.0, 2000).map(|f| db(h.response(f).norm())).fold(f64::MIN, f64::max);
        assert!(h.gain().peak_db > top - 0.002, "the trim needs the true peak: {} of {top}", h.gain().peak_db);
        assert!(h.taps.len() < rate as usize * 2 / 5 && off < 0.03);
    }
}
