// SPDX-License-Identifier: MIT
//! The filters through the engine's convolver: published figures, time and level, blocks, bad input, start and end.

use dsp_api::{Fir, Kind, Phase, Registry, Resampler, registry::Convolver};
use dsp_cascade::{Cascade, Feedback, RECURSIVE, register};
use dsp_fir_tools::measure::figures;
use std::f64::consts::{PI, TAU};
use std::sync::Arc;

fn registry() -> Registry {
    let mut registry = Registry::new();
    register(&mut registry, &(Arc::new(dsp_convolver::resamplers) as Convolver));
    registry
}

fn make(name: &str, source: u32, output: u32) -> Box<dyn Resampler> {
    registry().filter(name).unwrap()(source, output, 1).unwrap_or_else(|| panic!("{name} {source} {output}")).remove(0)
}

fn run(channel: &mut dyn Resampler, input: &[f64], block: usize) -> Vec<f64> {
    let mut out = Vec::new();
    input.chunks(block).for_each(|b| channel.process(b, &mut out));
    channel.flush(&mut out);
    out
}

fn noise(n: usize) -> Vec<f64> {
    let mut state = 1u64;
    let mut next = || {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (state >> 11) as f64 / (1u64 << 52) as f64 - 1.0
    };
    (0..n).map(|_| next()).collect()
}

/// -0.1, -3 and -100 dB in Hz from 44.1 kHz, ringing above -60 dB in ms before and after.
// SOURCE: public | Sautium, HQPlayer atlas, dataset hqp-atlas v1, engine 6.2.3 (2026), https://sautium.net/hqplayer/atlas/ , CC BY 4.0
#[test]
fn they_have_the_published_edges_and_ringing() {
    let printed = [
        ("recursive-steep", [20_111.0, 20_282.0, 21_803.0], 0.0, 4.2),
        ("recursive-smooth", [20_059.0, 20_472.0, 21_980.0], 0.0, 2.7),
        ("plain-even", [20_041.0, 20_779.0, 22_673.0], 0.7, 0.7),
        ("plain-leaning", [20_041.0, 20_779.0, 22_672.0], 0.6, 0.9),
        ("plain-minimum", [20_035.0, 20_779.0, 22_673.0], 0.0, 1.6),
        ("cascade-256", [19_726.0, 20_567.0, 22_752.0], 0.6, 0.6),
    ];
    for (name, edges, before, after) in printed {
        let mut click = vec![0.0; 4000];
        click[1000] = 1.0;
        let taps = run(&mut *make(name, 44_100, 176_400), &click, 512);
        let g = figures(&Fir { name: "", up: 4, down: 1, taps, centre: 4000.0, phase: Phase::Intermediate }, 44_100);
        for (ours, theirs) in [g.edges[0], g.edges[1], g.edges[3]].into_iter().zip(edges) {
            assert!((ours - theirs).abs() < 22.0, "{name}: {ours} Hz, published {theirs}");
        }
        assert!((g.before[0] - before).abs() < 0.08 && (g.after[0] - after).abs() < 0.08, "{name}: rings {} and {} ms", g.before[0], g.after[0]);
    }
}

#[test]
fn a_tone_keeps_its_level_and_its_time() {
    for name in registry().names(Kind::Filter).iter().filter(|n| *n != "cascade-65536") {
        for (source, output) in [(44_100, 88_200), (44_100, 705_600), (44_100, 48_000), (96_000, 44_100), (192_000, 48_000), (44_100, 768_000)] {
            let hz = 500.0;
            let input: Vec<f64> = (0..source as usize).map(|n| 0.5 * (TAU * hz * n as f64 / source as f64).sin()).collect();
            let mut channel = make(name, source, output);
            let delay = channel.delay();
            let out = run(&mut *channel, &input, 700);
            assert!(out.len() as f64 >= output as f64 + delay.floor(), "{name} {source} {output}: the end is missing");
            let error = (output as usize / 4..output as usize * 3 / 4)
                .map(|m| (out[m] - 0.5 * (TAU * hz * (m as f64 - delay) / output as f64).sin()).abs())
                .fold(0.0, f64::max);
            // The phase of the recursive and minimum-phase filters bends a little even at 500 Hz.
            assert!(error < 5e-5, "{name} {source} {output}: {error:e}");
        }
    }
}

/// The response of the feedback stage that runs, against the formula it was designed by.
#[test]
fn the_feedback_stage_is_the_filter_it_was_designed_to_be() {
    for filter in RECURSIVE {
        let prototype = filter.prototype();
        let mut stage = Feedback::new(&prototype, true);
        assert!(stage.radii().iter().all(|r| *r < 0.99), "{}: {:?}", filter.name, stage.radii());
        let h = run(&mut stage, &[1.0], 1);
        for i in 0..200 {
            let angle = PI * (i as f64 + 0.5) / 200.0;
            let s = (angle / 2.0).tan(); // the bilinear transform's frequency
            let exact: f64 = prototype
                .poles
                .iter()
                .zip(&prototype.zeros)
                .map(|(p, z)| (1.0 - s * s / (z.im * z.im)).abs() * p.norm_sqr() / ((s - p.im).hypot(p.re) * (s + p.im).hypot(p.re)))
                .product();
            let (re, im) = h.iter().enumerate().fold((0.0, 0.0), |(re, im), (n, h)| (re + h * (angle * n as f64).cos(), im + h * (angle * n as f64).sin()));
            assert!((re.hypot(im) / 2.0 - exact).abs() < 1e-10, "{} at {angle}: {} {exact}", filter.name, re.hypot(im) / 2.0);
        }
    }
}

#[test]
fn block_sizes_and_resets_leave_no_trace() {
    let input = noise(5000);
    for name in ["recursive-steep", "recursive-smooth", "plain-leaning", "cascade-512"] {
        for (source, output) in [(44_100, 176_400), (44_100, 48_000), (176_400, 44_100), (192_000, 44_100)] {
            let mut channel = make(name, source, output);
            let whole = run(&mut *channel, &input, 5000);
            assert_eq!(whole, run(&mut *channel, &input, 7), "{name} {source} {output}: after a flush, in small blocks");
            channel.process(&input[..777], &mut Vec::new());
            channel.reset();
            assert_eq!(whole, run(&mut *channel, &input, 1024), "{name} {source} {output}: after a reset");
        }
    }
}

#[test]
fn bad_input_does_no_lasting_harm() {
    let mut input = noise(300);
    input.extend([f64::NAN, f64::INFINITY, f64::NEG_INFINITY, f64::MAX, 5e-324, -1e-310]);
    input.resize(20_000, 0.0);
    for name in ["recursive-steep", "recursive-smooth", "plain-minimum", "cascade-512"] {
        for (source, output) in [(44_100, 88_200), (44_100, 192_000), (192_000, 44_100)] {
            let out = run(&mut *make(name, source, output), &input, 256);
            assert!(out.iter().all(|y| y.is_finite()), "{name} {source} {output}");
            let end = &out[out.len() - 200..];
            assert!(end.iter().all(|y| y.abs() < 1e-9 && !y.is_subnormal()), "{name} {source} {output}: {:?}", &end[..4]);
        }
    }
}

#[test]
fn every_pair_of_rates_is_there() {
    let pcm = (0..5).flat_map(|k| [44_100u32 << k, 48_000 << k]);
    let all: Vec<u32> = pcm.chain([2_822_400, 3_072_000, 11_289_600, 24_576_000, 98_304_000]).collect();
    let registry = registry();
    for name in ["recursive-steep", "plain-even", "cascade-256"] {
        for &source in &all {
            for &output in all.iter().filter(|o| **o != source) {
                assert!(registry.filter(name).unwrap()(source, output, 1).is_some(), "{name} {source} {output}");
            }
        }
        for (source, output) in [(0, 48_000), (48_000, 0), (0, 0)] {
            assert!(registry.filter(name).unwrap()(source, output, 1).is_none());
        }
    }
    for length in [0, 30, 33, 513, (1 << 20) + 2] {
        assert!(Cascade { length }.stages(44_100, 88_200).is_none(), "{length}");
    }
    assert_eq!(Cascade { length: 1 << 20 }.doubling(true).unwrap().taps.len(), (1 << 20) + 1);
}

/// What the list of filters says is offered is what can be made.
#[test]
fn descriptions_are_complete_and_offers_are_true() {
    let mut registry = dsp_api::Registry::new();
    dsp_cascade::register(&mut registry, &(std::sync::Arc::new(dsp_convolver::resamplers) as dsp_api::registry::Convolver));
    for name in registry.names(dsp_api::Kind::Filter) {
        let offers = registry.about(dsp_api::Kind::Filter, &name).expect("described").offers.clone().expect("says what it offers");
        for (source, output) in [(44_100, 88_200), (44_100, 48_000), (44_100, 705_600), (44_100, 768_000), (96_000, 768_000), (96_000, 44_100), (48_000, 48_000), (44_100, 45_158_400), (0, 48_000), (48_000, 0)] {
            let made = registry.filter(&name).unwrap()(source, output, 1).is_some();
            assert_eq!(offers(source, output), made, "{name} from {source} to {output} Hz");
        }
    }
}
