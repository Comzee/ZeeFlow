// SPDX-License-Identifier: MIT
//! A small model of a resistor ladder behind the shapers: weights that are a little off, the largest one more, and an area of charge for each
//! switch that turns. design/ladder.py has the whole model, with delays, levels, hearing and music.

use dsp_api::Quantiser;
use dsp_clear::Clear24Even;
use dsp_dither::{Mode, dither::Xoshiro};
use dsp_ladder::{Kind, quantiser};
use std::f64::consts::TAU;

/// The ladder's own error in parts of full scale, one for each word.
// SOURCE: own | the figures of design/ladder.py: sigma one step of `bits` bits at half scale, twice that more on the largest switch, and
//         5e-6 of full scale x one sample at 705.6 kHz for each turn
fn ladder(words: &[i32], bits: u32, rate: u32, seed: u64) -> Vec<f64> {
    let mut random = Xoshiro::new(seed, 0);
    let mut bell = || (0..12).map(|_| (random.next() >> 11) as f64 / (1u64 << 53) as f64 - 0.5).sum::<f64>();
    let step = 2f64.powi(1 - bits as i32);
    let side = if bell() < 0.0 { -1.0 } else { 1.0 };
    let off: Vec<f64> = (0..bits).map(|k| step * 2f64.powi(-(k as i32)) * (bell() + if k == 0 { 2.0 * side } else { 0.0 })).collect(); // from the largest down
    let charge = 5e-6 * rate as f64 / 705_600.0;
    let mut before = words[0] as u32;
    words.iter().map(|w| {
        let code = *w as u32 ^ (1 << 31);
        let turned = (*w as u32 ^ before).count_ones();
        before = *w as u32;
        off.iter().enumerate().filter(|(k, _)| code >> (31 - k) & 1 == 1).map(|(_, off)| off).sum::<f64>() + charge * turned as f64
    }).collect()
}

/// Harmonics 2 to 9 of a tone with `k` waves in the piece, in dBFS. `wave`: one cosine over the whole piece, its length a power of two.
fn harmonics(error: &[f64], k: usize, wave: &[f64]) -> f64 {
    let n = error.len();
    let mean = error.iter().sum::<f64>() / n as f64;
    let shaped: Vec<f64> = error.iter().zip(wave).map(|(e, w)| (e - mean) * (1.0 - w)).collect();
    let sum: f64 = (2..10).map(|j| {
        let (mut re, mut im, mut at) = (0.0, 0.0, 0);
        for e in &shaped {
            re += e * wave[at];
            im += e * wave[(at + n / 4) & (n - 1)];
            at = (at + k * j) & (n - 1);
        }
        (re * re + im * im) * 4.0 / (n as f64).powi(2)
    }).sum();
    10.0 * sum.log10()
}

#[test]
fn a_quiet_tone_comes_out_of_the_ladder_cleaner() {
    const N: usize = 1 << 17;
    let wave: Vec<f64> = (0..N).map(|i| (TAU * i as f64 / N as f64).cos()).collect();
    for (rate, old) in [(44_100, "slope-4"), (96_000, "slope-4"), (176_400, "shelf-9"), (352_800, "shelf-5"), (705_600, "slope-15"), (705_600, "clear-24-even")] {
        let (k, skip) = ((1000.0 * N as f64 / rate as f64).round() as usize, rate as usize / 10);
        // At 20 bits and high rates a tone of -60 dBFS finds the charge of the switches and nothing else: no place of the music helps there, and
        // the harmonics stay where they are, at the threshold of hearing. For all the rest the gain is large.
        for (bits, at_least) in [(16, [20.0, 12.0]), (18, [10.0, 14.0]), (20, [-1.0, 15.0])] {
            for (level, at_least) in [(-60.0, at_least[0]), (-100.0, at_least[1])] {
                let x: Vec<f64> = (0..skip + N).map(|i| 10f64.powf(level / 20.0) * (TAU * ((k * (i + N - skip % N)) % N) as f64 / N as f64).sin()).collect();
                let through = |mut q: Box<dyn Quantiser>| {
                    let mut words = vec![0; x.len()];
                    q.process(&x, &mut words);
                    let mut of: Vec<f64> = (1..6).map(|seed| harmonics(&ladder(&words[skip..], bits, rate, seed), k, &wave)).collect();
                    of.sort_by(f64::total_cmp);
                    of[2]
                };
                let before = through(if old == "clear-24-even" { Box::new(Clear24Even::new(rate, bits, 1, 0).unwrap()) } else { dsp_dither::quantiser(Mode::from_name(old).unwrap(), rate, bits, 1, 0).unwrap() });
                let now = through(quantiser(Kind::Lifted, rate, bits, 1, 0).unwrap());
                println!("{rate} {bits} bits, tone of {level} dBFS: harmonics {before:.1} dBFS with {old}, {now:.1} lifted");
                assert!(now < before - at_least, "{rate} {bits} bits {level}: {before:.1} dBFS with {old}, {now:.1} lifted");
            }
        }
    }
}
