// SPDX-License-Identifier: MIT
//! The light filter, and the two-stage form against the single stage.

mod common;
use common::*;
use dsp_api::{Fir, FirDesign};
use dsp_convolver::light::{EDGE, bridge, downsampler, upsampler};
use dsp_convolver::plan::{Options, Run};
use dsp_convolver::route::{BRIDGED, Stages, TWO_STAGE, TWO_STAGE_FOR_DSD, chain, light_factor};
use common::standin::WindowedSinc;
use std::f64::consts::TAU;

/// Largest error of any phase over 0..EDGE: how far the filter is from a perfect delay by p / R.
fn worst_phase_error(fir: &Fir) -> f64 {
    let r = fir.up as usize;
    let mut worst = 0.0f64;
    for p in 0..r {
        for step in 0..=200 {
            let w = TAU * EDGE * step as f64 / 200.0;
            let (mut re, mut im) = (0.0, 0.0);
            for (k, t) in fir.taps[p..].iter().step_by(r).enumerate() {
                let angle = w * (k as f64 - 8.0 + p as f64 / r as f64);
                re += t * angle.cos();
                im -= t * angle.sin();
            }
            worst = worst.max((re - 1.0).hypot(im));
        }
    }
    db(worst)
}

#[test]
fn the_light_filter_is_exact_to_230_db_at_every_factor() {
    for log in 1..=8 {
        let error = worst_phase_error(&upsampler(1 << log));
        assert!(error < -230.0, "x{}: {error:.1} dB", 1 << log);
    }
}

#[test]
fn factors_are_split_as_the_public_description_says() {
    // first stage at least 8x, and one stage only below 16x in all
    assert_eq!(light_factor(44_100, 11_289_600, TWO_STAGE), 32);
    assert_eq!(light_factor(44_100, 11_289_600, TWO_STAGE_FOR_DSD), 16);
    assert_eq!(light_factor(44_100, 705_600, TWO_STAGE), 2);
    assert_eq!(light_factor(44_100, 352_800, TWO_STAGE), 1);
    assert_eq!(light_factor(44_100, 705_600, TWO_STAGE_FOR_DSD), 1);
    assert_eq!(light_factor(44_100, 12_288_000, TWO_STAGE), 32); // 384 kHz, 8.7x
    assert_eq!(light_factor(2_822_400, 44_100, TWO_STAGE), 8);
    assert_eq!(light_factor(44_100, 11_289_600, Stages::One), 1);
}

/// One long FIR that does what the chain does.
fn merged(chain: &[Fir]) -> Fir {
    let [a, b] = chain else { panic!("two stages") };
    // on the common grid the first filter's taps are b.up apart and the second's a.down (the two rate
    // changers may be swapped, because b.up and a.down have no common factor)
    let (step_a, step_b) = (b.up as usize, a.down as usize);
    let mut taps = vec![0.0; (a.taps.len() - 1) * step_a + (b.taps.len() - 1) * step_b + 1];
    for (i, x) in a.taps.iter().enumerate() {
        for (j, y) in b.taps.iter().enumerate() {
            taps[i * step_a + j * step_b] += x * y;
        }
    }
    Fir { up: a.up * b.up, taps, centre: a.centre * step_a as f64 + b.centre * step_b as f64, ..a.clone() }
}

/// The same music through one stage and through two. Both designs sample one continuous filter.
#[test]
fn two_stages_equal_one_within_the_stated_error() {
    let x = Noise(11).take(1500);
    // beta 23: stopband near -217 dB; the gentle one lets images through up to 26 kHz
    let steep = WindowedSinc { periods: 128.0, cut: 0.9, beta: 23.0 };
    let gentle = WindowedSinc { periods: 48.0, cut: 1.0, beta: 23.0 };
    for (name, design) in [("steep", steep), ("gentle", gentle)] {
        for (from, to) in [(44_100, 2_822_400), (44_100, 3_072_000), (96_000, 1_536_000), (2_822_400, 44_100), (3_072_000, 44_100)] {
            let single = design.design(from, to).unwrap();
            let pair = chain(&design, from, to, TWO_STAGE).unwrap();
            assert_eq!(pair.len(), 2);
            // for the way down: noise at the high rate, so that all of it could alias
            let x: Vec<f64> = if from > to { Noise(12).take(100_000) } else { x.clone() };
            let one = run(&[&single], &Options::default(), &x);
            let two = run(&[&pair[0], &pair[1]], &Options::default(), &x);
            let error = difference(&one, &two);
            println!("{name:6} {from} to {to}: one stage and two differ by {error:.1} dB at most");
            assert!(error < -205.0, "{name} {from} to {to}: {error:.1} dB");
        }
    }
}

/// The chain computes exactly its own merged filter, alignment and ends included.
#[test]
fn the_chain_is_its_merged_filter() {
    let x = Noise(13).take(700);
    let design = WindowedSinc { periods: 40.0, cut: 0.95, beta: 9.0 };
    for (from, to) in [(44_100, 1_411_200), (44_100, 1_536_000)] {
        let pair = chain(&design, from, to, TWO_STAGE).unwrap();
        for run_as in [Run::Direct, Run::Transform] {
            let two = run(&[&pair[0], &pair[1]], &options(run_as), &x);
            let one = run(&[&merged(&pair)], &options(Run::Direct), &x);
            assert!(difference(&one, &two) < -290.0, "{:.1}", difference(&one, &two));
            let raw_two = run(&[&pair[0], &pair[1]], &whole(run_as), &x);
            let raw_one = run(&[&merged(&pair)], &whole(Run::Direct), &x);
            // both start together; the tails may be counted to within one intermediate sample
            let n = raw_one.len().min(raw_two.len());
            assert!(difference(&raw_one[..n], &raw_two[..n]) < -290.0);
        }
    }
}

#[test]
fn the_way_down_uses_the_same_taps() {
    let (up, down) = (upsampler(16), downsampler(16));
    assert!(up.taps.iter().zip(&down.taps).all(|(u, d)| u / 16.0 == *d));
}

/// Largest error of any phase of the bridge at `f` cycles per intermediate sample.
fn bridge_error(fir: &Fir, f: f64) -> f64 {
    let up = fir.up as usize;
    let mut worst = 0.0f64;
    for p in 0..up {
        let (mut re, mut im) = (0.0, 0.0);
        for (k, t) in fir.taps[p..].iter().step_by(up).enumerate() {
            let angle = TAU * f * ((p + k * up) as f64 - fir.centre) / up as f64;
            re += t * angle.cos();
            im -= t * angle.sin();
        }
        worst = worst.max((re - 1.0).hypot(im));
    }
    db(worst)
}

#[test]
fn the_bridge_computes_every_point_between() {
    for (up, down) in [(2, 1), (256, 1), (320, 147), (20, 147), (40_960, 147), (147, 160)] {
        let fir = bridge(up, down).unwrap();
        assert_eq!((fir.up, fir.down), (up, down));
        assert_eq!(fir.centre as u32 % down, 0);
        assert!(fir.taps[0] == 0.0 && fir.taps[1..].iter().eq(fir.taps[1..].iter().rev()));
        // after 8x, 1/16 is the source's Nyquist frequency and 1/8 the whole source rate
        let (music, all) = (bridge_error(&fir, 1.0 / 16.0), bridge_error(&fir, 1.0 / 8.0));
        println!("{up}/{down}: {music:.0} dB to 1/16, {all:.0} dB to 1/8");
        assert!(music < -290.0 && all < -240.0, "{up}/{down}: {music:.1}, {all:.1}");
    }
    assert!(bridge(0, 1).is_none() && bridge(1, 0).is_none() && bridge(u32::MAX, 1).is_none());
}

/// A filter that only offers doublings goes across the families, and gives what its own design for that pair would.
#[test]
fn bridged_equals_one_stage_across_the_families() {
    struct Doublings(WindowedSinc);
    impl FirDesign for Doublings {
        fn name(&self) -> &'static str {
            "doublings"
        }
        fn design(&self, source_hz: u32, output_hz: u32) -> Option<Fir> {
            (output_hz % source_hz == 0 && (output_hz / source_hz).is_power_of_two()).then(|| self.0.design(source_hz, output_hz))?
        }
    }
    let x = Noise(14).take(1500);
    let steep = WindowedSinc { periods: 128.0, cut: 0.9, beta: 23.0 };
    for (from, to) in [(44_100, 48_000), (44_100, 192_000), (44_100, 384_000), (44_100, 768_000), (48_000, 705_600), (44_100, 3_072_000), (44_100, 705_600)] {
        assert!(from == 44_100 && to == 705_600 || chain(&Doublings(steep), from, to, Stages::One).is_err());
        let pair = chain(&Doublings(steep), from, to, BRIDGED).unwrap();
        let two = run(&[&pair[0], &pair[1]], &Options::default(), &x);
        let one = run(&[&steep.design(from, to).unwrap()], &Options::default(), &x);
        let error = difference(&one, &two);
        println!("{from} to {to}: one stage and bridged differ by {error:.1} dB at most");
        assert!(error < -205.0, "{from} to {to}: {error:.1} dB");
    }
    // SOURCE: own | resampling-notes.md "Reverse bridge". Compare on broadband noise including frequencies that fold.
    for from in [48_000, 192_000, 352_800, 768_000, 3_072_000] {
        let to = 44_100;
        let pair = chain(&Doublings(steep), from, to, BRIDGED).unwrap();
        let two = run(&pair.iter().collect::<Vec<_>>(), &Options::default(), &x);
        let one = run(&[&steep.design(from, to).unwrap()], &Options::default(), &x);
        let error = difference(&one, &two);
        assert!(error < -205.0, "{from} to {to}: {error:.1} dB");
    }
    assert!(chain(&Doublings(steep), 44_100, 44_100, BRIDGED).is_err());
}
