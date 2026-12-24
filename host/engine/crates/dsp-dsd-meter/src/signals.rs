// SPDX-License-Identifier: MIT
//! Test signals. 1.0 is 0 dBFS. Each is a function of time in seconds, so that it is the same music at every rate.

use std::f64::consts::{PI, TAU};

pub type Signal<'a> = &'a dyn Fn(f64) -> f64;

pub fn level(db: f64) -> f64 {
    10f64.powf(db / 20.0)
}
pub fn dc(value: f64) -> impl Fn(f64) -> f64 {
    move |_| value
}
pub fn silence() -> impl Fn(f64) -> f64 {
    dc(0.0)
}
pub fn tone(hz: f64, db: f64) -> impl Fn(f64) -> f64 {
    let a = level(db);
    move |t| a * (TAU * (hz * t).fract()).sin()
}
/// Two tones of equal strength; `db` is the level of their common peak.
pub fn twin(f: f64, g: f64, db: f64) -> impl Fn(f64) -> f64 {
    let (one, two) = (tone(f, db - 6.0206), tone(g, db - 6.0206));
    move |t| one(t) + two(t)
}

/// 0 to 1 in half a cosine, `width` seconds long.
fn rise(since: f64, width: f64) -> f64 {
    0.5 - 0.5 * (PI * (since / width).clamp(0.0, 1.0)).cos()
}

/// Music-like: four chords a second, each struck in half a millisecond and dying away, with partials up to 19 kHz. The peak is within 1 dB below `db`.
pub fn programme(db: f64) -> impl Fn(f64) -> f64 {
    const PARTIALS: [f64; 14] = [1.0, 2.0, 3.01, 4.97, 7.1, 9.8, 14.2, 21.0, 31.0, 43.0, 61.0, 83.0, 107.0, 129.0];
    let a = level(db) * 0.236;
    move |t| {
        let beat = (t * 4.0).floor();
        // the two chords before this one still sound
        let sounding = (0..3).map(|back| beat - back as f64).filter(|b| *b >= 0.0);
        a * sounding
            .map(|beat| {
                let since = t - beat / 4.0;
                let root = 98.0 * [1.0, 1.2599, 1.4983, 1.1225][beat as usize % 4];
                let chord = PARTIALS.iter().enumerate().map(|(k, ratio)| {
                    let k = k as f64;
                    (-since * (4.0 + 2.5 * k)).exp() * (TAU * (root * ratio * since).fract() + 1.3 * k).sin() / (1.0 + 0.35 * k)
                });
                rise(since, 0.5e-3) * chord.sum::<f64>()
            })
            .sum::<f64>()
    }
}

const EDGE: f64 = 10e-6;

/// 1 kHz square wave between -1 and 1 with edges of 10 microseconds.
pub fn square() -> impl Fn(f64) -> f64 {
    |t| {
        let (half, since) = ((t * 2e3).floor(), (t * 2e3).fract() / 2e3);
        let to = if half as u64 % 2 == 0 { 1.0 } else { -1.0 };
        to * (2.0 * rise(since, EDGE) - 1.0)
    }
}

/// Every 25 microseconds a random choice between -1 and 1, with edges of 10 microseconds.
pub fn jumps() -> impl Fn(f64) -> f64 {
    let side = |k: u64| {
        let mixed = (k ^ 0x5bd1).wrapping_mul(0x9e37_79b9_7f4a_7c15).rotate_left(23).wrapping_mul(0xd6e8_feb8_6659_fd93);
        if mixed >> 63 == 1 { 1.0 } else { -1.0 }
    };
    move |t| {
        let k = (t / 25e-6).floor();
        let (from, to) = (side(k as u64), side(k as u64 + 1));
        from + (to - from) * rise(t - k * 25e-6, EDGE)
    }
}
