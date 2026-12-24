// SPDX-License-Identifier: MIT
mod common;
use common::*;
use dsp_api::{FirDesign, Kind, Phase, Registry, Setup};
use std::sync::Arc;
use dsp_source_care::cleanup::CleanupFilter;

const PCM: [u32; 10] = [44_100, 48_000, 88_200, 96_000, 176_400, 192_000, 352_800, 384_000, 705_600, 768_000];

fn check(rate: u32, name: &str, taps: &[f64], pass: f64, stop: f64) {
    let fs = rate as f64;
    let ripple = (0..=60).map(|i| response_db(taps, pass * i as f64 / 60.0 / fs).abs()).fold(0.0, f64::max);
    let leak = (0..=150).map(|i| response_db(taps, (stop + (fs / 2.0 - stop) * (i as f64 / 150.0).powi(2)) / fs)).fold(-400.0, f64::max);
    println!("{rate:8} {name:16} {:7} taps  pass band within {ripple:.1e} dB, stop band {leak:.1} dB", taps.len());
    assert!(ripple < 1e-4 && leak < -150.0, "{name} at {rate}: {ripple:e} dB, {leak} dB");
}

#[test]
fn sharp_filters_meet_their_edges_at_every_rate() {
    for rate in PCM {
        let base = if rate % 44_100 == 0 { 44_100 } else { 48_000 };
        for f in CleanupFilter::ALL {
            let edges = match f.name() {
                "wall18-linear" | "wall18-minimum" => (18_000.0, 18_400.0),
                "edge20-linear" | "edge20-minimum" => (20_000.0, 22_000.0),
                "band2x" | "band4x" | "band8x" => {
                    let top = base as f64 * f.name()[4..5].parse::<f64>().unwrap() / 2.0;
                    assert_eq!(f.fir(rate).is_some(), top < rate as f64 / 2.0);
                    (top * 20.0 / 22.05, top)
                }
                _ => continue,
            };
            // half the rates are enough for the two very long ones
            if rate > 400_000 && f.name().starts_with("wall") && rate % 48_000 == 0 {
                continue;
            }
            if let Some(fir) = f.fir(rate) {
                check(rate, f.name(), &fir.taps, edges.0, edges.1);
            }
        }
    }
}

#[test]
fn dsd_rates_have_the_same_filters() {
    let fir = CleanupFilter::Edge20Minimum.fir(2_822_400).unwrap();
    check(2_822_400, "edge20-minimum", &fir.taps, 20_000.0, 22_000.0);
    let fir = CleanupFilter::Edge20Linear.fir(3_072_000).unwrap();
    check(3_072_000, "edge20-linear", &fir.taps, 20_000.0, 22_000.0);
}

#[test]
fn soft_filters_lose_a_tenth_of_a_decibel_at_20_khz_and_hardly_ring() {
    for (f, centre) in [(CleanupFilter::Soft30, 30e3), (CleanupFilter::Soft40, 40e3), (CleanupFilter::Soft50, 50e3)] {
        let fir = f.fir(192_000).unwrap();
        let at = |hz: f64| response_db(&fir.taps, hz / 192_000.0);
        assert!((at(20_000.0) + 0.1).abs() < 0.01, "{} at 20 kHz: {}", f.name(), at(20_000.0));
        assert!((at(centre) + 6.02).abs() < 0.05);
        assert!(at(94_000.0) < -60.0);
        // overshoot of a step
        let mut s = 0.0;
        let top = fir.taps.iter().map(|t| { s += t; s }).fold(0.0, f64::max);
        println!("{}: step overshoot {:.2} %, {} taps at 192 kHz, 94 kHz {:.0} dB", f.name(), 100.0 * (top - 1.0), fir.taps.len(), at(94_000.0));
        assert!(top < 1.08);
    }
}

#[test]
fn minimum_phase_has_nothing_before_the_sound() {
    let lin = CleanupFilter::Edge20Linear.fir(96_000).unwrap();
    let min = CleanupFilter::Edge20Minimum.fir(96_000).unwrap();
    assert!(lin.phase == Phase::Linear && min.phase == Phase::Minimum);
    let share = |f: &dsp_api::Fir| {
        let top = f.taps.iter().enumerate().max_by(|a, b| a.1.abs().total_cmp(&b.1.abs())).unwrap().0;
        let before = top.saturating_sub(12);
        f.taps[..before].iter().map(|t| t * t).sum::<f64>() / f.taps.iter().map(|t| t * t).sum::<f64>()
    };
    assert!(share(&lin) > 1e-3 && share(&min) < 1e-12);
    assert_eq!(min.taps, CleanupFilter::Edge20Minimum.fir(96_000).unwrap().taps, "same taps on every run");
    assert!(CleanupFilter::Edge20Linear.design(96_000, 192_000).is_none());
}

#[test]
fn slopes_are_flat_as_far_as_they_say_and_closed_after() {
    for (f, rate, flat, closed) in [(CleanupFilter::Slope30, 96_000, 24_500.0, 38_500.0), (CleanupFilter::Slope40, 96_000, 34_900.0, 47_000.0), (CleanupFilter::Slope40, 192_000, 31_000.0, 52_500.0), (CleanupFilter::Slope50, 192_000, 30_000.0, 78_000.0)] {
        let fir = f.fir(rate).unwrap();
        let at = |hz: f64| response_db(&fir.taps, hz / rate as f64);
        let ripple = (0..50).map(|i| at(flat * i as f64 / 49.0).abs()).fold(0.0, f64::max);
        let leak = (0..50).map(|i| at(closed + (rate as f64 / 2.0 - closed) * i as f64 / 49.0)).fold(-400.0, f64::max);
        println!("{} at {rate}: {ripple:.1e} dB to {flat}, {leak:.0} dB from {closed}", f.name());
        assert!(ripple < 0.01 && leak < -110.0);
    }
}

#[test]
fn offers_says_what_design_does() {
    for rate in PCM {
        for f in CleanupFilter::ALL {
            assert_eq!(f.offers(rate), f.fir(rate).is_some(), "{} at {rate}", f.name());
        }
    }
    use dsp_source_care::clean_edge::CleanEdge;
    for (s, o) in [(44_100, 44_100), (44_100, 705_600), (44_100, 768_000), (96_000, 705_600), (88_200, 48_000), (44_100, 49_152_000), (32_000, 96_000)] {
        assert_eq!(CleanEdge::offers(s, o), CleanEdge::tight().design(s, o).is_some(), "{s} to {o}");
    }
}

#[test]
fn clean_edges_close_before_the_fault_wherever_it_is() {
    use dsp_source_care::clean_edge::CleanEdge;
    for (filter, flat, at206) in [(CleanEdge::round(), 18_250.0, -45.0), (CleanEdge::tight(), 18_400.0, -60.0)] {
        // a CD, and the same CD upsampled to 88.2 kHz before
        for (source, filter) in [(44_100, filter), (88_200, filter.for_edge(22_050.0))] {
            let fir = filter.design(source, 352_800).unwrap();
            assert!((fir.taps.iter().sum::<f64>() - fir.up as f64).abs() < 1e-9);
            let at = |hz: f64| response_db(&fir.taps, hz / 352_800.0) - 20.0 * (fir.up as f64).log10();
            assert!(at(1000.0).abs() < 1e-6 && at(flat) > -0.11 && at(20_600.0) < at206 && at(22_050.0) < -130.0, "{source}: {} {} {}", at(flat), at(20_600.0), at(22_050.0));
        }
    }
}

#[test]
fn running_filter_equals_direct_convolution() {
    let mut registry = Registry::new();
    dsp_source_care::register(&mut registry, &(Arc::new(dsp_convolver::resamplers) as dsp_api::registry::Convolver));
    let x = music(96_000, 0.25, 3);
    for f in [CleanupFilter::Wall18Linear, CleanupFilter::Edge20Minimum, CleanupFilter::Soft30] {
        assert!(registry.about(Kind::Process, f.name()).unwrap().offers.as_ref().unwrap()(96_000, 96_000));
        let p = registry.process(f.name()).unwrap()(&Setup { rate_hz: 96_000, bits: 24, channels: 1 }).unwrap().pop().unwrap();
        let fir = f.fir(96_000).unwrap();
        let centre = fir.centre.round() as usize;
        let y = aligned(p, &x);
        let worst = (0..x.len()).step_by(7).map(|n| {
            let direct = dot2(fir.taps.iter().enumerate().filter_map(|(k, t)| Some((*t, *x.get((n + centre).checked_sub(k)?)?))));
            (direct - y[n]).abs()
        }).fold(0.0, f64::max);
        println!("{}: largest difference to direct convolution {worst:.1e}", f.name());
        assert!(worst < 5e-15);
    }
}

#[test]
fn a_process_ahead_of_a_filter_shifts_nothing() {
    use dsp_source_care::{ahead, clean_edge::CleanEdge, register, register_source};
    let convolver: dsp_api::registry::Convolver = Arc::new(dsp_convolver::resamplers);
    let (mut after, mut source) = (Registry::new(), Registry::new());
    register(&mut after, &convolver);
    register_source(&mut source);
    let plain = after.filter(CleanEdge::tight().name()).unwrap();
    let x = halve(&music(88_200, 1.0, 3), CLOSED.0, CLOSED.1); // nothing to repair in it
    let run = |make: &dsp_api::registry::MakeFilter, step: usize| {
        let mut parts = make(44_100, 176_400, 2).unwrap();
        assert_eq!(parts.len(), 2);
        let r = &mut parts[1];
        let mut twice = Vec::new();
        for _ in 0..2 {
            let mut y = Vec::new();
            for b in x.chunks(step) {
                y.reserve(r.max_output(b.len()));
                r.process(b, &mut y);
            }
            r.flush(&mut y);
            twice.push(y);
        }
        assert!(twice[0] == twice[1], "flush leaves something behind");
        twice.remove(0)
    };
    let want = run(&plain, 5000);
    let repairs = ["declip", "edge-repair"].map(|n| source.process(n).unwrap());
    let with = ahead(repairs.to_vec(), plain.clone());
    for step in [5000, 77] {
        assert!(run(&with, step) == want, "clean music comes out bit for bit the same, at the same place");
    }
    assert!(ahead(vec![after.process("band8x").unwrap()], plain)(44_100, 176_400, 2).is_none(), "nothing to remove there");
}
