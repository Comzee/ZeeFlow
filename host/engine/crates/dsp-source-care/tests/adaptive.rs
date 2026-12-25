// SPDX-License-Identifier: MIT
mod common;
use common::*;
use dsp_api::Process;
use dsp_source_care::adaptive::AdaptiveDeclip;

fn recover(mut p: AdaptiveDeclip, x: &[f64], step: usize) -> Vec<f64> {
    let mut y = x.to_vec();
    y.resize(x.len() + p.delay(), 0.0);
    y.chunks_mut(step).for_each(|b| p.process(b));
    assert!(y[..p.delay()].iter().all(|&v| v == 0.0));
    y.split_off(p.delay())
}

#[test]
fn invalid_samples_are_silence_and_nothing_exceeds_full_scale() {
    for rate in [0, 44_100, 96_000, 705_600, 768_000, u32::MAX] {
        let mut x: Vec<f64> = sine(rate.clamp(8000, 768000), 923.7, 1.68, 65001)
            .iter().map(|v| v.clamp(-0.91, 0.91)).collect();
        x.resize(100000, 0.0);
        let bad = [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -1e300, 1e300, 1.1, -2.0, 5e5];
        x[..bad.len()].copy_from_slice(&bad);
        x[65533..65533 + bad.len()].copy_from_slice(&bad);
        x[99999] = f64::NAN;
        for half in [false, true] {
            let p = if half { AdaptiveDeclip::with_headroom(rate) } else { AdaptiveDeclip::new(rate) };
            let y = recover(p, &x, 127);
            for (&a, &b) in x.iter().zip(&y) {
                assert!(b.abs() <= 1.0);
                if a.abs() <= 1.0 {
                    let kept = if half { 0.5 * a } else { a };
                    assert!(kept.abs() <= b.abs() && b.abs() <= 2.0 * kept.abs());
                    if kept != 0.0 { assert_eq!(b.signum(), a.signum()); }
                } else {
                    assert_eq!(b, 0.0);
                }
            }
        }
    }
}

#[test]
fn no_history_across_reset_or_channels_and_no_block_size_effect() {
    let rate = 44_100;
    let x: Vec<_> = (0..104_797).map(|i| {
        let t = i as f64 / rate as f64;
        (0.55 * (639.3 * t).cos() + 0.26 * (2537.0 * t).sin()).clamp(-0.46, 0.46)
    }).collect();
    let mut p = AdaptiveDeclip::new(rate);
    let want = recover(AdaptiveDeclip::new(rate), &x, usize::MAX);
    let mut data = x.clone();
    data.resize(x.len() + p.delay(), 0.0);
    let mut rng = Rng(199);
    let mut i = 0;
    while i < data.len() {
        let end = (i + (rng.next() % 39999) as usize).min(data.len());
        p.process(&mut data[i..end]);
        i = end;
    }
    assert_eq!(want, data[p.delay()..]);
    let mut count = 0;
    for (&a, &b) in x.iter().zip(&want) {
        if a != b {
            assert_eq!(a.abs(), 0.46);
            count += 1;
        }
    }
    assert!(count > 500);
    assert_eq!(count, p.rebuilt());
    p.process(&mut data[..55303]);
    p.reset();
    assert_eq!(0, p.rebuilt());
    let mut silent = vec![0.0; data.len()];
    p.process(&mut silent);
    assert!(silent.iter().all(|&a| a == 0.0));
    p.reset();
    assert_eq!(want, recover(p, &x, 1));
}

#[test]
fn deliberate_flats_and_signed_zero_pass_bit_for_bit() {
    let n = 80000;
    let pulse: Vec<_> = (0..n).map(|i| if i%133 < 8 { 0.98 } else { -0.3 }).collect();
    let sine = sine(48000, 322.1, 1.0, n);
    let square = sine.iter().map(|v| 0.45 * v.signum()).collect();
    let fuzz = sine.iter().map(|v| (4.0 * v).tanh()).collect();
    for x in [vec![-0.0; n], pulse, square, fuzz, sine] {
        let y = recover(AdaptiveDeclip::new(48000), &x, 573);
        assert!(x.iter().zip(y).all(|(a,b)| a.to_bits() == b.to_bits()));
    }
}

#[test]
fn dense_contacts_need_a_model_that_reproduces_the_observations() {
    // At this depth the rail dominates the histogram. A single partial
    // still gives enough pairs for the exact recurrence used in declip.
    for rate in [44_100, 48_000, 96_000, 705_600] {
        for hz in [73.1, 1000.0, 4531.7] {
            let x = sine(rate, hz, 0.88, rate as usize / 2);
            let cut: Vec<_> = x.iter().map(|v| v.clamp(-0.46, 0.46)).collect();
            let y = recover(AdaptiveDeclip::new(rate), &cut, 4031);
            for (&a, &b) in cut.iter().zip(&y) {
                if a.abs() < 0.46 { assert_eq!(a.to_bits(), b.to_bits()); }
            }
            let error = |v: &[f64]| v.iter().zip(&x).map(|(a,b)| (a-b).powi(2)).sum::<f64>();
            assert!(error(&y) < 0.01 * error(&cut), "{rate} Hz, {hz} Hz tone");
        }
    }
}

#[test]
fn short_hits_and_sustained_clipping_can_share_a_high_rate_stream() {
    // High-rate frames use finer steps for the brief gaps on the left.
    // After a pause, long crowded runs need the full prediction interval.
    for rate in [176_400, 705_600] {
        let n = 16_384 * (rate as usize / 44_100);
        let mut x = vec![0.0; 6*n];
        for (i, v) in x[..n].iter_mut().enumerate() {
            let t = std::f64::consts::TAU * i as f64 / rate as f64;
            *v = 0.22*(7061.4*t).cos() + 0.19*(10481.6*t).cos() + 0.16*(12577.0*t).cos();
        }
        for (i,v) in x[4*n..].iter_mut().enumerate() {
            let t = std::f64::consts::TAU * i as f64 / rate as f64;
            *v = 0.39*(175.7*t).cos() + 0.22*(251.0*t).cos() + 0.12*(630.5*t).sin();
        }
        let cut: Vec<_> = x.iter().map(|v| v.clamp(-0.48, 0.48)).collect();
        let y = recover(AdaptiveDeclip::new(rate), &cut, 1763);
        assert_eq!(y, recover(AdaptiveDeclip::new(rate), &cut, usize::MAX));
        for range in [0..n,4*n..6*n] {
            let error = |v: &[f64]| range.clone().map(|i| (v[i]-x[i]).powi(2)).sum::<f64>();
            assert!(error(&y) < error(&cut), "{rate} Hz, {range:?}");
        }
        for (&a, &b) in cut.iter().zip(&y) {
            if a.abs() < 0.48 { assert_eq!(a.to_bits(), b.to_bits()); }
        }
    }
}

#[test]
fn hard_and_rounded_peaks_on_the_same_signal() {
    let rate = 48_000;
    let original: Vec<_> = (0..105317).map(|i| {
        let t = i as f64 / rate as f64;
        0.4 * (1991.1 * t).cos() + 0.21 * (4261.7 * t).sin() + 0.12 * (6106.2 * t).cos()
    }).collect();
    for rounded in [false, true] {
        let ceiling = 0.48;
        let knee = if rounded { 0.31 } else { ceiling };
        let damaged: Vec<_> = original.iter().map(|&v| {
            if v.abs() <= knee { return v; }
            let r = ceiling - knee;
            if rounded { (knee + r * ((v.abs()-knee)/r).tanh()).copysign(v) } else { ceiling.copysign(v) }
        }).collect();
        let y = recover(AdaptiveDeclip::new(rate), &damaged, 27);
        let error = |a: &[f64]| a.iter().zip(&original).map(|(v,u)| (v-u).powi(2)).sum::<f64>();
        assert!(error(&y) < 0.25*error(&damaged), "rounded={rounded}");
        for (&v, &z) in damaged.iter().zip(&y) {
            if v.abs() < knee { assert_eq!(v.to_bits(), z.to_bits()); }
        }
        let full: Vec<_> = damaged.iter().map(|v| v*2.0).collect();
        let half = recover(AdaptiveDeclip::with_headroom(rate), &full, 51);
        assert_eq!(y, half);
    }
}

#[test]
fn registered_lanes_drain_the_last_peak_and_do_not_wake_the_other_channel() {
    use dsp_api::{Registry, Setup};
    let mut registry = Registry::new();
    dsp_source_care::register_source(&mut registry);
    for rate in [44100, 96000, 705600] {
        let make = registry.process("declip-adaptive").unwrap();
        let mut lanes = make(&Setup { rate_hz: rate, channels: 2, bits: 24 }).unwrap();
        let n = rate as usize / 2 + 171;
        let mut input = vec![0.0; n];
        for (i, v) in input.iter_mut().enumerate().skip(n/2) {
            let t = i as f64 / rate as f64;
            *v = (0.41 * (2311.1*t).cos() + 0.23 * (3933.4*t).sin()).clamp(-0.46,0.46);
        }
        let delay = lanes[0].delay();
        let mut loud = input.clone();
        loud.resize(n+delay, 0.0);
        let mut quiet = vec![0.0; loud.len()];
        for (a,b) in loud.chunks_mut(719).zip(quiet.chunks_mut(719)) {
            lanes[0].process(a);
            lanes[1].process(b);
        }
        let mut repaired = 0;
        for (&a, &b) in input.iter().zip(&loud[delay..]) {
            if a != b {
                assert_eq!(a.abs(), 0.46);
                repaired += 1;
            }
        }
        assert!(repaired > 100);
        assert!(quiet.iter().all(|&v| v == 0.0));
        lanes[0].process(&mut quiet);
        assert!(quiet.iter().all(|&v| v == 0.0));
    }
}
