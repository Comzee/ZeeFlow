// SPDX-License-Identifier: MIT
//! The quick limiter, and the check of the SACD rule.
use dsp_api::Process;
use dsp_level::knee::*;
use dsp_level::sacd::DsdWindows;

fn process(c: &mut KneeLimiter, x: &[f64], n: usize) -> Vec<f64> {
    let mut y = x.to_vec();
    y.resize(x.len()+c.delay(), 0.);
    for chunk in y.chunks_mut(n) {
        c.process(&mut []);
        c.process(chunk);
    }
    assert!(y[..c.delay()].iter().all(|&x| x == 0.));
    y.split_off(c.delay())
}

#[test]
fn transparency_and_latency_over_rates() {
    for hz in [44_100, 48_000, 88_200, 192_000, 705_600, 1_536_000, 2_822_400,
               3_072_000, 22_579_200, 49_152_000, 90_316_800, 98_304_000] {
        let mut c = KneeLimiter::new(hz, Hold::Short);
        let x = [1., -1., 0.123, -0., 0., -f64::MIN_POSITIVE, f64::from_bits(1)];
        assert_eq!(c.delay(), 5*((hz as usize+500)/1000));
        let y = process(&mut c, &x, 257);
        assert!(x.iter().zip(y).all(|(a,b)| a.to_bits() == b.to_bits()));
        assert_eq!(c.meter().events, 0);
        c.reset();
        let y = process(&mut c, &[f64::MAX, -f64::MAX, 0., -1.1], 283);
        assert!(y.iter().all(|v| v.abs() <= 1.));
        assert!(y[0] > 0.999 && y[1] < -0.999);
        assert_eq!(c.meter().events, 2);
    }
}

/// The gain of every step straight from the words of the module, with none of its rings and counters.
fn slowly(x: &[f64], hop: usize, hold: Hold) -> Vec<f64> {
    let steps = x.len() / hop;
    let peak = |i: usize| x.get(i * hop..(i + 1) * hop).map_or(0., |s| s.iter().fold(0f64, |m, v| m.max(v.abs())));
    // the limiter's clock starts one step before the sound
    let need: Vec<f64> = std::iter::once(1.).chain((0..steps + 3).map(|i| {
        let (p, w) = (peak(i), (peak(i + 1) - 1.).clamp(0., 0.125));
        1. / (p.max(1.) + if w > 0. { (w - (p - 1.).abs()).max(0.).powi(2) / (4. * w) } else { 0. })
    })).collect();
    let block: Vec<f64> = need.chunks(100).map(|b| b.iter().copied().fold(1., f64::min)).collect();
    let (mut gain, mut from, mut since) = (vec![], 1., 0usize);
    for i in 0..need.len() {
        let mut low = need[i.saturating_sub(40)..=i].iter().copied().fold(1., f64::min);
        if matches!(hold, Hold::Long) {
            let b = i / 100;
            low = need[b * 100..=i].iter().chain(&block[b.saturating_sub(41)..b]).copied().fold(low, f64::min);
        }
        if matches!(hold, Hold::Always) { low = need[..=i].iter().copied().fold(low, f64::min); }
        since += 1;
        let t = (since as f64 / 160.).min(1.);
        let back = from + (1. - from) * t * t * (3. - 2. * t);
        if low <= back { (from, since) = (low, 0); }
        gain.push(low.min(back));
    }
    gain
}

#[test]
fn every_gain_is_what_the_words_say() {
    // 14 s at 8 kHz: single peaks, spells of peaks that come back, and rests between
    let hop = 8;
    let mut seed = 1u64;
    let mut random = || { seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); (seed >> 33) as f64 / (1u64 << 31) as f64 };
    let mut x = vec![0.5; 14_000 * hop];
    for spell in 0..28 {
        for _ in 0..[0, 1, 2, 5, 12][(random() * 5.) as usize] {
            x[((spell as f64 + random()) * 500. * hop as f64) as usize] = 0.9 + 1.6 * random();
        }
    }
    let all = [Hold::Short, Hold::Long, Hold::Always];
    let gains = all.map(|hold| slowly(&x, hop, hold));
    assert!(gains[0].iter().zip(&gains[1]).filter(|(a, b)| *b < &(*a - 0.05)).count() > 1000, "the long hold keeps more");
    for (hold, gain) in all.into_iter().zip(gains) {
        let y = process(&mut KneeLimiter::new(8_000, hold), &x, 73);
        for (n, (x, y)) in x.iter().zip(&y).enumerate() {
            let (i, u) = (n / hop, (n % hop) as f64 / hop as f64);
            let at = |k: usize| gain[1 + i + k];
            let g = ((1. - u).powi(3) * at(0) + (3. * u.powi(3) - 6. * u * u + 4.) * at(1) + (3. * u * (1. + u - u * u) + 1.) * at(2) + u.powi(3) * at(3)) / 6.;
            assert!((y - x * g).abs() < 1e-13 || y.abs() == 1., "{hold:?} sample {n}: {y} {}", x * g);
        }
    }
}

#[test]
fn quadratic_knee_overlap_and_release() {
    let mut x = vec![0.5;365*48];
    for (j, v) in [(10,0.96875), (11,-1.5), (103,1.25), (150,-1.125)] {
        x[j*48+3] = v;
    }
    let mut c = KneeLimiter::new(48_000, Hold::Short);
    let y = process(&mut c, &x, 73);
    for (k, expected) in [
        (359,0.4998416262004492), (401,0.49544708579057173), (432,0.4664640648325869),
        (483,0.687881035295268), (531,-1.), (2509,0.33343942247423125),
        (4887,0.3744485796888669), (4947,0.9404243095219136),
    ] {
        assert!((y[k]-expected).abs() < 1e-15, "sample {k}");
    }
    let end = (103 + 40 + 160) * 48; // the last peak lies under the way back from the one before
    assert!(y[end-1] < 0.5);
    assert!(y[end..] == x[end..]);
    assert_eq!(c.meter().events, 3);
    assert_eq!(c.meter().overs, 3);
}

#[test]
fn offsets_and_release_at_the_last_sample() {
    for k in 0..48 {
        let mut x = vec![0.5; 48*210];
        x[k+240] = 2.;
        let mut c = KneeLimiter::new(48_000, Hold::Short);
        let y = process(&mut c, &x, 13);
        assert_eq!(y[k+240], 1.);
        assert_eq!(y[0], 0.5);
        assert_eq!(y.last(), Some(&0.5));
        assert!(y[48..240].windows(2).all(|w| w[0] >= w[1]));
        assert!(y[288..].windows(2).all(|w| w[0] <= w[1]));
    }
    let mut c = KneeLimiter::new(48_000, Hold::Short);
    let x = [0., 1.5, -2., 1., 1.0000000000000002, -0.8, -1.1];
    let y = process(&mut c, &x, 1);
    assert_eq!(c.meter(), Meter { events: 3, overs: 4, peak: 2. });
    assert_eq!(y.last(), Some(&-0.55));
}

#[test]
fn overloads_and_faults_split_exactly() {
    let mut x = vec![0.125; 83_317];
    for (i, v) in x.iter_mut().enumerate() {
        if i % 10000 < 1703 {
            *v = ((i*271 % 777) as f64 - 388.)/99.;
        }
    }
    x[106..113].copy_from_slice(&[f64::NAN, f64::NEG_INFINITY, f64::MAX, -f64::MAX, 0., f64::INFINITY, 1e5]);
    let mut c = KneeLimiter::new(44_100, Hold::Short);
    let expected = process(&mut c, &x, usize::MAX);
    let meter = c.meter();
    assert!(expected.iter().all(|v| v.abs() <= 1.));
    assert_eq!(&expected[106..108], &[0.,0.]);
    for n in [1, 2, 37, 44, 51, 673, 4096] {
        c.process(&mut [2.;127]);
        c.reset();
        assert_eq!(c.meter(), Meter::default());
        let y = process(&mut c, &x, n);
        assert_eq!(c.meter(), meter);
        assert!(expected.iter().zip(y).all(|(a,b)| a.to_bits() == b.to_bits()));
    }
}

#[test]
fn steady_intersample_tone_and_late_impulse() {
    let hz = 705_600;
    let cycle: Vec<_> = (0..64).map(|i| ((i as f64-8.)*std::f64::consts::TAU/64.).cos()).collect();
    let mut x: Vec<_> = (0..hz).map(|i| cycle[i%64]*std::f64::consts::SQRT_2).collect();
    for (v, source) in x.iter_mut().step_by(16).zip([1., 1., -1., -1.].into_iter().cycle()) {
        *v = source;
    }
    x.resize(5*hz, 0.);
    x.push(0.5);
    x.resize(6*hz, 0.);
    x.push(0.5);
    let mut c = KneeLimiter::new(hz as u32, Hold::Long);
    let y = process(&mut c, &x, 1021);
    let power = y[..hz].iter().enumerate().map(|(i,x)| (x-cycle[i%64]).powi(2)).sum::<f64>();
    assert!(power / (hz as f64 * 0.5) < 10_f64.powf(-194.3 / 10.));
    assert_eq!(y[8], 1.);
    assert_eq!(y[5*hz], 0.5/std::f64::consts::SQRT_2);
    assert_eq!(y[6*hz], 0.5);
}

#[test]
fn a_kept_reduction_only_ever_grows_and_ends_with_a_reset() {
    let hz = 48_000;
    let mut c = KneeLimiter::new(hz, Hold::Always);
    let mut x = vec![0.25; 60 * hz as usize];
    (x[4_800], x[96_000]) = (1.25, 2.);
    let y = process(&mut c, &x, 997);
    assert!(y[..4_000].iter().all(|v| *v == 0.25));
    assert!(y.windows(2).enumerate().all(|(i, w)| w[1] <= w[0] || [4_799, 4_800, 95_999, 96_000].contains(&i)), "it never comes back up");
    assert_eq!((y[50_000], y[97_000], *y.last().unwrap()), (0.2, 0.125, 0.125));
    c.reset();
    assert_eq!(process(&mut c, &[0.25; 500], 97), [0.25; 500]);
}

#[test]
fn a_bass_tone_does_not_move_the_gain() {
    // the crests of 31 Hz fall on the samples a little differently each time
    let hz = 705_600;
    let x: Vec<_> = (0..hz).map(|i| 2.*(i as f64*31.*std::f64::consts::TAU/hz as f64).sin()).collect();
    for hold in [Hold::Short, Hold::Long, Hold::Always] {
        let y = process(&mut KneeLimiter::new(hz as u32, hold), &x, 4096);
        let off = (hz/4..hz*3/4).map(|i| (y[i]-x[i]/2.).abs()).fold(0., f64::max);
        assert!(off < 1e-8, "{hold:?}: {off:e}");
    }
}

#[test]
fn the_sacd_rule_counts_ones_in_28_bits() {
    let mut audit = DsdWindows::default();
    audit.observe(&[0xff; 3]);
    assert_eq!(audit.violations, 0);
    audit.observe(&[0xf0]);
    assert_eq!(audit.violations, 4);
    assert_eq!(audit.peak_sum, 28);
    audit.reset();
    audit.observe(&[0; 4]);
    assert_eq!(audit.violations, 5);
    audit.reset();
    audit.observe(&[0xff,0xff,0xff,0x00]);
    assert_eq!(audit.peak_sum, 20);
    assert_eq!(audit.violations, 0);
}

#[test]
fn four_knots_protect_a_peak_during_release() {
    let mut x = vec![0.5; 365*48];
    x[10*48] = 2.;
    let peak = 169./128.;
    x[131*48+11] = peak;
    let mut c = KneeLimiter::new(48_000, Hold::Short);
    let y = process(&mut c, &x, 19);
    // All samples of this hop must respect the peak's constraint, including
    // the quiet neighbours that would pass a sample-level hard clip.
    assert!(y[131*48..132*48].iter().zip(&x[131*48..132*48])
            .all(|(a,b)| *a <= *b/peak));
    assert_eq!(y[132*48], 0.5/peak);
    assert_eq!(y[331*48], 0.5);
}
