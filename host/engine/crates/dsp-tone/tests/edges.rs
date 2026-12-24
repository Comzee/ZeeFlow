// SPDX-License-Identifier: MIT
//! Cases at the edges of the frequency grid, setup format and streaming interface.
use dsp_api::{Kind as Part, Process, Registry, Setup as Stream};
use dsp_tone::correction::{Correction, CorrectionPhase, CorrectionSpec, Measured};
use dsp_tone::ir::Ir;
use dsp_tone::matrix::{Matrix, design};
use dsp_tone::section::{Curve, Kind, Section, Width, remainder};
use dsp_tone::setup::{Setup, Stage};
use dsp_tone::{register, to_db};
use std::f64::consts::TAU;
use std::path::Path;

fn setup(text: &str) -> Setup {
    Setup::parse(text, Path::new(".")).unwrap()
}

// SOURCE: own | docs/dsp/tone-notes.md "Bilinear coefficients": centres and out-of-band images.
#[test]
fn no_hidden_nyquist_pole_or_folded_notch() {
    for rate in [44100.0, 49152000.0, 100000000.0] {
        for kind in [Kind::LowPass1, Kind::HighPass1, Kind::Peak] {
            let d = Section::new(kind, 20.0, Width::Q(1000.0), 12.0).unwrap().design(rate, Curve::Bilinear).unwrap()[0];
            assert!(d.is_stable());
            let expected = if kind == Kind::Peak { 12.0 } else { -to_db(2.0_f64.sqrt()) };
            assert!((to_db(d.response(TAU * 20.0 / rate).norm()) - expected).abs() < 1e-7);
        }
    }
    let s = Section::new(Kind::Notch, 32000.0, Width::Q(3.0), 0.0).unwrap();
    let core = s.design(44100.0, Curve::Exact).unwrap()[0];
    let h = remainder(&[s], 44100).unwrap();
    let f = 12100.0;
    assert!(to_db((h.response(f) * core.response(TAU*f/44100.0) / s.analog(f)).norm()).abs() < 0.001);
}

// SOURCE: public | J. Laako, HQPlayer Desktop manual 6.3.0, 2026 §7 p.46, time overrides individual phase choices.
#[test]
fn phase_belongs_to_the_whole_band() {
    for curve in ["analog", "exact", "bilinear"] {
        let make = |options: &str, mark: &str| {
            let text = format!("options fir=linear curve={curve} {options}\npipe in0 > peak f=8000 q=1 g=9 {mark} > out0");
            design(&setup(&text), 44100).unwrap().remove(0).fir.unwrap()
        };
        let plain = make("", "");
        assert!(plain.response(12000.0).arg().abs() < 1e-7);
        assert_eq!(make("prering=-1ms", ""), plain);
        assert_eq!(make("prering=-1ms", "phase=minimum").lead, 0);
        for options in ["prering=5ms strict=yes", "prering=5ms", "prering=0"] {
            assert_eq!(make(options, "phase=minimum"), make(options, ""));
        }
        assert!(make("prering=5ms strict=yes", "").lead <= 220);
    }
}

// With `exact` the phase an all-pass lacks reaches ahead of time zero. It is no pre-ringing of a band: no limit cuts it
// off, and it does not keep other bands from becoming linear. The all-pass at 21.9 kHz has no digital section at all.
#[test]
fn an_exact_all_pass_keeps_its_phase_next_to_linear_bands() {
    for options in ["fir=minimum", "fir=linear", "fir=linear prering=1ms", "fir=linear prering=1ms strict=yes"] {
        for all_pass in ["ap f=8000 q=0.7", "ap f=21900 q=1"] {
            let make = |stages: &str| design(&setup(&format!("options curve=exact {options}\npipe in0 > {stages} > out0")), 44100).unwrap().remove(0);
            let (both, alone) = (make(&format!("{all_pass} > peak f=9000 q=1 g=9")), make("peak f=9000 q=1 g=9"));
            let Stage::Eq(section) = setup(&format!("pipe in0 > {all_pass} > out0")).pipes[0].stages[0].clone() else { unreachable!() };
            for f in [1000.0, 8000.0, 12000.0, 19000.0] {
                let error = both.response(f, 44100) / alone.response(f, 44100) / section.analog(f);
                assert!(error.arg().to_degrees().abs() < 0.01 && to_db(error.norm()).abs() < 0.001, "{options}, {all_pass}, {f} Hz: {error}");
            }
        }
    }
}

// SOURCE: own | docs/dsp/tone-notes.md "Time origin": exercise fractional shifts in both directions.
#[test]
fn fractional_time_origin_is_corrected_in_the_spectrum() {
    let h = Ir { rate: 44100, lead: 1, taps: vec![0.0, 1.0, 0.1, -0.1] };
    for rate in [32000, 48000, 96000] {
        let moved = h.at_rate_sharp(rate, true).unwrap();
        assert!((moved.response(10000.0) - h.response(10000.0)).norm() < 1e-6);
    }
}

// A response that is broken, has no time zero or needs too much memory is refused, not computed.
#[test]
fn unusable_responses_are_refused() {
    let h = |taps: Vec<f64>, lead| Ir { rate: 44100, lead, taps };
    for bad in [h(vec![1.0, f64::NAN], 0), h(vec![1.0, 2e6], 0), h(vec![1.0], 1), h(vec![], 0), h(vec![0.5; 9_000_000], 0)] {
        assert!(bad.at_rate(96000, true).is_err() && bad.at_rate_sharp(96000, true).is_err());
    }
    let mut s = setup("options trim=off\npipe in0 > out0");
    s.pipes[0].stages.push(Stage::Response(std::sync::Arc::new(h(vec![1.0, f64::INFINITY], 0))));
    assert!(design(&s, 44100).is_err());
}

// SOURCE: own | docs/dsp/tone-notes.md "Measured phase at the band edge": a flat magnitude with a turn at the top.
#[test]
fn phase_column_duplicates_and_a_nonreal_nyquist() {
    let mut m = Measured::parse("20 0 0\n1000 0 0\n1000 0 0\n19000 0 0\n20000 0 -120").unwrap();
    let s = CorrectionSpec { phase: CorrectionPhase::Measured, ..Default::default() };
    let h = Correction::new(&m, None, &s).unwrap().fir(&s, 44100).unwrap();
    for f in [20000.0, 22049.0, 22050.0] {
        assert!(to_db(h.response(f).norm()).abs() < 0.001);
    }
    m.db.clear();
    assert!(Correction::new(&m, None, &s).is_err());
    assert!(Measured::parse("20 0 0\n20 0 0\n1000 0").unwrap().degrees.is_none());
}

// SOURCE: own | docs/dsp/tone-notes.md "Registration": check actual factories and refusal of unmatched rates.
#[test]
fn rate_specific_measurements_and_many_channels_register() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("multirate");
    std::fs::create_dir_all(&dir).unwrap();
    let p = dir.join("a.tone");
    let mut r = Registry::new();
    let many: String = (0..128).map(|i| format!("pipe in{i} > out{i}\n")).collect();
    std::fs::write(&p, many).unwrap();
    register(&mut r, &[("many", &p)]).unwrap();
    let stream = Stream { rate_hz: 48000, bits: 24, channels: 128 };
    let mut many = r.process("many").unwrap()(&stream).unwrap();
    assert_eq!(many.len(), 128);
    for (i, c) in many.iter_mut().enumerate() {
        let mut x = [i as f64];
        c.process(&mut x);
        assert_eq!(x[0], i as f64);
    }
    std::fs::write(dir.join("flat"), "20 0\n20000 0").unwrap();
    std::fs::write(dir.join("droop"), "20 0\n1000 0\n2000 0\n20000 -4").unwrap();
    std::fs::write(&p, "correct out0 flat rate=48kHz\ncorrect out0 droop rate=96kHz").unwrap();
    register(&mut r, &[("dac", &p)]).unwrap();
    assert!(r.about(Part::Process, "dac").unwrap().summary.contains("48000 Hz"));
    let make = r.process("dac").unwrap();
    let get = |rate_hz| make(&Stream { rate_hz, bits: 16, channels: 2 });
    assert!(get(44100).is_none());
    let pulse = |mut v: Vec<Box<dyn Process>>| {
        let n = v[1].delay();
        let mut x = vec![0.0; n+1];
        x[0] = 1.0;
        v[1].process(&mut x);
        x[n]
    };
    assert_eq!(pulse(get(48000).unwrap()), 1.0);
    assert!((to_db(pulse(get(96000).unwrap()))+4.0).abs() < 0.1);
}

// SOURCE: own | docs/dsp/tone-notes.md "Finite levels": complementary gain and fade endpoints.
#[test]
fn dry_path_and_fade_are_safe_at_all_block_sizes() {
    let s = setup("pipe in0 > gain 100dB > biquad b0=0.00001 b1=0 b2=0 a0=1 a1=0 a2=0 > out0");
    let mut m = Matrix::new(&s, 48000, 1, 1, 0.0).unwrap();
    m.set_filters(false);
    m.reset();
    let mut x = [1.0];
    m.process_in_place(&mut [&mut x]);
    assert_eq!(x, [1.0]);
    let s = setup("pipe in0 > peak f=1111 q=3 g=10 > out0");
    let play = |n| {
        let mut m = Matrix::new(&s, 48000, 1, 1, 0.0).unwrap();
        let mut x: Vec<_> = (0..1024).map(|i| (i as f64).cos()).collect();
        m.set_filters(false);
        m.reset();
        m.set_filters(true);
        for b in x.chunks_mut(n) {
            m.process_in_place(&mut [b]);
        }
        x
    };
    assert_eq!(play(1), play(257));
}

// On a level stretch three neighbouring bins can be equal but for the last digit. A top between them must not be looked for there.
#[test]
fn long_flat_filters_and_room_filters_load() {
    let load = |h: &Ir, rate: u32, options: &str| {
        let mut s = setup(&format!("options {options}\npipe in0 > out0"));
        s.pipes[0].stages.push(Stage::Response(std::sync::Arc::new(h.clone())));
        Matrix::new(&s, rate, 1, 1, 0.0).unwrap_or_else(|e| panic!("{} taps, {rate} Hz, {options}: {e}", h.taps.len())).headroom().clone()
    };
    for trim in ["trim=auto", "trim=off"] {
        for (len, at) in [(4097, 0), (5000, 1), (6000, 777), (8192, 4096), (20_000, 19_999)] {
            for level in [1.0, 0.7, 0.123] {
                let mut taps = vec![0.0; len];
                taps[at] = level;
                let reach = load(&Ir { rate: 44_100, taps, lead: 0 }, 44_100, trim).reach_db[0];
                assert!((reach - to_db(level)).abs() < 1e-6, "{len} taps, pulse of {level} at {at}: {reach} dB");
            }
        }
        // A room: a pulse and decaying noise.
        let mut seed = 1u32;
        let mut noise = || {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            seed as f64 / 2f64.powi(31) - 1.0
        };
        let taps = (0..6000).map(|i| if i == 0 { 1.0 } else { 0.1 * noise() * (-(i as f64) / 900.0).exp() }).collect();
        let room = Ir { rate: 44_100, taps, lead: 0 };
        for expand in ["expand=yes", "expand=no"] {
            let reach = load(&room, 705_600, &format!("edge=sharp {expand} {trim}")).reach_db[0];
            assert!((0.0..20.0).contains(&reach), "{expand} {trim}: {reach} dB");
        }
    }
}

// Gains that multiply to more than a number can hold are refused, whatever the trim.
#[test]
fn levels_that_are_not_finite_are_refused() {
    for text in ["options trim=off\nlevel out0 gain=8000dB", "pipe in0 > gain 1e308 > gain 10 > out0", "options trim=off\npipe in0 > gain 130dB > out0"] {
        assert!(dsp_tone::all_channels(&setup(text), 48000, 1).is_err(), "{text}");
    }
    let gain = "biquad b0=100000 b1=0 b2=0 a0=1 a1=0 a2=0 > ".repeat(70);
    for trim in ["auto", "off", "peaks"] {
        let s = setup(&format!("options trim={trim}\npipe in0 > {gain}out0"));
        assert!(Matrix::new(&s, 44100, 1, 1, 0.0).is_err(), "trim={trim}");
    }
}

// SOURCE: own | docs/dsp/tone-notes.md "Finite levels": a 100 Hz resonance should disappear with the boost.
#[test]
fn no_old_resonance_after_loudness_releases_the_volume() {
    let s = setup("loudness out0 from=-24 to=0 > peak f=100 q=100 g=18");
    let mut p = dsp_tone::loudness::Loudness::new(s.loudness[0].1.clone(), 48000, -24.0).unwrap();
    let mut wave: Vec<_> = (0..48000).map(|i| (i as f64 * TAU / 480.0).sin()).collect();
    let original = wave.clone();
    p.process(&mut wave);
    p.set_volume(0.0);
    wave.copy_from_slice(&original);
    p.process(&mut wave);
    assert_eq!(wave[2400..], original[2400..]);
    assert!(p.safe_volume_db().is_infinite());
    p.set_volume(-24.0);
    assert_eq!(p.safe_volume_db(), -24.0);
}

// Commas part the numbers, and words follow them.
#[test]
fn lines_with_commas_and_words_are_read() {
    let want = [(20.0, 0.5, 10.0), (1000.0, -2.5, 0.0), (20000.0, -4.0, -30.0)];
    let texts = [
        "Hz,dB,degrees\n20,0.5,10 first point\n1000,-2.5,0 the level at 1 kHz\n20000,-4,-30 last, at the top",
        "20,0.5,10\tleft\n1000,-2.5,0\tleft\n20000,-4,-30\tleft",
        "20,0.5, 10\n1000,-2.5, 0\n20000,-4, -30",
    ];
    for text in texts {
        let m = Measured::parse(text).unwrap_or_else(|e| panic!("{text}: {e}"));
        let phase = m.degrees.unwrap_or_else(|| panic!("{text}: no phase"));
        assert_eq!(m.hz.iter().zip(&m.db).zip(&phase).map(|((f, d), p)| (*f, *d, *p)).collect::<Vec<_>>(), want, "{text}");
    }
    // Whole numbers: the pair could be one number with a decimal comma, but then the line would have no level.
    let m = Measured::parse("20,1 flat\n1000,2 flat\n20000,3 flat").unwrap();
    assert_eq!((m.hz, m.db), (vec![20.0, 1000.0, 20000.0], vec![1.0, 2.0, 3.0]));
    // Decimal commas stay what they are.
    let m = Measured::parse("20,5 1,25 left\n1000,5; -2,5; left").unwrap();
    assert_eq!((m.hz, m.db), (vec![20.5, 1000.5], vec![1.25, -2.5]));
}

/// A band narrower than the steps of a grid, and two whose sum is highest between them.
#[test]
fn a_narrow_boost_is_found_wherever_it_lies() {
    use dsp_tone::section::peak_gain_db;
    let peak = |hz, q, g| Section::new(Kind::Peak, hz, Width::Q(q), g).unwrap();
    for hz in [0.7, 33.3, 1010.0, 1013.7, 12_345.6, 60_000.0] {
        for q in [0.5, 10.0, 1000.0] {
            let most = peak_gain_db(&[peak(hz, q, 12.0)]);
            assert!((most - 12.0).abs() < 1e-6, "{hz} Hz, Q {q}: {most}");
        }
    }
    let pair = [peak(1000.0, 1000.0, 6.0), peak(1001.0, 1000.0, 6.0)];
    let slow = (0..=400_000).map(|i| 990.0 + i as f64 * 5e-5).map(|f| pair.iter().map(|s| 20.0 * s.analog(f).norm().log10()).sum::<f64>()).fold(f64::MIN, f64::max);
    let most = peak_gain_db(&pair);
    assert!((most - slow).abs() < 1e-6, "{most}, one by one {slow}");
}

/// The volume at which the boost is largest against it, with a steady tone at full scale on the peak itself.
#[test]
fn a_very_narrow_loudness_band_stays_below_full_scale() {
    use dsp_tone::loudness::Loudness;
    let refused = Setup::parse("loudness out0 from=-10 to=0 > peak f=1010 q=1000 g=12", Path::new(".")).unwrap_err().to_string();
    assert!(refused.contains("full scale"), "{refused}");
    let s = setup("loudness out0 from=-12 to=0 > peak f=1010 q=1000 g=12");
    let mut l = Loudness::new(s.loudness[0].1.clone(), 48_000, -12.0).unwrap();
    let mut x: Vec<f64> = (0..480_000).map(|i| (TAU * 1010.0 * i as f64 / 48_000.0).sin()).collect();
    dsp_api::Process::process(&mut l, &mut x);
    let loudest = x[470_000..].iter().fold(0.0f64, |m, v| m.max(v.abs())) * 10f64.powf(-12.0 / 20.0);
    assert!((0.99..=1.0 + 1e-6).contains(&loudest), "{loudest}");
}

/// A setup that is made by a program is looked at as well.
#[test]
fn two_loudness_controls_on_one_output_are_refused() {
    let one = setup("loudness out0 from=-20 to=0 > lshelf f=100 s=1 g=15");
    assert!(Matrix::new(&one, 48_000, 2, 2, -20.0).is_ok());
    let two = Setup { loudness: [one.loudness.clone(), one.loudness.clone()].concat(), ..one.clone() };
    let e = Matrix::new(&two, 48_000, 2, 2, -20.0).err().unwrap().to_string();
    assert!(e.contains("out0 has two loudness controls"), "{e}");
    // One for each output is what the setup is for.
    assert!(Matrix::new(&setup("loudness out0 out1\nloudness out2"), 48_000, 3, 3, -20.0).is_ok());
}
