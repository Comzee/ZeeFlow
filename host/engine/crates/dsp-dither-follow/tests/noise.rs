// SPDX-License-Identifier: MIT
//! What it is for, and what dither must keep doing: the noise lies where the filter puts it, a tone far below one step comes through clean,
//! the noise does not come and go in a fade, a moving curve does not click, and the loop is the sum it claims to be.

use dsp_api::Quantiser;
use dsp_dither_follow::{Mode, ORDER, RATES, Shaper, noise_db, quantiser};
use std::f64::consts::TAU;

fn random(seed: u64) -> impl FnMut() -> f64 {
    let mut s = seed;
    move || {
        s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (s >> 32) as f64 / 4_294_967_296.0 * 2.0 - 1.0
    }
}

/// Words minus input, in steps.
fn noise(q: &mut dyn Quantiser, x: &[f64]) -> Vec<f64> {
    let (bits, mut words) = (q.bits(), vec![0; x.len()]);
    q.process(x, &mut words);
    let steps = 2f64.powi(bits as i32 - 1);
    x.iter().zip(&words).map(|(x, w)| *w as f64 / 2f64.powi(32 - bits as i32) - x * steps).collect()
}

/// The size of the part of `x` at `f` cycles per sample.
fn size(x: &[f64], f: f64) -> f64 {
    let n = x.len() as f64;
    let (s, c) = x.iter().enumerate().fold((0.0, 0.0), |(s, c), (i, x)| {
        let (w, a) = (1.0 - (TAU * i as f64 / n).cos(), TAU * f * i as f64);
        (s + x * w * a.sin(), c + x * w * a.cos())
    });
    2.0 * f64::hypot(s, c) / n
}

/// Power between two frequencies, in step^2 for a band as wide as half the rate, by many short looks.
fn density(x: &[f64], low: f64, high: f64) -> f64 {
    let n = 512;
    let window: Vec<f64> = (0..n).map(|i| (0.5 - 0.5 * (TAU * i as f64 / n as f64).cos()).powi(2)).collect();
    let norm: f64 = window.iter().map(|w| w * w).sum();
    let bins: Vec<usize> = ((low * n as f64).ceil() as usize..=(high * n as f64) as usize).collect();
    let mut sum = 0.0;
    for &k in &bins {
        let turn: Vec<(f64, f64)> = (0..n).map(|i| (TAU * (k * i) as f64 / n as f64).sin_cos()).collect();
        for block in x.chunks_exact(n) {
            let (s, c) = block.iter().zip(&window).zip(&turn).fold((0.0, 0.0), |(s, c), ((x, w), t)| (s + x * w * t.0, c + x * w * t.1));
            sum += (s * s + c * c) / norm;
        }
    }
    sum / (bins.len() * (x.len() / n)) as f64
}

fn db(p: f64) -> f64 {
    10.0 * p.log10()
}

/// 1 + h1/z + ... at `f` cycles per sample, as a power.
fn curve(h: &[f64; ORDER], f: f64) -> f64 {
    let (re, im) = h.iter().enumerate().fold((1.0, 0.0), |(re, im), (i, h)| (re + h * (TAU * f * (i + 1) as f64).cos(), im + h * (TAU * f * (i + 1) as f64).sin()));
    re * re + im * im
}

#[test]
fn the_noise_lies_on_its_curve() {
    for rate in RATES {
        for mode in Mode::ALL {
            let mut s = Shaper::new(mode, rate, 16, 4, 0).unwrap();
            let e = noise(&mut s, &vec![0.0; 1 << 17]);
            let h = s.filter();
            let all = e.iter().map(|e| e * e).sum::<f64>() / e.len() as f64;
            assert!((db(all / 0.25) - noise_db(&h)).abs() < 0.1, "{rate}: {} against {}", db(all / 0.25), noise_db(&h));
            for hz in [500.0, 2000.0, 4000.0, 8000.0, 12_000.0, 16_000.0, 19_000.0] {
                let (low, high) = ((hz - 400.0) / rate as f64, (hz + 400.0) / rate as f64);
                let expected = (0..100).map(|i| curve(&h, low + (high - low) * (i as f64 + 0.5) / 100.0)).sum::<f64>() / 100.0;
                let found = density(&e, low, high) / 0.25;
                assert!((db(found) - db(expected)).abs() < 1.2, "{mode:?} {rate} at {hz}: {:.1} against {:.1}", db(found), db(expected));
            }
        }
    }
}

/// The figures the crate is there for: the noise from 2 to 5 kHz, where the ear is keenest, against the best shaper of dsp-dither there.
#[test]
fn it_is_quieter_where_the_ear_is_keenest() {
    for rate in RATES {
        let quiet = vec![0.0; 1 << 17];
        let band = |q: &mut dyn Quantiser| db(density(&noise(q, &quiet), 2000.0 / rate as f64, 5000.0 / rate as f64) / 0.25);
        let new = band(&mut *quantiser(Mode::Music, rate, 16, 1, 0).unwrap());
        let old = dsp_dither::Mode::ALL.into_iter().filter(|m| !dsp_dither::design::error_filter(*m, rate).is_empty() && rate >= m.lowest_rate() && *m != dsp_dither::Mode::Rise1);
        let (best, name) = old.map(|m| (band(&mut *dsp_dither::quantiser(m, rate, 16, 1, 0).unwrap()), m.name())).min_by(|a, b| a.0.total_cmp(&b.0)).unwrap();
        println!("{rate}: {new:.1} dB, best before {best:.1} ({name})");
        assert!(new < best - 3.0, "{rate}: {new} against {best} of {name}");
    }
}

#[test]
fn a_tone_far_below_one_step_comes_through_clean() {
    // -100 dBFS is 0.33 of a 16-bit step. Averaged over a million samples the noise is out of the way.
    for rate in RATES {
        for mode in Mode::ALL {
            for beside in [0.0, 0.1] {
                // Alone, and beside loud music for which the filter moves all the time.
                let (n, f, step) = (1 << 20, 101.0 / 4096.0, 2f64.powi(-15));
                let mut r = random(8);
                let mut slow = 0.0;
                let music: Vec<f64> = (0..n)
                    .map(|i| {
                        slow += 0.2 * (r() - slow);
                        beside * slow * (TAU * i as f64 / 9000.0).sin().powi(8)
                    })
                    .collect();
                let x: Vec<f64> = music.iter().enumerate().map(|(i, m)| m + 1e-5 * (TAU * f * i as f64).sin()).collect();
                let e = noise(&mut *quantiser(mode, rate, 16, 2, 0).unwrap(), &x);
                // Noise that is no distortion leaves about sqrt(2 * density / n) at any one frequency.
                let limit = |f: f64| 5.0 * (2.0 * 1.5 * 0.25 * 10.0 / n as f64).sqrt().max((2.0 * density(&e[..1 << 16], (f - 0.004).max(0.002), f + 0.004) * 3.0 / n as f64).sqrt());
                let gain = size(&e, f) / (1e-5 / step);
                assert!(gain < 0.05, "{mode:?} {rate}: the tone is off by {gain}");
                for harmonic in [2.0, 3.0, 5.0, 7.0] {
                    let found = size(&e, f * harmonic);
                    assert!(found < limit(f * harmonic), "{mode:?} {rate}: harmonic {harmonic} of {found} steps, noise {}", limit(f * harmonic));
                }
            }
        }
    }
}

/// The noise is the same whatever the input does between two steps: mean 0, power 1/4 times the filter's.
#[test]
fn a_constant_does_not_change_the_noise() {
    for mode in Mode::ALL {
        let figures: Vec<(f64, f64)> = [0.0, 0.25, 0.5, 0.77]
            .map(|part| {
                let e = noise(&mut *quantiser(mode, 48_000, 16, 6, 0).unwrap(), &vec![part * 2f64.powi(-15); 1 << 19]);
                (e.iter().sum::<f64>() / e.len() as f64, db(e.iter().map(|e| e * e).sum::<f64>() / e.len() as f64))
            })
            .into();
        for (mean, power) in &figures {
            assert!(mean.abs() < 0.003, "{mode:?}: {figures:?}");
            assert!((power - figures[0].1).abs() < 0.05, "{mode:?}: {figures:?}");
        }
    }
}

/// Music fades out over 60 dB into silence. Where it no longer hides anything the noise must stand still.
#[test]
fn the_noise_stands_still_at_the_end_of_a_fade() {
    for rate in RATES {
        let mut r = random(12);
        let (n, mut low) = (rate as usize * 4, 0.0);
        let x: Vec<f64> = (0..n)
            .map(|i| {
                low += 0.3 * (r() - low);
                0.5 * low * 10f64.powf(-7.0 * i as f64 / n as f64)
            })
            .collect();
        let mut s = Shaper::new(Mode::Music, rate, 16, 1, 0).unwrap();
        let mut worst = 0.0f64;
        let rest = s.filter();
        let block = rate as usize / 50;
        for (i, x) in x.chunks_exact(block).enumerate() {
            s.process(x, &mut vec![0; block]);
            // From -118 dBFS on, where the music is under the threshold in every band of the ear.
            if i * block > n * 5 / 6 {
                let off = (2..64).map(|k| k as f64 * 250.0 / rate as f64).map(|f| (db(curve(&s.filter(), f)) - db(curve(&rest, f))).abs()).fold(0.0, f64::max);
                worst = worst.max(off);
            }
        }
        println!("{rate}: moves by {worst:.2} dB in the last sixth");
        assert!(worst < 1.0, "{rate}: {worst} dB");
    }
}

/// A click would be noise at 1 to 4 kHz that stands out in the few milliseconds in which the curve moves.
#[test]
fn a_moving_curve_does_not_click() {
    for rate in [44_100u32, 96_000, 192_000] {
        // Loud noise of 40 ms, silence of 40 ms, and again: the hardest change there is. The error at the changes, over many of them.
        let (part, turns) = (rate as usize / 25, 300);
        let mut r = random(21);
        let x: Vec<f64> = (0..part * turns * 2).map(|i| if i / part % 2 == 0 { 0.4 * r() } else { 0.0 }).collect();
        let e = noise(&mut *quantiser(Mode::Music, rate, 16, 5, 0).unwrap(), &x);
        let power = |from: usize| {
            let len = 512;
            let looks: Vec<f64> = (0..turns).flat_map(|t| { let at = t * 2 * part + from; e[at.min(e.len() - len)..][..len].to_vec() }).collect();
            db(density(&looks, 1000.0 / rate as f64, 4000.0 / rate as f64) / 0.25)
        };
        let steps: Vec<f64> = (0..20).map(|k| power(part * 2 * k / 20)).collect();
        let (in_sound, in_silence) = (power(part / 2), power(part + part / 2 + 256));
        println!("{rate}: in the sound {in_sound:.1} dB, in silence {in_silence:.1}, all the way {steps:.1?}");
        let most = steps.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        assert!(most < in_sound.max(in_silence) + 1.0, "{rate}: {most} dB on the way, {in_sound} and {in_silence} at its ends");
    }
}

/// The loop, once more in the plainest way: the word is input plus error plus the sum of the last 16 errors times the taps of that moment.
#[test]
fn the_words_are_the_sum_it_says() {
    for rate in RATES {
        let mut r = random(31);
        let mut s = Shaper::new(Mode::Music, rate, 20, 9, 1).unwrap();
        let mut errors: Vec<f64> = vec![0.0; ORDER];
        for i in 0..40_000 {
            let x = 0.3 * r() * (i as f64 * 0.0007).sin();
            let mut w = [0];
            s.process(&[x], &mut w);
            let (h, n) = (s.filter(), errors.len());
            let owed: f64 = (0..ORDER).map(|k| h[k] * errors[n - 1 - k]).sum();
            let error = (w[0] >> 12) as f64 - x * 524_288.0 - owed;
            assert!(error.abs() <= 1.5 + 1e-6, "{rate}: an error of {error} steps at {i}");
            errors.push(error);
        }
        let used = &errors[ORDER..];
        let power = used.iter().map(|e| e * e).sum::<f64>() / used.len() as f64;
        let next = used.windows(2).map(|e| e[0] * e[1]).sum::<f64>() / used.len() as f64;
        assert!((power - 0.25).abs() < 0.005 && next.abs() < 0.005, "{rate}: {power} and {next}, not white with 1/4");
    }
}

/// The dither of one channel says nothing about the other's.
#[test]
fn channels_have_noises_of_their_own() {
    let mut r = random(41);
    let x: Vec<f64> = (0..200_000).map(|_| 0.2 * r()).collect();
    let [a, b] = [0, 1].map(|c| noise(&mut *quantiser(Mode::Music, 44_100, 16, 1, c).unwrap(), &x));
    let product = a.iter().zip(&b).map(|(a, b)| a * b).sum::<f64>() / a.iter().map(|a| a * a).sum::<f64>();
    assert!(product.abs() < 0.03, "{product}");
}

/// A tone hides little, and little beside itself. In the gaps between the partials of a flute the noise must stay under that of flat dither, in
/// which the ear could be listening if the shaper took a tone for noise.
#[test]
fn the_gaps_between_partials_stay_quiet() {
    for rate in RATES {
        let partials = [(1200.0, -23.0), (2400.0, -43.0), (3600.0, -53.0)];
        let x: Vec<f64> = (0..rate as usize / 2).map(|i| partials.iter().map(|(hz, db)| 10f64.powf(db / 20.0) * (TAU * hz * i as f64 / rate as f64 + hz).sin()).sum()).collect();
        let mut s = Shaper::new(Mode::Music, rate, 16, 1, 0).unwrap();
        // A tone that begins from one sample to the next is a click first: it is a tone once the long look, 23 ms, holds nothing else.
        let (start, steady) = x.split_at(rate as usize / 33);
        s.process(start, &mut vec![0; start.len()]);
        for x in steady.chunks(rate as usize / 100) {
            s.process(x, &mut vec![0; x.len()]);
            for hz in [1600.0, 1800.0, 2000.0, 2800.0, 3000.0, 3200.0, 4200.0] {
                let noise = db(curve(&s.filter(), hz / rate as f64));
                assert!(noise < -5.0, "{rate}: {noise:.1} dB at {hz} Hz");
            }
        }
    }
}
