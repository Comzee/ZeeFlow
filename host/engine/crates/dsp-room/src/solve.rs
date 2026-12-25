// SPDX-License-Identifier: MIT
//! Finds the bands. Resonances that sound too long get their band first; then bands are added one at a time where they help most,
//! and after each all of them move together to the bottom of the target.

use crate::algebra::solve_positive;
use crate::target::{Band, LN, Slopes, Target, goal};

#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub stop: f64,
    pub boost: f64,
    /// Bands for resonances and free ones, for each loudspeaker.
    pub tied: usize,
    pub free: usize,
}
/// Above this a room has so many resonances that single ones no longer stand out.
// SOURCE: own | docs/dsp/room-notes.md "Finding the resonances"
pub const TIED_UP_TO: f64 = 150.0;
const DEEPEST: f64 = 18.0;

struct State {
    bands: Vec<Band>,
    level: f64,
}

fn moved(s: &State, step: &[f64], limits: &Limits, centre: f64) -> State {
    let bands = s.bands.iter().zip(step.chunks(3)).map(|(b, d)| {
        let gain_db = b.gain_db + d[2];
        match b.tied {
            Some(q) => {
                let gain_db = gain_db.clamp(-20.0, -0.5);
                Band { gain_db, ln_q: q + LN * gain_db, ..*b }
            }
            None => Band {
                ln_hz: (b.ln_hz + d[0]).clamp(20f64.ln(), (0.95 * limits.stop).ln()),
                ln_q: (b.ln_q + d[1]).clamp(0.5f64.ln(), 16f64.ln()),
                gain_db: gain_db.clamp(-DEEPEST, limits.boost),
                ..*b
            },
        }
    });
    State { bands: bands.collect(), level: (s.level + step[step.len() - 1]).clamp(centre - 6.0, centre + 6.0) }
}

/// Down to the bottom: Levenberg and Marquardt's method inside a box. What stands at a wall and is pushed against it stays there.
// SOURCE: common | D. Marquardt, SIAM J. Appl. Math. 11, 1963
fn descend(t: &Target, s: &mut State, limits: &Limits, rounds: usize) -> f64 {
    let mut per = Default::default();
    let mut m = Slopes::default();
    let mut cost = t.evaluate(&s.bands, s.level, Some(&mut m), &mut per);
    let mut stiff = 1e-2;
    let n = 3 * s.bands.len() + 1;
    // Natural steps: 5 % in frequency, a third in Q, 1.5 dB.
    let scale: Vec<f64> = (0..n).map(|i| if i == n - 1 { 1.0 } else { [0.05, 0.3, 1.5][i % 3] }).collect();
    for _ in 0..rounds {
        // Which values are free to move the way they are pushed?
        let tiny: Vec<f64> = (0..n).map(|i| -1e-9 * m.g[i].signum() * scale[i]).collect();
        let probe = moved(s, &tiny, limits, t.level);
        let value = |s: &State, i: usize| if i == n - 1 { s.level } else { let b = &s.bands[i / 3]; [b.ln_hz, b.ln_q, b.gain_db][i % 3] };
        let free: Vec<usize> = (0..n).filter(|i| m.g[*i] != 0.0 && value(&probe, *i) != value(s, *i)).filter(|i| *i == n - 1 || i % 3 == 2 || s.bands[i / 3].tied.is_none()).collect();
        if free.is_empty() {
            break;
        }
        let mut next = None;
        for _ in 0..6 {
            let k = free.len();
            let mut a: Vec<f64> = free.iter().flat_map(|i| free.iter().map(|j| m.h[*i * n + *j] * scale[*i] * scale[*j]).collect::<Vec<_>>()).collect();
            (0..k).for_each(|i| a[i * k + i] += stiff * (a[i * k + i] + 1e-6) + 1e-9);
            let mut b: Vec<f64> = free.iter().map(|i| -m.g[*i] * scale[*i]).collect();
            if solve_positive(&mut a, &mut b).is_some() {
                let mut step = vec![0.0; n];
                free.iter().zip(&b).for_each(|(i, x)| step[*i] = x.clamp(-4.0, 4.0) * scale[*i]);
                let try_ = moved(s, &step, limits, t.level);
                let c = t.evaluate(&try_.bands, try_.level, None, &mut per);
                if c < cost {
                    next = Some((try_, c));
                    break;
                }
            }
            stiff *= 5.0;
        }
        let Some((better, c)) = next else { break };
        let done = cost - c < 1e-4 * cost;
        *s = better;
        stiff = (stiff / 4.0).max(1e-6);
        cost = t.evaluate(&s.bands, s.level, Some(&mut m), &mut per);
        if done {
            break;
        }
    }
    cost
}

/// The bands and the level they aim at. `start` 0 has no chance in it; any other number begins elsewhere, to see whether the end is
/// the same.
pub fn solve(t: &mut Target, limits: &Limits, start: u64) -> (Vec<Band>, f64, f64) {
    let mut random = start.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    let mut liking = move || {
        // SOURCE: public | G. Marsaglia, "Xorshift RNGs", J. Stat. Software 8(14), 2003
        random ^= random << 13;
        random ^= random >> 7;
        random ^= random << 17;
        if start == 0 { 1.0 } else { 0.3 + 0.7 * (random >> 11) as f64 / (1u64 << 53) as f64 }
    };
    let even = 1.0 / t.place_weights[0].len() as f64;
    t.place_weights.iter_mut().for_each(|w| w.fill(even));
    let mut s = State { bands: Vec::new(), level: t.level };
    for side in 0..2 {
        let mut long: Vec<(f64, usize)> = (0..t.modes().len())
            .filter(|i| t.modes()[*i].hz < TIED_UP_TO.min(limits.stop))
            .map(|i| (t.sounds_for(i, side, &[]) / goal(&t.weights, t.modes()[i].hz), i))
            .filter(|(x, _)| *x > 1.2)
            .collect();
        long.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        s.bands.extend(long.iter().take(limits.tied).map(|(x, i)| Band::on(&t.modes()[*i], side, (-20.0 * x.log10()).max(-15.0))));
    }
    let mut cost = f64::MAX;
    for round in 0..limits.free {
        for side in 0..2 {
            let b = t.one_more(&s.bands, s.level, side, limits.boost, &mut liking);
            s.bands.push(b);
        }
        cost = descend(t, &mut s, limits, if round + 1 == limits.free { 40 } else { 5 });
    }
    // The worst places count more, bit by bit.
    for _ in 0..3 {
        let mut per: [Vec<f64>; 3] = Default::default();
        t.evaluate(&s.bands, s.level, None, &mut per);
        for (weights, per) in t.place_weights.iter_mut().zip(&per) {
            let top = per.iter().copied().fold(0.0, f64::max);
            let new: Vec<f64> = per.iter().map(|x| (t.weights.worst * (x - top)).exp()).collect();
            let sum: f64 = new.iter().sum();
            weights.iter_mut().zip(&new).for_each(|(w, x)| *w = 0.5 * *w + 0.5 * x / sum);
        }
        cost = descend(t, &mut s, limits, 8);
    }
    (s.bands, s.level, cost)
}
