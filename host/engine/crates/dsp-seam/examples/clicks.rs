// SPDX-License-Identifier: MIT
//! How loud is the click when a DSD stream ends and the silence pattern takes over? The stream cut at once, cut at the byte within the
//! next 4 ms at which the noise adds up to least, and ended by `end_dsd`. dB under a sine at 0 dBFS, up to 20 kHz, over 40 ends;
//! last the same without any end: what the modulator itself leaves in silence.
//!
//! clicks [MODULATOR ...]

use dsp_api::{Registry, Setup};
use dsp_seam::{end_bytes, end_dsd, SILENCE_BYTE};
use std::f64::consts::{PI, TAU};

fn low_pass(rate: f64) -> Vec<f64> {
    let n = (8.0 * rate / 20_000.0) as usize | 1;
    let h: Vec<f64> = (0..n).map(|i| {
        let (t, w) = (i as f64 - (n / 2) as f64, TAU * (i as f64 + 0.5) / n as f64);
        let x = TAU * 20_000.0 / rate * t;
        (if t == 0.0 { 1.0 } else { x.sin() / x }) * (0.42 - 0.5 * w.cos() + 0.08 * (2.0 * w).cos())
    }).collect();
    let sum: f64 = h.iter().sum();
    h.into_iter().map(|v| v / sum).collect()
}
fn bits(bytes: &[u8]) -> impl Iterator<Item = f64> + '_ {
    bytes.iter().flat_map(|b| (0..8).map(move |i| if b >> (7 - i) & 1 == 1 { 1.0 } else { -1.0 }))
}

/// The loudest moment of the band up to 20 kHz.
fn loudest(bytes: &[u8], h: &[f64]) -> f64 {
    let x: Vec<f64> = bits(bytes).collect();
    let peak = (0..x.len() - h.len()).step_by(h.len() / 60).map(|n| x[n..].iter().zip(h).map(|(x, h)| x * h).sum::<f64>().abs()).fold(0.0, f64::max);
    20.0 * (peak / 0.5).max(1e-12).log10()
}

fn main() {
    let mut r = Registry::new();
    dsp_basic::register(&mut r);
    dsp_dsd_compensated::register(&mut r);
    let mut names: Vec<String> = std::env::args().skip(1).collect();
    if names.is_empty() { names = ["simple-2", "five-single", "seven-single", "seven-pair", "seven-quad"].map(String::from).to_vec(); }
    println!("{:14} {:7} {:>17} {:>17} {:>17} {:>17}   (median, worst)", "modulator", "rate", "cut at once", "best of 4 ms", "end_dsd", "never ended");
    for name in &names { for (label, rate) in [("DSD64", 2_822_400u32), ("DSD128", 5_644_800), ("DSD256", 11_289_600)] {
        let h = low_pass(rate as f64);
        let Some(made) = r.modulator(name).unwrap()(&Setup { rate_hz: rate, bits: 1, channels: 1 }) else { continue };
        let mut m = made.into_iter().next().unwrap();
        let mut found = vec![Vec::new(); 4];
        let ms = rate as usize / 1000;
        for trial in 0..40usize {
            // Music just faded to nothing, then 5 ms and a little more of silence.
            let quiet = (ms * 5 + trial * 1237) / 8 * 8;
            let music = ms * 20 / 8 * 8;
            let f = 200.0 + 97.0 * trial as f64;
            let x: Vec<f64> = (0..music + quiet).map(|n| if n < music { 0.7 * (TAU * f * n as f64 / rate as f64).sin() * (0.5 + 0.5 * (PI * n as f64 / music as f64).cos()) } else { 0.0 }).collect();
            let (after, long) = (3 * h.len() / 8, end_bytes(rate));
            for (k, found) in found.iter_mut().enumerate() {
                let mut y = vec![SILENCE_BYTE; x.len() / 8 + long + after];
                m.reset();
                let (head, rest) = y.split_at_mut(x.len() / 8);
                m.process(&x, head);
                match k {
                    0 => {}
                    1 => {
                        let window = ms / 2;                       // 4 ms in bytes
                        m.process(&vec![0.0; window * 8], &mut rest[..window]);
                        let (mut s1, mut best) = (0.0, (f64::INFINITY, 0));
                        // From the start of the stream, so that the sum is the true one.
                        let wanted: f64 = 0.5 * x.iter().sum::<f64>();
                        for (i, b) in head.iter().chain(rest[..window].iter()).enumerate() {
                            s1 += 2.0 * b.count_ones() as f64 - 8.0;
                            if i >= head.len() && (s1 - wanted).abs() < best.0 { best = ((s1 - wanted).abs(), i + 1 - head.len()); }
                        }
                        rest[best.1..].fill(SILENCE_BYTE);
                    }
                    2 => { end_dsd(m.as_mut(), rate, &mut rest[..long]); }
                    _ => m.process(&vec![0.0; rest.len() * 8], rest),
                }
                // From well inside the silence: the music and what the modulator holds of it are out.
                found.push(loudest(&y[(music + ms * 3) / 8..], &h));
            }
        }
        print!("{name:14} {label:7}");
        for c in &mut found { c.sort_by(f64::total_cmp); print!(" {:8.1} {:8.1} ", c[20], c[39]); }
        println!();
    } }
}
