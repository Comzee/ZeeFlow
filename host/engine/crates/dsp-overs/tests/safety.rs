// SPDX-License-Identifier: MIT
//! Written before the limiter: what must hold whatever comes in, whatever the settings are and whenever it is reset.
mod common;
use common::*;
use dsp_overs::limiter::{Settings, UltrasonicLimiter};

const BROKEN: [f64; 8] = [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, f64::MAX, -f64::MAX, 1e300, 5e-324, 50.0];
const RATES: [u32; 8] = [8000, 44_100, 48_000, 88_200, 96_000, 192_000, 352_800, 768_000];

fn run(l: &mut UltrasonicLimiter, a: &mut [f64], b: &mut [f64], seed: u64) {
    let mut random = Random(seed);
    let mut at = 0;
    while at < a.len() {
        let n = random.below(701).min(a.len() - at);
        l.process(&mut [&mut a[at..at + n], &mut b[at..at + n]]);
        at += n;
    }
}

/// Noise whose level jumps about between silence and +40 dB, with broken numbers in it.
fn rough(seed: u64, len: usize) -> Vec<f64> {
    let (mut random, mut x) = (Random(seed), Vec::new());
    while x.len() < len {
        let (n, peak) = (random.below(9000), 10f64.powf(random.next() * 3.0 - 1.0));
        x.extend(random.noise(n, peak));
        x.push(BROKEN[random.below(8)]);
    }
    x.truncate(len);
    x
}

/// Tones of every pitch, clicks, squares and steps from half scale to +12 dB.
fn loud(seed: u64, len: usize, rate: f64) -> Vec<f64> {
    let (mut random, mut x) = (Random(seed), Vec::new());
    while x.len() < len {
        let (n, hz, peak) = (random.below(rate as usize / 10) + 10, 20.0 * 1000f64.powf(random.next()), 0.5 * 8f64.powf(random.next()));
        let t = tone(n, hz, rate, peak, random.next() * 6.0);
        match random.below(4) {
            0 => x.extend(t),
            1 => x.extend(t.iter().map(|t| peak * t.signum())),
            2 => x.extend(t.iter().map(|t| t.clamp(-1.0, 1.0) + 0.4 * (random.next() - 0.5))),
            _ => x.extend((0..n).map(|i| if i % 900 == 0 { peak } else { 0.0 })),
        }
    }
    x.truncate(len);
    x
}

#[test]
fn nothing_ever_passes_full_scale() {
    for (i, rate) in RATES.into_iter().enumerate() {
        for x in [rough as fn(u64, usize) -> Vec<f64>, |s, n| loud(s, n, 48_000.0)] {
            let mut l = UltrasonicLimiter::new(rate, 2, Settings::PCM);
            let (mut a, mut b) = (x(1 + i as u64, 150_000), x(50 + i as u64, 150_000));
            run(&mut l, &mut a, &mut b, 7);
            assert!(a.iter().chain(&b).all(|x| x.abs() <= 1.0), "{rate} Hz");
            assert!(l.deepest_db() > 0.0);
        }
    }
}

#[test]
fn the_first_thing_out_is_silence_and_the_first_sample_is_already_limited() {
    for rate in [0, 1, 999, 8000, 44_100, 88_200, 176_400, 705_600, 3_072_000] {
        let mut l = UltrasonicLimiter::new(rate, 1, Settings::PCM);
        let mut x = vec![50.0; l.delay() + 5000 + rate as usize / 25];
        l.process(&mut [&mut x]);
        assert!(x[..l.delay()].iter().all(|x| *x == 0.0), "{rate} Hz");
        // The pulses swing to both sides where such a step begins; after 20 ms it stands at full scale, less the 0.02 dB they want for themselves.
        assert!(x[l.delay()..].iter().all(|x| x.abs() <= 1.0), "{rate} Hz");
        let late = l.delay() + rate as usize / 50;
        assert!(x[late.min(x.len())..].iter().all(|x| (0.99..=1.0).contains(x)), "{rate} Hz");
    }
}

#[test]
fn after_a_reset_nothing_of_the_old_music_is_left() {
    for rate in [48_000, 192_000, 705_600] {
        let (mut l, mut fresh) = (UltrasonicLimiter::new(rate, 2, Settings::PCM), UltrasonicLimiter::new(rate, 2, Settings::PCM));
        // Cut off at any place, in the middle of its work.
        for seed in 1..4 {
            let n = 30_011 + 1237 * seed as usize;
            run(&mut l, &mut loud(seed, n, 48_000.0), &mut rough(seed, n), 1);
            l.reset();
        }
        let (mut a, mut b, mut c, mut d) = (loud(9, 60_000, 48_000.0), loud(8, 60_000, 48_000.0), loud(9, 60_000, 48_000.0), loud(8, 60_000, 48_000.0));
        run(&mut l, &mut a, &mut b, 2);
        run(&mut fresh, &mut c, &mut d, 3);
        assert_eq!((bits(&a), bits(&b)), (bits(&c), bits(&d)), "{rate} Hz");
    }
}

#[test]
fn below_full_scale_every_bit_passes_and_block_sizes_do_not_matter() {
    for rate in RATES {
        let mut x = Random(1).noise(100_000, 1.0);
        x.extend([1.0, -1.0, 0.0, -0.0, 5e-324, 1.0]);
        x.extend(vec![0.3; 40_000]);
        let mut l = UltrasonicLimiter::new(rate, 2, Settings::PCM);
        let (mut a, mut b) = (x.clone(), x.iter().map(|x| -x).collect::<Vec<_>>());
        run(&mut l, &mut a, &mut b, 5);
        let d = l.delay();
        assert_eq!(bits(&a[d..]), bits(&x[..x.len() - d]), "{rate} Hz");
        assert!(a[d..].iter().zip(&b[d..]).all(|(a, b)| a.to_bits() == (-b).to_bits()));
        assert_eq!((l.deepest_db(), l.events()), (0.0, 0));
        // And loud music comes out the same however it is cut.
        let whole = |seed| {
            let mut l = UltrasonicLimiter::new(rate, 2, Settings::PCM);
            let (mut a, mut b) = (loud(3, 80_000, 48_000.0), loud(4, 80_000, 48_000.0));
            if seed == 0 { l.process(&mut [&mut a, &mut b]) } else { run(&mut l, &mut a, &mut b, seed) }
            (bits(&a), bits(&b))
        };
        assert!(whole(0) == whole(1) && whole(0) == whole(2), "{rate} Hz");
    }
}

#[test]
fn a_jump_of_the_volume_leaves_nothing_standing() {
    // Far too loud, then down by 40 dB: from there on not one sample is louder than what came in.
    for rate in [48_000u32, 352_800] {
        let n = rate as usize;
        let mut x = loud(6, 2 * n, 48_000.0);
        x[n..].iter_mut().for_each(|x| *x *= 0.01);
        let mut l = UltrasonicLimiter::new(rate, 1, Settings::PCM);
        let mut y = x.clone();
        l.process(&mut [&mut y]);
        let d = l.delay();
        for i in n + n / 100..2 * n - d {
            assert!(y[i + d].abs() <= x[i].abs(), "{rate} Hz, sample {i}: {} became {}", x[i], y[i + d]);
        }
    }
}

#[test]
fn silence_stays_silence_and_a_quiet_channel_stays_as_it_is() {
    let x = loud(2, 200_000, 48_000.0);
    let alone = {
        let mut l = UltrasonicLimiter::new(192_000, 1, Settings::PCM);
        let mut y = x.clone();
        l.process(&mut [&mut y]);
        y
    };
    for loud_one in [0, 1] {
        let mut l = UltrasonicLimiter::new(192_000, 2, Settings::PCM);
        let mut y = [vec![0.0; x.len()], vec![0.0; x.len()]];
        y[loud_one] = x.clone();
        let [a, b] = &mut y;
        l.process(&mut [a, b]);
        assert_eq!(bits(&y[loud_one]), bits(&alone));
        assert!(y[1 - loud_one].iter().all(|x| *x == 0.0));
    }
    // Mono on two channels stays mono, to the bit.
    let mut l = UltrasonicLimiter::new(192_000, 2, Settings::PCM);
    let (mut a, mut b) = (x.clone(), x.clone());
    l.process(&mut [&mut a, &mut b]);
    assert!(bits(&a) == bits(&b) && bits(&a) == bits(&alone));
}

#[test]
fn it_never_turns_down_further_than_the_loudest_peak_needs() {
    let (mut all, mut further) = (0, 0);
    for rate in RATES {
        for seed in 1..60 {
            let x = loud(seed, 120_000, 48_000.0);
            let mut l = UltrasonicLimiter::new(rate, 1, Settings::PCM);
            let mut y = x.clone();
            l.process(&mut [&mut y]);
            // Below 300 kHz the peaks between the samples count as well.
            let peak = if (75_000..300_000).contains(&rate) { largest(&x).max(largest(&up_to_the_edge(&x, 4, 16))) } else { largest(&x) };
            let more_db = l.deepest_db() - 20.0 * peak.log10();
            // Signals like these run it out of work. Pulses that are on their way out when a step of 12 dB comes in may then add to its peak.
            assert!(more_db <= 3.0, "{rate} Hz, seed {seed}: {more_db} dB too deep");
            (all, further) = (all + 1, further + (more_db > 0.5) as usize);
        }
    }
    assert!(100 * further <= 2 * all, "{further} of {all}");
}

#[test]
fn channels_that_do_not_fit_are_silent_not_loud() {
    let mut l = UltrasonicLimiter::new(48_000, 2, Settings::PCM);
    let (mut a, mut b, mut c) = (vec![9.0; 3000], vec![9.0; 2500], vec![9.0; 3000]);
    l.process(&mut [&mut a, &mut b, &mut c]);
    assert!(a.iter().chain(&b).chain(&c).all(|x| x.abs() <= 1.0));
    assert!(a[2500..].iter().chain(&c).all(|x| *x == 0.0));
    // One channel left out for a while: what it had does not come back later.
    let (mut a, mut b) = (vec![0.5; 5000], vec![0.0; 5000]);
    l.reset();
    l.process(&mut [&mut a.clone(), &mut vec![0.7; 5000]]);
    l.process(&mut [&mut a.clone()]);
    l.process(&mut [&mut a, &mut b]);
    assert!(b.iter().all(|x| *x == 0.0));
}

#[test]
fn senseless_settings_never_make_it_louder() {
    let odd = [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -1.0, 0.0, 1e-310, 0.5, 2.0, 1e9];
    for rate in [8000, 192_000] {
        for a in odd {
            for s in [
                Settings { ceiling: a, ..Settings::PCM }, Settings { most_ultrasound_db: a, ..Settings::PCM }, Settings { hold_ms: (a, 5.0), ..Settings::PCM },
                Settings { hold_ms: (5.0, a), ..Settings::PCM }, Settings { lookahead_ms: a, ..Settings::PCM }, Settings { work: a, ..Settings::PCM },
            ] {
                let allowed = if s.ceiling.is_finite() && s.ceiling > 0.0 { s.ceiling } else { 0.0 };
                let mut l = UltrasonicLimiter::new(rate, 2, s);
                let (mut x, mut y) = (rough(8, 9000), loud(8, 9000, 48_000.0));
                l.process(&mut [&mut x, &mut y]);
                assert!(x.iter().chain(&y).all(|y| y.abs() <= allowed), "{s:?}");
            }
        }
    }
}

#[test]
fn a_peak_at_the_very_start_sends_nothing_ahead_of_it() {
    for rate in RATES {
        let mut l = UltrasonicLimiter::new(rate, 1, Settings::PCM);
        for _ in 0..2 {
            let mut x: Vec<f64> = (0..l.delay() + 3000).map(|i| 1.4 * (-((i as f64 - 3.0) / 2.0).powi(2)).exp()).collect();
            l.process(&mut [&mut x]);
            assert!(x[..l.delay()].iter().all(|x| *x == 0.0) && largest(&x) > 0.9, "{rate} Hz");
            l.reset();
        }
    }
}

/// Not music but a fault: silence takes its place before anything looks at it. So the sound is the one that silence there gives, to the bit.
#[test]
fn absurdly_loud_samples_are_silence_and_leave_no_trace() {
    for rate in [44_100u32, 88_200, 352_800] {
        let ms = rate as usize / 1000;
        // 100 ms of overload, then music that fits, both with a fault in it: 50 ms of a square of about 1 kHz, or a single sample.
        let music: Vec<f64> = tone(500 * ms, 440.0, rate as f64, 0.5, 0.0).iter().enumerate().map(|(i, x)| if i < 100 * ms { 4.0 * x } else { *x }).collect();
        for (from, len) in [(50 * ms, 50 * ms), (110 * ms, 50 * ms), (110 * ms, 1)] {
            for broken in [1e300, -f64::MAX, 65.0] {
                let (mut faulty, mut silent) = (music.clone(), music.clone());
                for i in 0..len { faulty[from + i] = if i / (ms / 2) % 2 == 0 { broken } else { -broken }; }
                silent[from..from + len].fill(0.0);
                for x in [&mut faulty, &mut silent] { UltrasonicLimiter::new(rate, 1, Settings::PCM).process(&mut [x]); }
                assert!(bits(&faulty) == bits(&silent), "{broken} for {len} samples at {rate} Hz");
            }
        }
    }
}

#[test]
fn the_largest_numbers_there_are_never_become_no_number() {
    // The largest that are let in, and larger ones. What is no number passes every comparison with a limit.
    for (seed, rate) in [44_100, 75_006, 88_200, 110_912, 158_923, 352_800, 705_600].into_iter().enumerate() {
        let mut random = Random(seed as u64 + 3);
        for ceiling in [1e-300, 0.03, 0.4, 1.0, 1e9] {
            for _ in 0..12 {
                let mut x = vec![0.0; 6000];
                for _ in 0..1 + random.below(4) {
                    let at = random.below(5000);
                    let n = 1 + random.below(40);
                    for (i, x) in x[at..at + n].iter_mut().enumerate() { *x = [64.0, -64.0, f64::MAX, 0.0][(random.below(2) + i * random.below(3)) % 4]; }
                }
                let mut l = UltrasonicLimiter::new(rate, 1, Settings { ceiling, ..Settings::PCM });
                l.process(&mut [&mut x]);
                assert!(x.iter().all(|x| x.abs() <= ceiling), "{rate} Hz, ceiling {ceiling}: {:?}", x.iter().find(|x| x.is_nan()));
            }
        }
    }
}
