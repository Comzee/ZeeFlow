// SPDX-License-Identifier: MIT
//! The designed sections against their analog curves.
mod common;
use common::*;
use dsp_tone::section::*;

/// Largest error in dB from 5 Hz to `top`, where the curve is within 80 dB of its peak.
fn error(s: &Section, d: &[dsp_tone::biquad::Biquad; 2], rate: u32, top: f64) -> f64 {
    let want: Vec<(f64, f64)> = sweep(5.0, top, 300).map(|f| (f, db(s.analog(f).norm()))).collect();
    let peak = want.iter().map(|w| w.1).fold(f64::MIN, f64::max);
    want.iter().filter(|w| w.1 > peak - 80.0).map(|(f, a)| (a - db((d[0].response(omega(*f, rate)) * d[1].response(omega(*f, rate))).norm())).abs()).fold(0.0, f64::max)
}

const RATES: [u32; 11] = [44_100, 48_000, 88_200, 96_000, 176_400, 192_000, 352_800, 384_000, 705_600, 768_000, 49_152_000];
const KINDS: [Kind; 9] = [Kind::LowPass, Kind::HighPass, Kind::LowPass1, Kind::HighPass1, Kind::BandPass, Kind::Notch, Kind::Peak, Kind::LowShelf, Kind::HighShelf];

#[test]
fn every_kind_follows_its_analog_curve_to_20_khz() {
    let mut worst = (0.0, String::new());
    let mut noise = Noise(11);
    for rate in RATES {
        for i in 0..1500 {
            let kind = KINDS[i % KINDS.len()];
            let shelf = matches!(kind, Kind::LowShelf | Kind::HighShelf);
            let hz = 10.0 * 2000f64.powf(0.5 + 0.5 * noise.next());
            let q = 0.2 * if shelf { 10f64 } else { 150.0 }.powf(0.5 + 0.5 * noise.next());
            let s = Section::new(kind, hz, Width::Q(q), 24.0 * noise.next()).unwrap();
            let d = s.design(rate as f64, Curve::Analog).unwrap();
            assert!(d.iter().all(|b| b.is_stable()) && d[1].is_minimum_phase(), "{s} at {rate}");
            let e = error(&s, &d, rate, 20_000.0);
            if e > worst.0 {
                worst = (e, format!("{s} at {rate}"));
            }
        }
    }
    println!("largest error {:.4} dB: {}", worst.0, worst.1);
    assert!(worst.0 < 0.03, "{worst:?}");
}

/// The hard cases: narrow shelves with their corner in the top octave of CD rate. `Exact` is there for them.
#[test]
fn exact_curves_leave_nothing() {
    let (mut fitted, mut exact) = (0f64, 0f64);
    let mut noise = Noise(12345);
    for rate in [44_100, 48_000, 96_000, 705_600] {
        for i in 0..1800 {
            let hz = 20.0 * 1000f64.powf(0.5 + 0.5 * noise.next());
            let q = 0.3 * 33f64.powf(0.5 + 0.5 * noise.next());
            let s = Section::new(KINDS[i % 9], hz, Width::Q(q), 18.0 * noise.next()).unwrap();
            fitted = fitted.max(error(&s, &s.design(rate as f64, Curve::Analog).unwrap(), rate, 20_000.0));
            let core = s.design(rate as f64, Curve::Exact).unwrap()[0];
            assert!(core.is_stable() && core.is_minimum_phase());
            let rest = remainder(&[s], rate);
            let peak = sweep(5.0, 20_000.0, 200).map(|f| db(s.analog(f).norm())).fold(f64::MIN, f64::max);
            for f in sweep(5.0, 20_000.0, 200) {
                let want = db(s.analog(f).norm());
                if want > peak - 80.0 {
                    let have = core.response(omega(f, rate)) * rest.as_ref().map_or(1.0.into(), |h| h.response(f));
                    exact = exact.max((db(have.norm()) - want).abs());
                }
            }
        }
    }
    println!("largest error: {fitted:.4} dB with fitted sections, {exact:.6} dB exact");
    assert!(exact < 5e-4 && fitted < 0.3);
    // One filter serves many sections.
    let ten: Vec<Section> = (0..10).map(|i| Section::new(Kind::Peak, 9000.0 + 1000.0 * i as f64, Width::Q(1.0), 3.0).unwrap()).collect();
    let rest = remainder(&ten, 44_100).unwrap();
    for f in sweep(20.0, 20_000.0, 100) {
        let have: f64 = db(rest.response(f).norm()) + ten.iter().map(|s| db(s.design(44_100.0, Curve::Exact).unwrap()[0].response(omega(f, 44_100)).norm())).sum::<f64>();
        assert!((have - ten.iter().map(|s| db(s.analog(f).norm())).sum::<f64>()).abs() < 1e-3);
    }
    assert!(remainder(&[Section::new(Kind::Peak, 30.0, Width::Q(1.0), 3.0).unwrap()], 768_000).is_none_or(|h| h.taps.len() == 192));
}

/// The bells of docs/research/dsp/11-level-headroom-eq-convolution/iir-eq-design-and-numerics.md section 2.1, +6 dB at 44.1 kHz: worst errors there
/// 0.59 dB (Vicanek) and 0.76 dB (Orfanidis) at 10 kHz Q 0.7, against 2.65 dB for the cookbook.
#[test]
fn better_than_the_published_designs_with_one_section() {
    for (hz, q, vicanek, orfanidis, cookbook) in [(1000.0, 0.7, 0.013, 0.015, 0.042), (5000.0, 0.7, 0.27, 0.18, 0.84), (10_000.0, 0.7, 0.59, 0.76, 2.65), (15_000.0, 0.7, 0.38, 0.72, 4.19), (5000.0, 2.0, 0.044, 0.050, 0.34), (10_000.0, 2.0, 0.21, 0.18, 1.36), (15_000.0, 2.0, 0.45, 0.48, 3.10)] {
        let s = Section::new(Kind::Peak, hz, Width::Q(q), 6.0).unwrap();
        let ours = error(&s, &s.design(44100.0, Curve::Analog).unwrap(), 44100, 20_000.0);
        let plain = error(&s, &s.design(44100.0, Curve::Bilinear).unwrap(), 44100, 20_000.0);
        println!("peak {hz} Hz Q {q}: {ours:.5} dB; published {vicanek} and {orfanidis}, bilinear {plain:.3} ({cookbook})");
        assert!(ours < 0.2 * f64::min(vicanek, orfanidis));
        assert!((plain - cookbook).abs() < 0.03 * cookbook + 0.002, "our bilinear version is the cookbook's");
    }
}

#[test]
fn bilinear_equals_the_cookbook_formulas() {
    // Low shelf and peak written out from the cookbook text.
    let (fs, hz, q, g) = (48000.0, 3000.0, 1.3, -7.0f64);
    let (a, w) = (10f64.powf(g / 40.0), omega(hz, 48000));
    let (cs, al) = (w.cos(), w.sin() / (2.0 * q));
    let r = 2.0 * a.sqrt() * al;
    let shelf = ([a * ((a + 1.0) - (a - 1.0) * cs + r), 2.0 * a * ((a - 1.0) - (a + 1.0) * cs), a * ((a + 1.0) - (a - 1.0) * cs - r)], [(a + 1.0) + (a - 1.0) * cs + r, -2.0 * ((a - 1.0) + (a + 1.0) * cs), (a + 1.0) + (a - 1.0) * cs - r]);
    let peak = ([1.0 + al * a, -2.0 * cs, 1.0 - al * a], [1.0 + al / a, -2.0 * cs, 1.0 - al / a]);
    for (kind, (b, a)) in [(Kind::LowShelf, shelf), (Kind::Peak, peak)] {
        let d = Section::new(kind, hz, Width::Q(q), g).unwrap().design(fs, Curve::Bilinear).unwrap()[0];
        for f in sweep(10.0, 23_900.0, 50) {
            let z = |c: [f64; 3]| c.iter().enumerate().map(|(i, c)| num_complex::Complex64::from_polar(*c, -(i as f64) * omega(f, 48000))).sum::<num_complex::Complex64>();
            assert!((d.response(omega(f, 48000)) - z(b) / z(a)).norm() < 1e-13);
        }
    }
}

#[test]
fn a_bandwidth_is_the_cookbooks_with_the_bilinear_curve() {
    // The cookbook: alpha = sin(w) sinh(ln(2)/2 BW w/sin(w)), which keeps the width at the half-gain points.
    let (hz, bw, g) = (12_000.0, 1.0, 8.0f64);
    let (a, w) = (10f64.powf(g / 40.0), omega(hz, 48_000));
    let al = w.sin() * (0.5 * 2f64.ln() * bw * w / w.sin()).sinh();
    let want = dsp_tone::biquad::Biquad::from_z([1.0 + al * a, -2.0 * w.cos(), 1.0 - al * a], [1.0 + al / a, -2.0 * w.cos(), 1.0 - al / a]);
    let have = Section::new(Kind::Peak, hz, Width::Octaves(bw), g).unwrap().design(48_000.0, Curve::Bilinear).unwrap()[0];
    for f in sweep(20.0, 23_900.0, 100) {
        assert!((have.response(omega(f, 48_000)) - want.response(omega(f, 48_000))).norm() < 1e-12);
    }
}

/// `s=1` is the Butterworth filter for the passes, and less is less steep at the corner: Q^2 = S / 2.
#[test]
fn passes_take_a_slope() {
    for kind in [Kind::LowPass, Kind::HighPass] {
        for (s, q) in [(1.0, 0.5f64.sqrt()), (0.5, 0.5), (2.0, 1.0)] {
            let level = |w| db(Section::new(kind, 100.0, w, 0.0).unwrap().analog(100.0).norm());
            assert!((level(Width::Slope(s)) - level(Width::Q(q))).abs() < 1e-12 && (level(Width::Slope(s)) - db(q)).abs() < 1e-12);
        }
    }
}

#[test]
fn riaa_is_exact_at_every_rate() {
    // Table values of the curve re 1 kHz, computed from 3180/318/75 us .
    let curve = |f: f64| Section::riaa(false).iter().map(|s| db(s.analog(f).norm())).sum::<f64>();
    for (f, want) in [(20.0, 19.274), (100.0, 13.088), (1000.0, 0.0), (10_000.0, -13.734), (20_000.0, -19.620)] {
        assert!((curve(f) - want).abs() < 0.001, "{f}: {}", curve(f));
    }
    for rate in RATES {
        let mut worst: f64 = 0.0;
        for subsonic in [false, true] {
            let sections = Section::riaa(subsonic);
            for f in sweep(5.0, 20_000.0, 300) {
                let have: f64 = sections.iter().flat_map(|s| s.design(rate as f64, Curve::Analog).unwrap()).map(|b| db(b.response(omega(f, rate)).norm())).sum();
                let want: f64 = sections.iter().map(|s| db(s.analog(f).norm())).sum();
                worst = worst.max((have - want).abs());
            }
        }
        println!("RIAA at {rate}: {worst:.5} dB");
        assert!(worst < 0.005);
    }
}

#[test]
fn all_pass_turns_the_phase_and_nothing_else() {
    for rate in [44_100, 768_000] {
        let s = Section::new(Kind::AllPass, 80.0, Width::Q(0.707), 0.0).unwrap();
        let d = s.design(rate as f64, Curve::Analog).unwrap()[0];
        for f in sweep(5.0, 20_000.0, 200) {
            let h = d.response(omega(f, rate));
            assert!((h.norm() - 1.0).abs() < 1e-12);
            assert!((h * s.analog(f).conj()).arg().to_degrees().abs() < 0.6, "{f}");
        }
    }
}

/// A digital all-pass has turned by a whole circle at half the rate, an analog one has not: up to 45 degrees apart at 20 kHz.
/// The exact curve has the analog phase, for a short delay.
#[test]
fn an_exact_all_pass_has_the_analog_phase() {
    for rate in [44_100, 96_000, 768_000] {
        for (hz, q) in [(80.0, 0.7), (2000.0, 5.0), (9384.0, 0.3), (18_000.0, 1.0)] {
            let s = Section::new(Kind::AllPass, hz, Width::Q(q), 0.0).unwrap();
            let h = remainder(&[s], rate);
            assert!(h.as_ref().is_none_or(|h| h.lead < 500));
            for f in sweep(10.0, 20_000.0, 200) {
                let have = s.design(rate as f64, Curve::Exact).unwrap()[0].response(omega(f, rate)) * h.as_ref().map_or(1.0.into(), |h| h.response(f));
                assert!((have / s.analog(f) - 1.0).norm() < 2e-4, "{hz} Hz, {rate}, at {f}: {}", (have / s.analog(f) - 1.0).norm());
            }
        }
    }
}

#[test]
fn widths_convert_and_nonsense_is_refused() {
    let q = |w, g| match Section::new(Kind::LowShelf, 100.0, w, g).unwrap().shape { Shape::Standard { q, .. } => q, _ => 0.0 };
    assert!((q(Width::Slope(1.0), 9.0) - 0.5f64.sqrt()).abs() < 1e-15);
    assert!((q(Width::Octaves(1.0), 0.0) - 2f64.sqrt()).abs() < 1e-12); // one octave is Q 1.414
    assert!(Section::new(Kind::Peak, 0.0, Width::Q(1.0), 0.0).is_err());
    assert!(Section::new(Kind::Peak, 100.0, Width::Q(f64::NAN), 0.0).is_err());
    assert!(Section::new(Kind::Peak, 100.0, Width::Q(1.0), f64::INFINITY).is_err());
    assert!(Section::new(Kind::LowShelf, 100.0, Width::Slope(5.0), 24.0).is_err(), "so steep that no Q gives it");
    let raw = |a, rate| Section { shape: Shape::Raw { b: [1.0, 0.0, 0.0], a, rate }, keep_phase: false };
    assert!(raw([1.0, 0.0, 1.1], None).design(48000.0, Curve::Analog).is_err(), "unstable");
    let r = 1.0 - 1e-12; // stable on paper: it would ring for months
    assert!(raw([1.0, -2.0 * r * 0.01f64.cos(), r * r], None).design(48000.0, Curve::Analog).is_err(), "never comes to rest");
    assert!(raw([1.0, 0.0, 0.5], Some(44100)).design(48000.0, Curve::Analog).is_err(), "wrong rate");
    assert!(raw([2.0, 0.0, 0.5], Some(48000)).design(48000.0, Curve::Analog).is_ok());
}

/// Sections aimed above half the sampling rate, where a digital pole cannot go. Prints how good the best effort is.
#[test]
fn frequencies_above_the_band_stay_harmless() {
    let mut all: Vec<f64> = Vec::new();
    let mut noise = Noise(5);
    for i in 0..3000 {
        let s = Section::new(KINDS[i % 9], 30_000.0 + 10_000.0 * noise.next(), Width::Q(0.3 + 1.5 * (0.5 + 0.5 * noise.next())), 12.0 * noise.next()).unwrap();
        let d = s.design(44100.0, Curve::Analog).unwrap();
        assert!(d.iter().all(|b| b.is_stable()));
        all.push(error(&s, &d, 44100, 20_000.0));
    }
    all.sort_by(f64::total_cmp);
    println!("20-40 kHz at 44.1 kHz: median {:.4}, 99 % {:.4}, worst {:.4} dB", all[1500], all[2970], all[2999]);
    assert!(all[2999] < 0.3);
}

/// Not a pass or fail: loudness designs its sections during playback, so the time matters.
#[test]
fn cost_of_a_design() {
    let (mut worst, mut total) = (0.0f64, 0.0);
    let kinds: Vec<Section> = KINDS.iter().map(|k| Section::new(*k, 9000.0, Width::Q(0.7), 6.0).unwrap()).collect();
    for s in kinds.iter().cycle().take(900) {
        let start = std::time::Instant::now();
        std::hint::black_box(s.design(44_100.0, Curve::Analog).unwrap());
        let t = start.elapsed().as_secs_f64() * 1e6;
        total += t / 900.0;
        worst = worst.max(t);
    }
    println!("one section: {total:.1} us on average, {worst:.1} us at most");
}
