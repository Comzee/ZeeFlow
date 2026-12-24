// SPDX-License-Identifier: MIT
//! The end of a DSD stream.
use dsp_api::{Modulator, Registry, Setup};
use dsp_seam::{end_bytes, end_dsd, SILENCE_BYTE};
use std::f64::consts::TAU;

fn modulator(name: &str, rate_hz: u32) -> Box<dyn Modulator> {
    let mut r = Registry::new();
    dsp_basic::register(&mut r);
    dsp_dsd_compensated::register(&mut r);
    r.modulator(name).unwrap()(&Setup { rate_hz, bits: 1, channels: 1 }).unwrap().pop().unwrap()
}
fn bits(b: &[u8]) -> Vec<f64> {
    b.iter().flat_map(|b| (0..8).map(move |i| if b >> (7 - i) & 1 == 1 { 1.0 } else { -1.0 })).collect()
}
/// The loudest moment below 20 kHz.
fn loudest(bytes: &[u8], rate: f64) -> f64 {
    let n = (8.0 * rate / 20_000.0) as usize | 1;
    let mut h: Vec<f64> = (0..n).map(|i| {
        let (t, w) = (i as f64 - (n / 2) as f64, TAU * (i as f64 + 0.5) / n as f64);
        let x = TAU * 20_000.0 / rate * t;
        (if t == 0.0 { 1.0 } else { x.sin() / x }) * (0.42 - 0.5 * w.cos() + 0.08 * (2.0 * w).cos())
    }).collect();
    let g: f64 = h.iter().sum();
    h.iter_mut().for_each(|v| *v /= g);
    let x = bits(bytes);
    let peak = (0..x.len() - n).step_by(n / 40).map(|k| x[k..].iter().zip(&h).map(|(x, h)| x * h).sum::<f64>().abs()).fold(0.0, f64::max);
    20.0 * (peak / 0.5).log10()
}

#[test]
fn the_end_is_not_heard() {
    let rate = 2_822_400;
    for name in ["simple-2", "seven-single", "seven-pair"] {
        let mut m = modulator(name, rate);
        for trial in 0..8 {
            // A tone that stops at some phase and with it leaves the noise at any fraction.
            let music = 40_000 + 8 * 100 * trial;
            let x: Vec<f64> = (0..music + 16_384).map(|n| if n < music { 0.3 * (TAU * 700.0 * n as f64 / rate as f64).sin() * (1.0 - n as f64 / music as f64).powi(2) } else { 0.0 }).collect();
            let mut y = vec![0; x.len() / 8 + end_bytes(rate) + 1000];
            let (head, rest) = y.split_at_mut(x.len() / 8);
            m.process(&x, head);
            let kept = end_dsd(m.as_mut(), rate, &mut rest[..end_bytes(rate)]);
            rest[end_bytes(rate)..].fill(SILENCE_BYTE);
            assert!(kept > 0 && kept <= end_bytes(rate) && rest[kept..].iter().all(|b| *b == SILENCE_BYTE));
            let found = loudest(&y[(music + 8192) / 8..], rate as f64);
            assert!(found < -57.0, "{name}, end {trial}: {found:.1} dB");
        }
    }
}

/// Only 0x69 and its inverse have as many ones as zeros, and balanced first and second moments.
#[test]
fn the_silence_byte_is_the_quietest() {
    let balanced = |b: &u8| (0..3).all(|p| bits(&[*b]).iter().enumerate().map(|(i, v)| v * (i as f64).powi(p)).sum::<f64>() == 0.0);
    assert_eq!((0..=255u8).filter(balanced).collect::<Vec<_>>(), [SILENCE_BYTE, !SILENCE_BYTE]);
}

#[test]
fn a_short_end_is_still_an_end() {
    for n in [0, 1, 200, 400, 2000] {
        let mut y = vec![1; n];
        let kept = end_dsd(modulator("simple-2", 2_822_400).as_mut(), 2_822_400, &mut y);
        assert!(kept <= n && y[kept..].iter().all(|b| *b == SILENCE_BYTE));
    }
}
