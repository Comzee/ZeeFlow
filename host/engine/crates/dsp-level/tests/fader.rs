// SPDX-License-Identifier: MIT
mod common;
use common::*;
use dsp_api::Process;
use dsp_level::fader::Fader;

#[test]
fn at_rest_it_is_one_multiplication_and_a_change_ends_exactly() {
    let x = Random(4).noise(20_000, 1.0);
    for hz in [44_100, 705_600, 98_304_000] {
        let mut f = Fader::new(hz, 1.0);
        let mut y = x.clone();
        f.process(&mut y);
        assert_eq!(bits(&x), bits(&y));
        for gain in [0.3, -0.7, 0.0] {
            f.set(gain);
            f.process(&mut vec![0.0; f.settle_samples()]);
            let mut y = x.clone();
            f.process(&mut y);
            assert!(x.iter().zip(&y).all(|(x, y)| *y == x * gain));
        }
    }
}

#[test]
fn a_storm_of_commands_stays_inside_what_was_asked_and_blocks_do_not_matter() {
    let play = |seed: u64| {
        let (mut r, mut f, mut g) = (Random(9), Fader::new(48_000, 0.5), vec![]);
        for i in 0..3000 {
            f.set(0.2 + 0.6 * r.next());
            if i == 1500 { f.set(f64::NAN); }
            let mut x = vec![1.0; r.below(300)];
            if seed == 0 { f.process(&mut x) } else { in_random_blocks(&mut x, seed + i, |b| f.process(b)) }
            g.extend(x);
        }
        g
    };
    let g = play(0);
    assert!(g.iter().all(|g| (0.2..=0.8).contains(g)));
    // A B-spline moves at most the largest difference of two neighbouring points per step, here 120 samples.
    assert!(g.windows(2).all(|w| (w[1] - w[0]).abs() <= 0.6 / 120.0 + 1e-15));
    for seed in 1..4 { assert_eq!(bits(&g), bits(&play(seed * 10_000))); }
}

#[test]
fn fade_in_and_broken_numbers() {
    let mut f = Fader::new(48_000, 0.5);
    f.fade_in();
    let mut x = vec![1.0; f.settle_samples() + 1];
    f.process(&mut x);
    assert!(x[0] == 0.0 && x.is_sorted() && *x.last().unwrap() == 0.5);
    let mut x = [f64::NAN, f64::INFINITY, 1.0];
    f.process(&mut x);
    assert_eq!(x, [0.0, 0.0, 0.5]);
}
