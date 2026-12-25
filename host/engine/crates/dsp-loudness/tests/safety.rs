// SPDX-License-Identifier: MIT
//! Whatever the volume does, nothing is louder than full scale at the ceiling.
mod common;
use common::{Rng, level};
use dsp_api::{Level, VolumeStage};
use dsp_loudness::{Curve, Stage};

const RATES: [u32; 5] = [32_000, 44_100, 96_000, 192_000, 705_600];

fn db(gain: f64) -> f64 {
    20.0 * gain.log10()
}
fn allowed(l: Level) -> f64 {
    10f64.powf(l.volume_db.max(l.ceiling_db.max(l.volume_db)) / 20.0)
}
/// Any level a program could ask for, sensible or not.
fn any_level(r: &mut Rng, ceiling_db: f64) -> Level {
    let volume_db = match r.below(12) {
        0 => f64::NEG_INFINITY,
        1 => ceiling_db,
        2 => ceiling_db - 200.0 * r.unit(),
        _ => ceiling_db - 60.0 * r.unit(),
    };
    let reference_db = match r.below(8) {
        0 => None,
        1 => Some(1e300),
        2 => Some(ceiling_db + 40.0 * r.unit()),
        _ => Some(ceiling_db - 40.0 * r.unit()),
    };
    Level { volume_db, reference_db, ceiling_db }
}

/// The figures that the proof stands on: against the stage's own answer to a click, and for the upper way against its filters written out once more.
#[test]
fn the_absolute_sums_are_those_of_the_filters() {
    for rate in (32_000..=384_000).step_by(3_100).chain(RATES).chain([768_000, 1_536_000, 12_288_000]) {
        let c = Curve::new(rate);
        let [_, low, high] = c.absolute_sums();
        let l = level(-40.0, -10.0, 0.0);
        let g = c.gains(l);
        let mut s = Stage::new(rate);
        s.jump(l);
        // The upper filter is over after 40 / (2 pi 8000) s, the low one after 40 / (2 pi 30).
        let n = (rate as f64 * 0.25) as usize;
        let mut y = vec![0.0; n];
        y[0] = 1.0;
        s.process(&mut y);
        let total: f64 = y.iter().map(|x| x.abs()).sum();
        let most = g[0] + g[1] * low + g[2] * high;
        // Where the two ways have unlike signs the whole is less than its parts, by twice what the low filter has while the upper one is negative.
        assert!(total <= most * (1.0 + 1e-12), "{rate}: {total} over {most}");
        assert!(total > 0.9 * most, "{rate}: {total}, told {most}");
        // The upper way by itself, from its two filters written out once more.
        let hz = 8000.0;
        let w = std::f64::consts::TAU * hz / rate as f64;
        let p = (-w * (1.0 + 0.059 * w * w)).exp();
        let b1 = (1.0 - p) * (0.5 - 0.105 * w + 0.008 * w * w).clamp(0.0, 0.5);
        let (mut a, mut b, mut sum) = ((0.0, 0.0), (0.0, 0.0), 0.0);
        for i in 0..(60.0 / w) as usize + 10 {
            let pass = |x: f64, m: &mut (f64, f64)| {
                let y = (1.0 - p - b1) * x + b1 * m.0 + p * m.1;
                *m = (x, y);
                x - y
            };
            let once = pass(if i == 0 { 1.0 } else { 0.0 }, &mut a);
            sum += (pass(once, &mut b) + 0.2 * once).abs();
        }
        assert!((sum / high - 1.0).abs() < 1e-9, "{rate}: {sum} measured, {high} told");
    }
}

/// The gains by themselves: their sum, weighted with the measured absolute sums of the filters, for every volume and reference.
#[test]
fn the_sum_of_the_gains_stays_under_the_ceiling_at_every_volume() {
    for rate in RATES {
        let c = Curve::new(rate);
        let l1 = c.absolute_sums();
        for ceiling in [0.0, -12.0] {
            for reference in 0..60 {
                for v in 0..4000 {
                    let l = level(ceiling - v as f64 * 0.025, ceiling + 10.0 - reference as f64, ceiling);
                    let g = c.gains(l);
                    let sum: f64 = g.iter().zip(l1).map(|(g, s)| g * s).sum();
                    assert!(g.iter().all(|x| *x >= 0.0) && sum <= allowed(l), "{rate} {l:?} {g:?}: {sum}");
                }
            }
        }
    }
}

/// The worst signal there is for one moment: each sample has the sign with which it arrives there. It is built from the filters' own
/// responses, measured on the stage, in the middle of random changes of the volume.
#[test]
fn the_worst_signal_at_the_worst_moment_does_not_pass_the_ceiling() {
    let (rate, n) = (44_100, 9000);
    let mut r = Rng(5);
    let mut closest = 0.0f64;
    for round in 0..60 {
        // References within 10 dB of the ceiling, where there is least room.
        let ceiling = -(r.below(3) as f64) * 6.0;
        let mut plan: Vec<(usize, Level)> = (0..1 + r.below(6)).map(|_| (r.below(n), level(ceiling - 45.0 * r.unit() * r.unit(), ceiling - 10.0 * r.unit(), ceiling))).collect();
        plan.sort_by_key(|p| p.0);
        let run = |x: &[f64]| {
            let mut s = Stage::new(rate);
            s.jump(plan[0].1);
            let (mut y, mut from) = (x.to_vec(), 0);
            for p in &plan {
                let to = p.0.min(y.len());
                s.process(&mut y[from..to]);
                s.set(p.1);
                from = to;
            }
            s.process(&mut y[from..]);
            y
        };
        // The output is linear in the input. The answer at `n - 1` to a click at every place, one by one.
        let at = n - 1 - r.below(3000);
        let mut weights = vec![0.0; at + 1];
        // Past 700 samples only the slow filter is left, and its answer keeps its sign.
        for back in 0..700 {
            let mut x = vec![0.0; at + 1];
            x[at - back] = 1.0;
            weights[at - back] = run(&x)[at];
        }
        let worst: Vec<f64> = weights.iter().map(|w| if *w < 0.0 { -1.0 } else { 1.0 }).collect();
        let peak = run(&worst)[at].abs();
        let may = plan.iter().map(|p| allowed(p.1)).fold(0.0, f64::max);
        closest = closest.max(peak / may);
        assert!(peak <= may, "round {round}: {} dB over", db(peak / may));
    }
    // The test is worth something only if it gets near.
    assert!(closest > 0.95, "the worst signal reached {closest} of the ceiling");
}

/// Full-scale signals of every sort, and commands at any moment, in blocks of any length, with resets, jumps and a ceiling that moves.
#[test]
fn random_commands_never_pass_the_ceiling() {
    for rate in RATES {
        for seed in 0..12 {
            let mut r = Rng(1000 * rate as u64 + seed);
            let mut s = Stage::new(rate);
            let mut ceiling = 0.0;
            let mut now = any_level(&mut r, ceiling);
            s.jump(now);
            // What may still be under way: the levels of the last ramp and a half, and the one before them.
            let mut recent = vec![(0usize, now)];
            let (mut t, mut phase, mut hz) = (0usize, 0.0f64, 50.0);
            while t < (rate as usize * 2).min(400_000) {
                match r.below(6) {
                    0 | 1 => {
                        if r.below(5) == 0 {
                            ceiling = -20.0 * r.unit();
                        }
                        now = any_level(&mut r, ceiling);
                        s.set(now);
                        recent.push((t, now));
                    }
                    2 if r.below(6) == 0 => s.reset(),
                    3 if r.below(6) == 0 => {
                        now = any_level(&mut r, ceiling);
                        s.jump(now);
                        recent.push((t, now));
                    }
                    4 => hz = 10f64.powf(1.0 + 3.3 * r.unit()),
                    _ => {}
                }
                let n = r.below(3000);
                let kind = r.below(4);
                let mut b: Vec<f64> = (0..n)
                    .map(|_| {
                        phase += hz / rate as f64;
                        match kind {
                            0 => (phase.fract() * std::f64::consts::TAU).sin(),
                            1 => if phase.fract() < 0.5 { 1.0 } else { -1.0 },
                            2 => if r.below(2) == 0 { 1.0 } else { -1.0 },
                            _ => 1.0,
                        }
                    })
                    .collect();
                s.process(&mut b);
                let start = t.saturating_sub((rate as f64 * 0.25) as usize);
                let first = recent.iter().rposition(|x| x.0 <= start).unwrap_or(0);
                recent.drain(..first);
                let may = recent.iter().map(|x| allowed(x.1)).fold(0.0, f64::max);
                let peak = b.iter().fold(0.0f64, |m, x| m.max(x.abs()));
                assert!(peak <= may * (1.0 + 1e-12), "{rate} Hz, seed {seed}: {} dB over at {t}", db(peak / may));
                t += n;
            }
        }
    }
}

/// The case the older loudness needed `safe_volume_db` for: soft, then straight to full volume, in the worst music for it.
#[test]
fn a_boost_is_not_left_standing_when_the_volume_jumps() {
    for rate in RATES {
        for hz in [15.0, 30.0, 60.0, 9000.0, 14_000.0] {
            let mut s = Stage::new(rate);
            s.jump(level(-50.0, -10.0, 0.0));
            let mut x: Vec<f64> = (0..rate as usize).map(|i| (std::f64::consts::TAU * hz * i as f64 / rate as f64).sin()).collect();
            let half = x.len() / 2;
            s.process(&mut x[..half]);
            s.set(level(0.0, -10.0, 0.0));
            s.process(&mut x[half..]);
            let peak = x.iter().fold(0.0f64, |m, x| m.max(x.abs()));
            assert!(peak <= 1.0, "{rate} Hz, a tone of {hz} Hz: {} dB over", db(peak));
        }
    }
}

/// Turned down, no steady tone gets louder, whatever its frequency.
#[test]
fn turning_down_makes_no_tone_louder() {
    for rate in RATES {
        let c = Curve::new(rate);
        for i in 0..200 {
            let hz = 1.0 * (rate as f64 * 0.499f64).powf(i as f64 / 199.0);
            let mut last = f64::INFINITY;
            for v in 0..1200 {
                let now = c.response(hz, level(-0.05 * v as f64, 0.0, 20.0));
                assert!(now <= last * (1.0 + 1e-12), "{rate} Hz, a tone of {hz} Hz at {} dB", -0.05 * v as f64);
                last = now;
            }
        }
    }
}

/// Samples that are no numbers are silence; one that is far too large comes out as one of 12 dB over full scale, and does not stay in the filters.
#[test]
fn a_broken_sample_does_not_stay() {
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 1e300, -1e300, f64::MAX, 1e19] {
        let mut s = Stage::new(44_100);
        s.jump(level(-40.0, 0.0, 0.0));
        let mut x = vec![0.0; 44_100];
        x[100] = bad;
        x[101] = bad;
        s.process(&mut x);
        assert!(x.iter().all(|y| y.is_finite()));
        let peak = x.iter().fold(0.0f64, |m, y| m.max(y.abs()));
        assert!(peak <= 4.0 * s.now().most, "{bad}: {} dBFS", db(peak));
        s.jump(level(-40.0, -50.0, 0.0));
        let mut one = [bad];
        s.process(&mut one);
        assert!(one[0].abs() <= 0.04, "{bad} without a boost: {}", one[0]);
        if !bad.is_finite() {
            assert!(x.iter().all(|y| *y == 0.0), "{bad}");
        }
        assert!(x[11_025..].iter().all(|y| y.abs() < 1e-9), "{bad}: {:e}", x[11_025..].iter().fold(0.0f64, |m, y| m.max(y.abs())));
    }
}

/// Levels that are no numbers: the volume keeps what it had, and nothing is boosted on the word of such a number.
#[test]
fn a_broken_level_is_not_followed() {
    let good = level(-30.0, -10.0, 0.0);
    let play = |s: &mut Stage| {
        let mut b = vec![0.5; 20_000];
        s.process(&mut b);
        b[19_999]
    };
    let mut s = Stage::new(44_100);
    s.jump(good);
    let before = play(&mut s);
    for bad in [f64::NAN, f64::INFINITY] {
        s.set(Level { volume_db: bad, ..good });
        assert_eq!(play(&mut s), before, "a volume of {bad}");
    }
    let c = Curve::new(44_100);
    let plain = c.gains(Level { reference_db: None, ..good });
    assert_eq!((plain[1], plain[2]), (0.0, 0.0));
    assert_eq!(c.gains(Level { reference_db: Some(f64::NAN), ..good }), plain);
    assert_eq!(c.gains(Level { ceiling_db: f64::NAN, ..good }), plain);
    assert_eq!(c.gains(Level { volume_db: f64::NEG_INFINITY, ..good }), [0.0; 3]);
}
