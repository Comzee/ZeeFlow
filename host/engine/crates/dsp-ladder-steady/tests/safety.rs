// SPDX-License-Identifier: MIT
use dsp_api::Quantiser;
use dsp_ladder_steady::Ladder;

const RATES: [u32; 10] = [44100, 48000, 88200, 96000, 176400, 192000, 352800, 384000, 705600, 768000];

fn run(q: &mut Ladder, x: &[f64]) -> Vec<i32> {
    let mut y = vec![0; x.len()];
    q.process(x, &mut y);
    y
}

#[test]
fn invalid_settings_are_refused() {
    for rate in [0, 44101, u32::MAX] {
        assert!(Ladder::new(rate, 16, 1.0, 0, 0).is_none());
    }
    for bits in [0, 15, 33, u32::MAX] {
        assert!(Ladder::new(44100, bits, 1.0, 0, 0).is_none());
    }
    assert!(Ladder::new(44100, 16, 1.0, 0, u32::MAX).is_none());
    for gap in [f64::NAN, f64::INFINITY, -1e300, 0.499, 1.501] {
        assert!(Ladder::new(48000, 16, gap, 0, 0).is_none());
    }
}

#[test]
fn broken_samples_act_as_zero_even_between_rails_and_silence() {
    let mut input = vec![1.0; 4096];
    input.extend([-1.0; 4096]);
    input.extend([1.0, -1.0].repeat(4096));
    input.extend([f64::NAN, 1e300, -1e300, f64::INFINITY, f64::NEG_INFINITY, f64::MAX, 5e-324].repeat(800));
    input.extend([0.0; 2048]);
    input.extend([1.00001, -1.1, 2.0, -2.0, 2.00001, -3.0].repeat(97));
    input.extend([0.98, -0.98, 0.001, 0.0, 1.0, 0.0].repeat(513));
    let clean: Vec<_> = input.iter().map(|&x| if x.abs() > 2.0 || !x.is_finite() { 0.0 } else { x.clamp(-1.0, 1.0) }).collect();
    for rate in RATES {
        for bits in [16, 18, 20, 24, 32] {
            for gap in [0.5, 1.0, 1.5] {
                let mut q = Ladder::new(rate, bits, gap, 4, 1).unwrap();
                assert_eq!(bits, q.bits());
                let y = run(&mut q, &input);
                q.reset();
                assert_eq!(y, run(&mut q, &clean));
                for (&word, &x) in y.iter().zip(&clean) {
                    let code = word >> (32 - bits);
                    assert_eq!(code << (32 - bits), word);
                    let scale = (1_u64 << (bits - 1)) as f64;
                    assert!((code as f64 - scale * x).abs() < 10.0);
                }
            }
        }
    }
}

#[test]
fn arbitrary_cuts_and_seeks() {
    let x: Vec<_> = (0..11003).map(|i| if i % 271 < 189 { (0.123 * i as f64).cos() } else { 0.0 }).collect();
    for rate in RATES {
        let mut q = Ladder::new(rate, 18, 1.27, 93, 0).unwrap();
        let y = run(&mut q, &x);
        for size in [1, 7, 256, 1447] {
            q.process(&x[..9], &mut [0; 9]);
            q.reset();
            let mut split = vec![0; x.len()];
            for (a, b) in x.chunks(size).zip(split.chunks_mut(size)) {
                q.process(&[], &mut []);
                q.process(a, b);
            }
            assert_eq!(y, split);
        }
    }
}

#[test]
fn a_loud_left_channel_cannot_change_a_quiet_right() {
    let mut parts = dsp_api::Registry::new();
    dsp_ladder_steady::register_measured(&mut parts, 20, [1.25; 2]).unwrap();
    let setup = dsp_api::Setup { rate_hz: 705600, bits: 20, channels: 2 };
    let mut pair = parts.quantiser(dsp_ladder_steady::MEASURED).unwrap()(&setup).unwrap();
    let mut right = Ladder::new(705600, 20, 1.25, 1, 1).unwrap();
    for i in 0..100 {
        let mut output = [0; 173];
        pair[0].process(&[if i % 2 == 0 { 1.0 } else { -1.0 }; 173], &mut output);
        if i == 51 { pair[0].reset(); }
        pair[1].process(&[0.0; 173], &mut output);
        assert_eq!(output.as_slice(), run(&mut right, &[0.0; 173]));
    }
}
