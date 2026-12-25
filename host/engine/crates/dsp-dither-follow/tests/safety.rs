// SPDX-License-Identifier: MIT
//! Written before the shaper: nothing that comes in makes it loud, and nothing it does depends on how the music is cut into blocks.

use dsp_api::Quantiser;
use dsp_dither_follow::{MOST_SUM, Mode, ORDER, RATES, Shaper, quantiser};

fn random(seed: u64) -> impl FnMut() -> f64 {
    let mut s = seed;
    move || {
        s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (s >> 32) as f64 / 4_294_967_296.0 * 2.0 - 1.0
    }
}

fn run(q: &mut dyn Quantiser, x: &[f64]) -> Vec<i32> {
    let mut words = vec![0; x.len()];
    q.process(x, &mut words);
    words
}

/// What the shaper takes a sample for.
fn meant(x: f64) -> f64 {
    if x.abs() <= 2.0 { x.clamp(-1.0, 1.0) } else { 0.0 }
}

/// Loud, soft, broken, and switching between them at every kind of moment.
fn hostile(n: usize, seed: u64) -> Vec<f64> {
    let mut r = random(seed);
    let bad = [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 1e300, -1e300, f64::MIN_POSITIVE, 5e-324, -0.0, 1.0, -1.0];
    let (mut left, mut kind, mut f, mut gain) = (0, 0, 0.0, 1.0);
    (0..n)
        .map(|i| {
            if left == 0 {
                left = ((r() + 1.0) * 900.0) as usize + 1;
                kind = ((r() + 1.0) * 4.0) as usize;
                f = (r() + 1.0) * 0.25;
                gain = 10f64.powf((r() - 1.0) * 3.0);
            }
            left -= 1;
            match kind {
                0 => 0.0,
                1 => gain * r(),
                2 => gain * (std::f64::consts::TAU * f * i as f64).sin(),
                3 => bad[((r() + 1.0) * 5.0) as usize % 10],
                4 => (std::f64::consts::TAU * f * i as f64).sin().signum(),
                5 => r() * 1e-310,
                6 => 3.0 * r(),
                _ => if i % 97 == 0 { 1.0 } else { 0.0 },
            }
        })
        .collect()
}

#[test]
fn no_input_makes_it_loud() {
    for mode in Mode::ALL {
        for rate in RATES {
            for bits in [16, 18, 20, 24] {
                let step = 2f64.powi(1 - bits);
                let x = hostile(120_000, rate as u64 + bits as u64);
                let words = run(&mut *quantiser(mode, rate, bits as u32, 3, 0).unwrap(), &x);
                // Triangular dither and rounding: 1.5 steps, times the largest sum of the filter; and up to 16.5 where lost steps are given back.
                let most = step * (1.5 * MOST_SUM).max(16.5);
                for (i, (x, w)) in x.iter().zip(&words).enumerate() {
                    let y = *w as f64 / 2f64.powi(31);
                    assert!((-1.0..1.0).contains(&y));
                    assert!((y - meant(*x)).abs() <= most + step, "{mode:?} {rate} {bits}: {x} came out as {y} at {i}");
                    assert_eq!(*w & ((1i64 << (32 - bits)) - 1) as i32, 0, "more than {bits} bits");
                }
            }
        }
    }
}

/// The proof of the bound: noise in all is held to `most` times that of white noise, so sum |h| <= sqrt((ORDER + 1) * most).
#[test]
fn the_filter_is_bounded_at_every_sample() {
    for rate in RATES {
        let mut s = Shaper::new(Mode::Music, rate, 16, 1, 0).unwrap();
        for x in hostile(60_000, 5) {
            s.process(&[x], &mut [0]);
            let h = s.filter();
            assert!(h.iter().all(|h| h.is_finite()));
            assert!(1.0 + h.iter().map(|h| h.abs()).sum::<f64>() <= MOST_SUM);
            assert!(1.0 + h.iter().map(|h| h * h).sum::<f64>() <= MOST_SUM * MOST_SUM / (ORDER + 1) as f64);
        }
    }
}

#[test]
fn broken_samples_leave_nothing_behind() {
    // After a burst of them and as much silence as it looks back, it stands where it would without them.
    for rate in RATES {
        let class = rate.div_ceil(48_000) as usize;
        let mut hurt = Shaper::new(Mode::Music, rate, 16, 1, 0).unwrap();
        let mut x = hostile(4096, 9);
        x.extend(vec![0.0; 1024 * class + 2 * 128 * class + 4096]);
        x.truncate(x.len() / (128 * class) * (128 * class));
        run(&mut hurt, &x);
        assert_eq!(hurt.filter(), Shaper::new(Mode::Music, rate, 16, 1, 0).unwrap().filter(), "{rate}");
    }
}

/// Damaged samples are silence to the listener too: nothing about them moves the filter.
#[test]
fn what_cannot_be_music_is_silence_word_for_word() {
    for mode in Mode::ALL {
        for rate in RATES {
            let mut bad = hostile(30_000, 21);
            bad.iter_mut().enumerate().filter(|(i, _)| i % 701 == 0).for_each(|(i, x)| *x = [f64::NAN, f64::INFINITY, -1e300, 2.1][i / 701 % 4]);
            let clean: Vec<f64> = bad.iter().map(|x| meant(*x)).collect();
            let words = |x: &[f64]| run(&mut *quantiser(mode, rate, 16, 3, 0).unwrap(), x);
            assert!(words(&bad) == words(&clean), "{mode:?} {rate}");
        }
    }
}

#[test]
fn blocks_change_nothing_and_reset_is_a_new_start() {
    for mode in Mode::ALL {
        for rate in RATES {
            let x = hostile(30_000, 77);
            let mut q = quantiser(mode, rate, 18, 5, 1).unwrap();
            let whole = run(&mut *q, &x);
            q.reset();
            let mut r = random(rate as u64);
            let (mut parts, mut at) = (Vec::new(), 0);
            while at < x.len() {
                let n = (((r() + 1.0) * 0.5).powi(4) * 5000.0) as usize; // 0 to 5000, most of them short
                let to = (at + n).min(x.len());
                parts.extend(run(&mut *q, &x[at..to]));
                at = to;
            }
            assert_eq!(whole, parts, "{mode:?} {rate}");
        }
    }
}

/// A curve made for loud music must not stand when the volume jumps, or when the music stops.
#[test]
fn it_falls_back_at_once_when_the_level_does() {
    for rate in RATES {
        let mut r = random(3);
        let loud: Vec<f64> = (0..rate as usize / 2).map(|_| 0.5 * r()).collect();
        for after in [0.0, 1e-5] {
            let mut s = Shaper::new(Mode::Music, rate, 16, 1, 0).unwrap();
            let rest = s.filter();
            run(&mut s, &loud);
            // The farthest the noise is from its curve in silence, 1 to 16 kHz, dB.
            let density = |h: &[f64; ORDER], hz: f64| {
                let w = std::f64::consts::TAU * hz / rate as f64;
                let (re, im) = h.iter().enumerate().fold((1.0, 0.0), |(re, im), (i, h)| (re + h * (w * (i + 1) as f64).cos(), im - h * (w * (i + 1) as f64).sin()));
                10.0 * f64::log10(re * re + im * im)
            };
            let far = |s: &Shaper| (4..64).map(|k| k as f64 * 250.0).map(|hz| (density(&s.filter(), hz) - density(&rest, hz)).abs()).fold(0.0, f64::max);
            let followed = far(&s);
            assert!(followed > 6.0, "{rate}: it did not follow, {followed} dB");
            // The short window, one hop until it is looked at and one of gliding: under 12 ms.
            let quiet: Vec<f64> = (0..rate as usize * 12 / 1000).map(|_| after * r()).collect();
            run(&mut s, &quiet);
            println!("{rate}: {followed:.1} dB from rest in the noise, {:.2} dB 12 ms after it fell to {after}", far(&s));
            assert!(far(&s) < 0.5, "{rate}: {} dB from rest 12 ms after the jump to {after}", far(&s));
        }
    }
}
