// SPDX-License-Identifier: MIT
mod common;
use common::*;
use dsp_api::Process;
use dsp_level::volume::{Volume, RAMP_SECONDS};

const RATE: u32 = 44_100;
const RAMP: usize = (RATE as f64 * RAMP_SECONDS) as usize;

fn gains(v: &mut Volume, len: usize) -> Vec<f64> { let mut x = vec![1.0; len]; v.process(&mut x); x }

#[test]
fn at_rest_it_is_one_multiplication_and_unity_changes_no_bit() {
    let mut x = Random(1).noise(5000, 1.0);
    x.extend([0.0, -0.0, 1.0, -1.0, 5e-324, -1e-310, 1e300]);
    for gain in [1.0, -1.0, 0.7079457843841379, 0.0] {
        let mut y = x.clone();
        Volume::new(RATE, gain).process(&mut y);
        assert_eq!(bits(&y), bits(&x.iter().map(|x| x * gain).collect::<Vec<_>>()));
    }
}

#[test]
fn a_change_takes_one_ramp_is_monotone_and_ends_exactly() {
    for (from, to) in [(1.0, 0.0), (0.0, 1.0), (0.001, 0.7), (0.9, -0.9), (0.1, 0.3)] {
        let mut v = Volume::new(RATE, from);
        v.set_gain(to);
        let g = gains(&mut v, RAMP);
        assert!((g[0] - from).abs() < 1e-12);
        assert!(g.windows(2).all(|w| (w[1] - w[0]) * (to - from) >= -1e-16));
        assert_eq!(g[RAMP - 1], to);
        assert!(v.settled());
        assert!(g[RAMP / 2 - 1] - (from + to) / 2.0 < 1e-3);
    }
}

#[test]
fn a_storm_of_commands_stays_smooth_and_inside_what_was_asked() {
    let mut random = Random(7);
    let mut v = Volume::new(RATE, 0.5);
    let mut g = vec![];
    let mut last = 0.5;
    for _ in 0..3000 {
        last = 0.2 + 0.6 * random.next();
        v.set_gain(last);
        g.extend(gains(&mut v, random.below(300)));
    }
    assert!(g.iter().all(|g| (0.2..=0.8).contains(g)));
    // The steepest a sum of overlapping moves can be: the full span at the peak slope of the shape (630/256).
    let steepest = g.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f64::max);
    assert!(steepest < 0.6 * 2.47 / RAMP as f64, "{steepest}");
    gains(&mut v, 2 * RAMP);
    assert_eq!(gains(&mut v, 1), [last]);
}

#[test]
fn block_sizes_do_not_matter() {
    let play = |seed: u64| {
        let mut v = Volume::new(RATE, 0.8);
        let mut x = Random(3).noise(60_000, 1.0);
        for (i, part) in x.chunks_mut(1009).enumerate() {
            v.set_gain(0.1 + (i * 7 % 10) as f64 / 10.0);
            if i % 13 == 0 { v.fade_in(); }
            if seed == 0 { v.process(part) } else { in_random_blocks(part, seed + i as u64, |b| v.process(b)) }
        }
        bits(&x)
    };
    let whole = play(0);
    for seed in 1..5 { assert_eq!(whole, play(seed * 1000)); }
}

#[test]
fn broken_input_becomes_silence_and_leaves_no_trace() {
    let mut v = Volume::new(RATE, 0.5);
    let mut x = [1.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 1.0];
    v.set_gain(f64::NAN);
    v.process(&mut x);
    assert_eq!(x, [0.5, 0.0, 0.0, 0.0, 0.5]);
}

#[test]
fn reset_and_fade_in() {
    let mut v = Volume::new(RATE, 0.5);
    v.set_gain(0.25);
    gains(&mut v, 100);
    v.reset();
    assert_eq!(gains(&mut v, 3), [0.25; 3]);
    v.fade_in();
    let g = gains(&mut v, RAMP);
    assert!(g[0] < 1e-12 && g[RAMP - 1] == 0.25);
}
