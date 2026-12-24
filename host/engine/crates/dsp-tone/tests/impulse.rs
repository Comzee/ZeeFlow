// SPDX-License-Identifier: MIT
//! Impulse responses: files, other rates, gain; FIR filters made from sections.
mod common;
use common::*;
use dsp_tone::biquad::Biquad;
use dsp_tone::ir::Ir;
use dsp_tone::phase::{to_fir, FirPhase};
use dsp_tone::section::*;
use dsp_tone::{delay, wav};

fn eq() -> Vec<Section> {
    let s = |k, f, q, g| Section::new(k, f, Width::Q(q), g).unwrap();
    vec![s(Kind::LowShelf, 100.0, 0.7, 5.0), s(Kind::Peak, 3000.0, 2.0, -6.0), s(Kind::HighShelf, 9000.0, 0.7, 4.0)]
}
fn designed(sections: &[Section], rate: u32) -> Vec<(Biquad, bool)> {
    sections.iter().flat_map(|s| s.design(rate as f64, Curve::Analog).unwrap().map(|b| (b, s.keep_phase))).collect()
}
fn gain(sections: &[Section], f: f64) -> f64 {
    sections.iter().map(|s| db(s.analog(f).norm())).sum()
}

/// One file made at 352.8 kHz serves every rate; one made at 44.1 kHz serves the higher ones if it is expanded.
#[test]
fn a_filter_keeps_its_curve_at_every_other_rate() {
    for (from, to, limit) in [(352_800, 44_100, 0.005), (352_800, 48_000, 0.005), (352_800, 768_000, 0.005), (352_800, 2_822_400, 0.005), (44_100, 96_000, 0.01), (44_100, 705_600, 0.01), (44_100, 768_000, 0.01)] {
        let file = to_fir(&designed(&eq(), from), FirPhase::Minimum, from).unwrap();
        let moved = file.at_rate(to, true).unwrap();
        assert_eq!(moved.rate, to);
        let e = sweep(10.0, 20_000.0, 60).map(|f| (db(moved.response(f).norm()) - gain(&eq(), f)).abs()).fold(0.0, f64::max);
        let phase = sweep(10.0, 20_000.0, 60).map(|f| (moved.response(f) * file.response(f).conj()).arg().to_degrees().abs()).fold(0.0, f64::max);
        println!("{from} -> {to}: magnitude within {e:.5} dB, phase within {phase:.6} degrees, {} taps", moved.taps.len());
        assert!(e < limit && phase < 0.001);
        if to > from {
            // Level from the old band edge on.
            let edge = db(moved.response(0.499 * from as f64).norm());
            for f in [0.6, 0.8, 0.99].map(|p| 0.5 * from as f64 + p * 0.5 * (to - from) as f64) {
                assert!((db(moved.response(f).norm()) - edge).abs() < 0.05, "flat above the old band");
            }
            let ends = file.at_rate(to, false).unwrap();
            assert!(db(ends.response(0.501 * from as f64).norm()) < -80.0, "without expansion the response ends");
            assert!((db(ends.response(0.46 * from as f64).norm()) - db(file.response(0.46 * from as f64).norm())).abs() < 1e-4);
        }
    }
}

/// The sharp edge: closer to the original, up to its last hertz.
#[test]
fn a_sharp_edge_keeps_the_whole_band() {
    let mut noise = Noise(17);
    let taps: Vec<f64> = (0..5000).map(|i| if i == 40 { 1.0 } else { 0.2 * noise.next() * (-i as f64 / 900.0).exp() }).collect();
    let h = Ir { rate: 44_100, taps, lead: 0 };
    for rate in [48_000, 96_000, 768_000] {
        let (ends, on) = (h.at_rate_sharp(rate, false).unwrap(), h.at_rate_sharp(rate, true).unwrap());
        for f in sweep(20.0, 21_000.0, 60) {
            assert!((ends.response(f) - h.response(f)).norm() < 1e-7 && (on.response(f) - h.response(f)).norm() < 1e-7, "{rate} at {f}");
        }
        assert!(db(ends.response(23_500.0).norm()) < -100.0);
        let last = db(h.response(22_050.0).norm());
        assert!((db(on.response(23_000.0).norm()) - last).abs() < 0.01, "goes on from the last point");
    }
    let down = Ir { rate: 96_000, ..h.clone() }.at_rate_sharp(44_100, false).unwrap();
    assert!((down.response(15_000.0) - Ir { rate: 96_000, ..h }.response(15_000.0)).norm() < 1e-7);
}

#[test]
fn a_pulse_stays_a_pulse_and_channels_stay_in_step() {
    let h = Ir::unit(44_100).at_rate(768_000, true).unwrap();
    assert!((h.taps[h.lead] - 1.0).abs() < 1e-12 && h.taps.len() == 1);
    // Two channels 33 samples apart at 96 kHz are 343.75 us apart at any rate.
    let at = |n: usize| { let mut taps = vec![0.0; 400]; taps[n] = 1.0; Ir { rate: 96_000, taps, lead: 0 } };
    for rate in [44_100, 48_000, 352_800, 768_000] {
        let (a, b) = (at(100).at_rate(rate, true).unwrap(), at(133).at_rate(rate, true).unwrap());
        for f in [1000.0, 10_000.0, 20_000.0] {
            let turn = (b.response(f) * a.response(f).conj()).arg();
            let want = -omega(f, 96_000) * 33.0;
            assert!((turn - want).sin().abs() < 1e-6, "{rate} at {f}: {turn} {want}");
        }
    }
}

/// A response longer than half the transform must not wrap round to negative time.
#[test]
fn long_responses_do_not_wrap() {
    let mut noise = Noise(31);
    let taps: Vec<f64> = (0..12_000).map(|i| noise.next() * (-i as f64 / 6000.0).exp()).collect();
    let h = Ir { rate: 48_000, taps, lead: 0 };
    for rate in [44_100, 352_800] {
        let m = h.at_rate(rate, false).unwrap();
        for f in [100.0, 5000.0, 20_000.0] {
            assert!((m.response(f) - h.response(f)).norm() < 1e-5 * h.gain().peak_db.max(1.0).exp2(), "{rate} at {f}");
        }
    }
}

#[test]
fn gain_is_found_between_the_bins() {
    let s = [Section::new(Kind::Peak, 1234.5, Width::Q(5.0), 7.0).unwrap()];
    let h = to_fir(&designed(&s, 48_000), FirPhase::Minimum, 48_000).unwrap();
    let g = h.gain();
    println!("{g:?}");
    assert!((g.peak_db - 7.0).abs() < 0.001 && (g.peak_hz - 1234.5).abs() < 2.0 && g.bound_db > g.peak_db);
}

/// Two filters in one are the convolution of both, also where they have one tap each.
#[test]
fn joined_filters_are_their_convolution() {
    let taps = |n: usize| (0..n).map(|i| ((i * i * 7 + 3) % 101) as f64 / 101.0 - 0.4).collect::<Vec<_>>();
    for (a, b) in [(1, 1), (1, 2), (2, 1), (3, 5), (64, 65), (700, 325)] {
        let (x, y) = (Ir { rate: 48_000, taps: taps(a), lead: 0 }, Ir { rate: 48_000, taps: taps(b), lead: 0 });
        let both = x.join(&y).taps;
        assert_eq!(both.len(), a + b - 1);
        for (n, t) in both.iter().enumerate() {
            let want: f64 = (0..=n).filter(|i| *i < a && n - i < b).map(|i| x.taps[i] * y.taps[n - i]).sum();
            assert!((t - want).abs() < 1e-13 * (a * b) as f64, "{a} and {b} taps, tap {n}: {t} {want}");
        }
    }
}

#[test]
fn wav_files_of_every_kind_are_read() {
    let file = |head: &[u8; 4], tag: u16, bits: u16, extensible: bool, data: &[u8]| {
        let mut f = head.to_vec();
        f.extend([0xFF; 4]);
        f.extend(b"WAVE");
        if head != b"RIFF" {
            f.extend(b"ds64");
            f.extend(28u32.to_le_bytes());
            f.extend(0u64.to_le_bytes());
            f.extend((data.len() as u64).to_le_bytes());
            f.extend([0; 12]);
        }
        f.extend(b"junk\x03\0\0\0abc\0fmt ");
        f.extend(if extensible { 40u32 } else { 16 }.to_le_bytes());
        f.extend(if extensible { 0xFFFE } else { tag }.to_le_bytes());
        f.extend(2u16.to_le_bytes());
        f.extend(96_000u32.to_le_bytes());
        f.extend([0; 6]);
        f.extend(bits.to_le_bytes());
        if extensible {
            f.extend([0; 8]);
            f.extend(tag.to_le_bytes());
            f.extend([0; 14]);
        }
        f.extend(b"data");
        f.extend(if head == b"RIFF" { data.len() as u32 } else { u32::MAX }.to_le_bytes());
        f.extend(data);
        f
    };
    // Two frames: left 0.5 and -1, right 0.25 and 0.
    let v = [0.5f64, 0.25, -1.0, 0.0];
    let int = |bits: u32| v.iter().flat_map(|x| ((x * 2f64.powi(31)).clamp(-2f64.powi(31), 2f64.powi(31) - 1.0) as i32).to_le_bytes()[4 - bits as usize / 8..].to_vec()).collect::<Vec<u8>>();
    let cases = [(1, 16, int(16)), (1, 24, int(24)), (1, 32, int(32)), (3, 32, v.iter().flat_map(|x| (*x as f32).to_le_bytes()).collect()), (3, 64, v.iter().flat_map(|x| x.to_le_bytes()).collect())];
    for (tag, bits, data) in cases {
        for (head, ext) in [(b"RIFF", false), (b"RIFF", true), (b"RF64", false), (b"BW64", true)] {
            let f = file(head, tag, bits, ext, &data);
            let w = wav::parse(&f, 0).unwrap();
            assert_eq!((w.rate, w.channels, w.samples), (96_000, 2, vec![0.5, -1.0]));
            assert_eq!(wav::parse(&f, 1).unwrap().samples, vec![0.25, 0.0]);
            assert!(wav::parse(&f, 2).is_err());
            for cut in 0..f.len() {
                let _ = wav::parse(&f[..cut], 0); // a damaged file gives an error or fewer samples, never a panic
            }
        }
    }
    assert!(wav::parse(b"RIFF....AVI ", 0).is_err());
}

#[test]
fn converted_sections_keep_the_magnitude_and_get_the_phase_asked_for() {
    let mut sections = eq();
    let notch = Section::new(Kind::Notch, 60.0, Width::Q(4.0), 0.0).unwrap();
    for (rate, with_notch) in [(44_100, false), (192_000, false), (44_100, true)] {
        if with_notch {
            sections.push(notch);
        }
        let d = designed(&sections, rate);
        for phase in [FirPhase::Minimum, FirPhase::Linear { limit: None }, FirPhase::Linear { limit: Some(0.005) }] {
            let h = to_fir(&d, phase, rate).unwrap();
            let (mut worst, mut turn, mut absolute) = (0f64, 0f64, 0f64);
            for f in sweep(5.0, 20_000.0, 120).filter(|f| (f / 60.0).log2().abs() > 0.02) {
                let want: num_complex::Complex64 = d.iter().map(|(b, _)| b.response(omega(f, rate))).product();
                let have = h.response(f);
                worst = worst.max((db(have.norm()) - db(want.norm())).abs());
                absolute = absolute.max((have.norm() - want.norm()).abs());
                let wanted_phase = if phase == FirPhase::Minimum { want.arg() } else { 0.0 };
                if phase == FirPhase::Minimum || f > if phase == (FirPhase::Linear { limit: None }) { 0.0 } else { 1500.0 } {
                    turn = turn.max((have * num_complex::Complex64::from_polar(1.0, -wanted_phase)).arg().to_degrees().abs());
                }
            }
            println!("{rate}, notch {with_notch}, {phase:?}: {} taps, {} before; magnitude {worst:.1e} dB ({:.0} dB of full scale), phase {turn:.1e} degrees", h.taps.len(), h.lead, db(absolute));
            // The magnitude of a notch has a sharp corner, which no linear-phase filter of finite length can follow.
            assert!(worst < if with_notch { 0.02 } else { 1e-5 }, "{worst}");
            assert!(turn < if matches!(phase, FirPhase::Linear { limit: Some(_) }) { 1.0 } else { 0.01 }, "{turn}");
        }
    }
}

/// What the limit promises: beyond it, next to nothing sounds before the event.
#[test]
fn pre_ringing_ends_at_the_limit() {
    for (kind, hz, q, g) in [(Kind::Peak, 50.0, 4.0, 6.0), (Kind::Peak, 1000.0, 1.0, 6.0), (Kind::LowShelf, 105.0, 0.7, 12.0), (Kind::HighPass, 20.0, 0.7071, 0.0), (Kind::Notch, 50.0, 10.0, 0.0)] {
        let d = designed(&[Section::new(kind, hz, Width::Q(q), g).unwrap()], 44_100);
        let before = |limit: Option<f64>, t: f64| {
            let h = to_fir(&d, FirPhase::Linear { limit }, 44_100).unwrap();
            let all: f64 = h.taps.iter().map(|x| x * x).sum();
            let n = h.lead.saturating_sub((t * 44_100.0) as usize);
            10.0 * (h.taps[..n].iter().map(|x| x * x).sum::<f64>() / all + 1e-30).log10()
        };
        for t in [0.02, 0.005, 0.001] {
            let (free, limited) = (before(None, t), before(Some(t), t));
            println!("{kind:?} {hz} Hz Q {q}: energy more than {:.0} ms early: {free:.1} dB without, {limited:.1} dB with the limit", t * 1e3);
            assert!(limited < -55.0);
        }
        let none = to_fir(&d, FirPhase::Linear { limit: Some(0.0) }, 44_100).unwrap();
        assert_eq!(none.lead, 0, "a limit of zero is minimum phase");
    }
}

/// With `Strict` nothing at all sounds earlier than the limit, and the curve still holds.
#[test]
fn a_strict_limit_is_a_wall() {
    let s = |k, f, q, g| Section::new(k, f, Width::Q(q), g).unwrap();
    let all = [s(Kind::Peak, 45.0, 4.0, -8.0), s(Kind::Peak, 120.0, 2.0, 4.0), s(Kind::Peak, 2500.0, 1.0, -3.0), s(Kind::HighShelf, 8000.0, 0.7, -2.0)];
    let h = to_fir(&designed(&all, 44_100), FirPhase::Strict { limit: 0.005 }, 44_100).unwrap();
    assert!((1..=220).contains(&h.lead), "{}", h.lead);
    for f in sweep(15.0, 20_000.0, 100) {
        assert!((db(h.response(f).norm()) - gain(&all, f)).abs() < 0.005, "{f}");
    }
    let bass = |f: f64| all[..2].iter().map(|s| s.analog(f)).product::<num_complex::Complex64>();
    assert!((h.response(60.0) * bass(60.0).conj()).arg().abs() < 0.01, "the bass stays minimum phase");
    assert!(h.response(5000.0).arg().to_degrees().abs() < 2.0, "the treble is linear");
    let none = to_fir(&designed(&all, 44_100), FirPhase::Strict { limit: 0.0 }, 44_100).unwrap();
    assert_eq!(none.lead, 0);
}

#[test]
fn kept_sections_and_all_passes_are_not_linearised() {
    let mut keep = Section::new(Kind::Peak, 500.0, Width::Q(1.0), 6.0).unwrap();
    keep.keep_phase = true;
    let pass = Section::new(Kind::AllPass, 500.0, Width::Q(0.7), 0.0).unwrap();
    let d = designed(&[keep, pass], 48_000);
    let h = to_fir(&d, FirPhase::Linear { limit: None }, 48_000).unwrap();
    assert_eq!(h.lead, 0);
    for f in [100.0, 500.0, 5000.0] {
        assert!((h.response(f) - keep.analog(f) * pass.analog(f)).norm() < 0.05);
    }
    let long = Section::new(Kind::Peak, 1.0, Width::Q(500.0), 6.0).unwrap();
    assert!(to_fir(&designed(&[long], 768_000), FirPhase::Minimum, 768_000).is_err(), "refused, not attempted");
}

#[test]
fn fractional_delay_is_flat_and_exact() {
    for samples in [0.5, 3.25, 100.4] {
        let (whole, part) = delay::split(samples, 44_100);
        let h = part.unwrap();
        for f in sweep(20.0, 20_000.0, 60) {
            let r = h.response(f);
            assert!(db(r.norm()).abs() < 0.003, "{f}: {}", db(r.norm()));
            let turn = -omega(f, 44_100) * (samples - whole as f64);
            assert!((r.arg() - turn).abs() < 1e-3 * omega(f, 44_100).max(0.01), "{f}");
        }
    }
    assert!(delay::split(10.4, 705_600).1.is_none(), "0.4 samples are 0.6 us: whole samples do");
    assert!(delay::split(7.0, 44_100).1.is_none());
}
