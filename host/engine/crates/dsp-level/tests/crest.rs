// SPDX-License-Identifier: MIT
//! `limiter-crest`: what must hold whatever comes in, and what it is there for.
mod common;
use common::{bits, in_random_blocks, largest, tone, Random};
use dsp_api::LinkedProcess;
use dsp_level::crest::CrestLimiter;
use dsp_level::limiter::{LimiterSettings, LinkedLimiter};

/// One channel through `stage`, without the silence that comes first.
fn mono(stage: &mut CrestLimiter, x: &[f64], split: bool) -> Vec<f64> {
    let delay = stage.delay();
    let mut out = x.to_vec();
    out.resize(out.len() + delay, 0.);
    if split { in_random_blocks(&mut out, 743, |b| stage.process(&mut [b])) } else { stage.process(&mut [&mut out]) }
    assert!(out.iter().all(|v| v.abs() <= 1.));
    assert_eq!(largest(&out[..delay]), 0.);
    out.split_off(delay)
}

#[test]
fn broken_input_is_silent_and_no_volume_jump_passes_full_scale() {
    for rate in [44100, 96000, 352800, 705600, 768000] {
        let mut l = CrestLimiter::new(rate, 2);
        let delay = l.delay();
        let bad = [f64::NAN, f64::INFINITY, -f64::INFINITY, 1e300, -1e300, f64::MAX];
        let mut a = vec![0.; delay * 3 + 555];
        let mut b = a.clone();
        for (i, x) in a.iter_mut().enumerate().take(delay + 77) { *x = bad[i % bad.len()]; }
        b[..delay + 77].fill(0.35);
        l.process(&mut [&mut a, &mut b]);
        assert!(a.iter().all(|&x| x == 0.));
        assert_eq!(b[delay..2 * delay + 77], vec![0.35; delay + 77]);

        l.reset();
        let jump = delay + 31;
        for i in 0..2 * jump {
            a[i] = if i < jump { 0.16 } else { [1.8, -32., 0., -1.4][i % 4] };
            b[i] = if i < jump { -0.1 } else { bad[i % bad.len()] };
        }
        b[2 * jump..].fill(0.);
        l.process(&mut [&mut a, &mut b]);
        assert!(a.iter().chain(&b).all(|x| x.abs() <= 1.));
        assert!(a[..delay].iter().chain(&b[..delay]).all(|&x| x == 0.));
        assert!(b[delay + jump..].iter().all(|&x| x == 0.));
        assert!(a[delay + 2 * jump..].iter().all(|&x| x == 0.));
    }
}

#[test]
fn what_is_not_over_passes_bit_for_bit() {
    for hz in [8000, 44100, 88200, 96000, 123457, 352800, 705600, 768000, 1536000] {
        let mut l = CrestLimiter::new(hz, 1);
        for n in [1, l.delay() + 17] {
            l.reset();
            let mut x = Random(55).noise(n, 1.);
            if n > 5 { x[..5].copy_from_slice(&[-0., -1., 1., 5e-324, -5e-324]); }
            assert_eq!(bits(&x), bits(&mono(&mut l, &x, true)));
        }
    }
}

#[test]
fn neither_the_size_of_the_blocks_nor_what_was_before_a_reset_matters() {
    for hz in [44100, 96000, 176400, 705600] {
        let n = hz as usize / 2 + 631;
        let mut x = Random(29).noise(n, 0.65);
        for i in (0..n).step_by(2153) { x[i] = 1.2; }
        x[n - 1] = -5.;
        let mut l = CrestLimiter::new(hz, 1);
        let whole = mono(&mut l, &x, false);
        assert!((whole[n - 1] + 1.).abs() < 1e-10);
        // Broken off in the middle of its work.
        l.process(&mut [&mut x[..n / 3 + 7].to_vec()]);
        l.reset();
        assert_eq!(bits(&whole), bits(&mono(&mut l, &x, true)));
    }
}

/// What it is there for: a short peak goes above hearing, and neither the level nor the other channel moves.
#[test]
fn a_short_peak_costs_no_level_and_leaves_nothing_below_20_khz() {
    for hz in [88200, 96000, 192000, 352800, 705600, 768000, 1000001] {
        let n = hz as usize / 4;
        let mut x = vec![0.2; n];
        x[n / 3] = 1.115;
        let y = tone(n, 67.3, hz as f64, 0.6, 0.14);
        let mut l = CrestLimiter::new(hz, 2);
        let d = l.delay();
        let (mut a, mut b) = (x.clone(), y.clone());
        a.resize(n + d, 0.);
        b.resize(n + d, 0.);
        l.process(&mut [&mut a, &mut b]);
        assert_eq!(bits(&b[d..]), bits(&y));
        assert!(largest(&a) <= 1.);
        let error: Vec<_> = a[d..].iter().zip(&x).enumerate().filter(|(_, (a, b))| a != b).map(|(i, (a, b))| (i as f64, a - b)).collect();
        assert!(!error.is_empty());
        for f in [0., 21.5, 87.9, 287., 991., 7591., 11111.1, 19333., 20000.] {
            let at = |phase: f64| error.iter().map(|(i, v)| v * (std::f64::consts::TAU * f * i / hz as f64 + phase).cos()).sum::<f64>();
            assert!(at(0.).hypot(at(std::f64::consts::FRAC_PI_2)) < 2e-5, "{hz} {f}");
        }
        // The recommended one turns both channels down for it.
        let mut patient = LinkedLimiter::new(hz, 2, LimiterSettings::PCM);
        patient.process(&mut [&mut x.clone(), &mut y.clone()]);
        assert!(patient.deepest_db() > 0.9);
    }
}

#[test]
fn a_missing_channel_goes_on_in_silence_and_what_does_not_fit_is_silent() {
    let mut l = CrestLimiter::new(96000, 2);
    let d = l.delay();
    l.process(&mut [&mut [0.1; 19], &mut [0.25; 19]]);
    l.process(&mut [&mut vec![0.2; d + 123]]);
    let (mut a, mut b, mut c) = (vec![0.; d], vec![9.; d + 1], vec![7.; d]);
    l.process(&mut [&mut a, &mut b, &mut c]);
    assert_eq!((largest(&b), largest(&c)), (0., 0.));
}

#[test]
fn mono_on_two_channels_stays_mono_and_a_silent_side_stays_silent() {
    let mut x = Random(35).noise(160009, 0.73);
    x[12345] = 1.54;
    let alone = mono(&mut CrestLimiter::new(384000, 1), &x, true);
    let mut l = CrestLimiter::new(384000, 2);
    for both in [true, false] {
        l.reset();
        let mut a = x.clone();
        a.resize(a.len() + l.delay(), 0.);
        let mut b = if both { a.clone() } else { vec![0.; a.len()] };
        l.process(&mut [&mut a, &mut b]);
        assert_eq!(bits(&a[l.delay()..]), bits(&alone));
        if both { assert_eq!(bits(&a), bits(&b)) } else { assert_eq!(largest(&b), 0.) }
    }
}

#[test]
fn after_a_volume_turned_down_the_way_back_is_slow_and_never_louder() {
    let (hz, n) = (192000, 192000 * 3);
    // 2 dB over in long waves, which only the gain can take, then 16 dB down.
    let mut x = tone(n, 281., hz as f64, 1.26, 0.);
    x[hz / 2..].iter_mut().for_each(|x| *x *= 0.16);
    let y = mono(&mut CrestLimiter::new(hz as u32, 1), &x, true);
    let gain = |from: usize| (largest(&y[from..from + hz / 10]) / largest(&x[from..from + hz / 10])).log10() * 20.;
    assert!(y[hz / 2..].iter().zip(&x[hz / 2..]).all(|(y, x)| y.abs() <= x.abs()));
    assert!((-2.0..-1.5).contains(&gain(hz / 2 + 200)) && (-1.4..-1.1).contains(&gain(hz * 3 / 2)), "{} {}", gain(hz / 2 + 200), gain(hz * 3 / 2));
}
