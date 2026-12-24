// SPDX-License-Identifier: MIT
mod common;
use common::*;
use dsp_api::Process;
use dsp_level::limiter::*;
use dsp_level::units::*;

const PCM: LimiterSettings = LimiterSettings::PCM;

fn run(rate: u32, settings: LimiterSettings, x: &[f64]) -> (Vec<f64>, Limiter) {
    let mut l = Limiter::new(rate, settings);
    let mut y = x.to_vec();
    y.extend(vec![0.0; l.delay()]);
    l.process(&mut y);
    (y.split_off(l.delay()), l)
}

#[test]
fn below_the_threshold_nothing_changes_but_the_time() {
    let mut x = Random(1).noise(200_000, 1.0);
    x.extend([1.0, -1.0, 0.0, -0.0, 5e-324, 1.0]);
    for rate in [44_100, 96_000, 705_600, 2_822_400] {
        let (y, l) = run(rate, PCM, &x);
        assert_eq!(bits(&y), bits(&x));
        assert_eq!((l.events(), l.deepest_db(), l.active()), (0, 0.0, false));
    }
}

#[test]
fn nothing_ever_passes_the_ceiling() {
    let mut random = Random(2);
    for (i, rate) in [44_100, 88_200, 192_000, 705_600, 1_536_000, 2_822_400].into_iter().enumerate() {
        for settings in [PCM, PCM.scaled(0.37), LimiterSettings::MODULATOR_WITH_PEAKS, LimiterSettings { lookahead_ms: 0.0, hold_ms: (0.0, 0.0), ..PCM }] {
            // Noise whose level jumps about, spikes, monsters and broken numbers.
            let mut x = vec![];
            while x.len() < 150_000 {
                let (len, peak) = (random.below(9000), db_to_gain(random.next() * 80.0 - 40.0));
                x.extend(random.noise(len, peak));
                x.push([f64::NAN, f64::INFINITY, -1e300, 50.0, f64::MAX][random.below(5)]);
            }
            let (y, l) = run(rate, settings, &x);
            assert!(y.iter().all(|y| y.abs() <= settings.ceiling), "rate {rate}, case {i}");
            assert!(l.events() > 0);
        }
    }
}

#[test]
fn a_steady_tone_gets_a_constant_gain() {
    // The published test: a tone at a quarter of the source rate, peak +3.01 dBFS, at 705.6 kHz.
    let rate = 705_600.0;
    let x = tone(1_400_000, 11_025.0, rate, 2f64.sqrt(), std::f64::consts::FRAC_PI_4);
    let (y, l) = run(705_600, PCM, &x);
    assert!((l.deepest_db() - 3.0103).abs() < 1e-4, "{}", l.deepest_db());
    assert!((largest(&y) - 1.0).abs() < 1e-12);
    for (hz, limit_db) in [(11_025.0, -300.0), (997.0, -300.0), (31.0, -300.0), (19_997.0, -300.0)] {
        let x = tone(1_400_000, hz, rate, 1.7, 0.3);
        let (y, _) = run(705_600, PCM, &x);
        let (x, y) = (&x[400_000..1_350_000], &y[400_000..1_350_000]);
        // The sums are too coarse for one pass over a million samples; the second pass finds what the first left.
        let fit = |y: &[f64]| x.iter().zip(y).map(|(x, y)| x * y).sum::<f64>() / x.iter().map(|x| x * x).sum::<f64>();
        let gain = fit(y);
        let rest: Vec<f64> = x.iter().zip(y).map(|(x, y)| y - gain * x).collect();
        let more = fit(&rest);
        let error = rest.iter().zip(x).map(|(r, x)| (r - more * x).powi(2)).sum::<f64>() / y.iter().map(|y| y * y).sum::<f64>();
        let gains: Vec<f64> = x.iter().zip(y).filter(|(x, _)| x.abs() > 0.5).map(|(x, y)| y / x).collect();
        let spread = gains.iter().fold(0.0, |a: f64, g| a.max((g / gains[0] - 1.0).abs()));
        assert!(spread < 1e-15, "{hz} Hz: gain moves by {spread:e}");
        println!("{hz} Hz: gain {:.4} dB, everything else {:.1} dB", gain_to_db(gain), 10.0 * error.log10());
        assert!(10.0 * error.log10() < limit_db);
    }
}

#[test]
fn it_recovers_quickly_from_one_peak_and_slowly_from_many() {
    let rate = 176_400;
    let quiet = tone(rate * 12, 440.0, rate as f64, 0.5, 0.0);
    let back_after = |peaks: &[usize]| {
        let mut x = quiet.clone();
        for &p in peaks { x[p] = 2.0; }
        let (y, _) = run(rate as u32, PCM, &x);
        let last = *peaks.last().unwrap();
        assert!(y[last] <= 1.0 && y[last] > 0.99);
        (last..x.len()).rfind(|&i| y[i] != x[i]).unwrap() - last
    };
    let one = back_after(&[rate]) as f64 / rate as f64;
    let many = back_after(&(0..40).map(|i| rate + i * rate / 20).collect::<Vec<_>>()) as f64 / rate as f64;
    println!("back to the exact input after {one:.3} s (one peak), {many:.3} s (two seconds of peaks)");
    assert!(one < 0.4 && many > 2.0 && many < 12.0);
}

#[test]
fn the_counter_counts_events() {
    let rate = 88_200usize;
    let mut x = vec![0.1; 2 * rate];
    for start in [10_000, 50_000, 120_000] { x[start..start + 500].fill(1.2); }
    let (_, mut l) = run(rate as u32, PCM, &x);
    assert_eq!(l.events(), 3);
    assert!((l.deepest_db() - gain_to_db(1.2)).abs() < 1e-9);
    l.reset();
    assert_eq!(l.events(), 3);
    l.clear_counters();
    assert_eq!((l.events(), l.deepest_db()), (0, 0.0));
}

fn hot(seed: u64, len: usize) -> Vec<f64> {
    let mut r = Random(seed);
    let tone = tone(len, 300.0, 192_000.0, 1.1, seed as f64);
    r.noise(len, 0.4).iter().zip(tone).map(|(n, t)| n + t).collect()
}

#[test]
fn block_sizes_do_not_matter_and_reset_is_a_fresh_start() {
    let x = hot(1, 300_000);
    let mut l = Limiter::new(192_000, PCM);
    let mut whole = x.clone();
    l.process(&mut whole);
    for seed in 1..4 {
        l.reset();
        let mut y = x.clone();
        in_random_blocks(&mut y, seed, |b| l.process(b));
        assert_eq!(bits(&y), bits(&whole));
    }
}

#[test]
fn linked_channels_share_one_gain() {
    let (a, b) = (hot(3, 200_000), Random(9).noise(200_000, 0.3));
    let mut l = LinkedLimiter::new(192_000, 2, PCM);
    let (mut left, mut right) = (a.clone(), b.clone());
    l.process(&mut [&mut left, &mut right]);
    let (alone, _) = run(192_000, PCM, &a);
    let d = l.delay();
    assert_eq!(bits(&left[d..]), bits(&alone[..a.len() - d]));
    for i in (0..a.len() - d).filter(|&i| a[i].abs() > 0.1 && b[i].abs() > 0.1) {
        assert!((left[i + d] / a[i] - right[i + d] / b[i]).abs() < 1e-14);
    }
}

#[test]
fn a_silent_channel_and_mono_are_the_limiter_for_one_channel() {
    let a = hot(5, 200_000);
    let (alone, _) = run(192_000, PCM, &a);
    // Silent on either side: the loud one is as if alone, the other stays exactly 0.
    for loud in [0, 1] {
        let mut l = LinkedLimiter::new(192_000, 2, PCM);
        let mut x = [vec![0.0; a.len()], vec![0.0; a.len()]];
        x[loud] = a.clone();
        let [left, right] = &mut x;
        l.process(&mut [left, right]);
        assert_eq!(bits(&x[loud][l.delay()..]), bits(&alone[..a.len() - l.delay()]));
        assert!(x[1 - loud].iter().all(|x| *x == 0.0));
    }
    // The same music on both sides stays the same, and one channel alone works too.
    let (mut left, mut right, mut mono) = (a.clone(), a.clone(), a.clone());
    LinkedLimiter::new(192_000, 2, PCM).process(&mut [&mut left, &mut right]);
    let mut one = LinkedLimiter::new(192_000, 1, PCM);
    one.process(&mut [&mut mono]);
    assert_eq!(bits(&left), bits(&right));
    assert_eq!(bits(&left), bits(&mono));
    assert_eq!(bits(&mono[one.delay()..]), bits(&alone[..a.len() - one.delay()]));
}

#[test]
fn modulator_guard_holds_half_modulation_and_lets_only_short_peaks_to_the_sacd_limit() {
    let rate = 176_400;
    let steady = tone(rate * 2, 1000.0, rate as f64, 1.4, 0.0);
    let (y, _) = run(rate as u32, LimiterSettings::MODULATOR, &steady);
    assert!(largest(&y) <= 1.0);
    let (y, _) = run(rate as u32, LimiterSettings::MODULATOR_WITH_PEAKS, &steady);
    assert!(largest(&y[..rate / 100]) > 1.1, "a short peak passes");
    assert!(largest(&y[rate / 2..rate]) < 1.0 + 1e-6, "a lasting one does not: {}", largest(&y[rate / 2..rate]));
    assert!(largest(&y) <= 20.0 / 14.0);
}
