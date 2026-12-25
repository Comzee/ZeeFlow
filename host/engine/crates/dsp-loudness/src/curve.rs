// SPDX-License-Identifier: MIT
//! What music loses when it is turned down, and the two filters that give it back.

use dsp_api::Level;
use std::f64::consts::{PI, TAU};

// SOURCE: own | the six numbers are fitted to four loudness models (Moore-Glasberg with and without ISO 226:2023 as its yardstick, Zwicker, and the
// contours by themselves) for eight kinds of music at three levels: design/needs.py, design/fit.py, docs/dsp/loudness.md
const LOW_HZ: f64 = 30.0;
const HIGH_HZ: f64 = 8_000.0;
/// How much of the first high-pass is left beside the two in a row. Those alone turn the phase over below their corner and take up to 2.5 dB away at
/// 3 kHz, where hearing is keenest.
pub(crate) const ONCE: f64 = 0.2;
/// Gain of each way, against the plain one, per dB below the reference.
const LOW_PER_DB: f64 = 0.23;
const HIGH_PER_DB: f64 = 0.09;
/// Further down nothing more is added: only the loudest of the music is still heard there, and no model says anything about it.
const HOLD_DB: f64 = 50.0;
/// Room for rounding under the ceiling.
const MARGIN: f64 = 1e-9;

/// y = b0 x + b1 x[-1] + p y[-1], a low-pass with b0 + b1 + p = 1 and none of them negative: its impulse response is positive and sums to 1.
#[derive(Clone, Copy, Debug)]
pub(crate) struct OnePole {
    pub b0: f64,
    pub b1: f64,
    pub p: f64,
}

impl OnePole {
    // SOURCE: public | the pole exp(-w) of the analog filter (impulse invariance)
    // SOURCE: own | the corrections in w: within 0.35 dB of the analog curves up to 20 kHz at 44.1 kHz, design/law.py
    fn new(hz: f64, rate_hz: u32) -> OnePole {
        let w = TAU * hz / rate_hz as f64;
        let p = (-w * (1.0 + 0.059 * w * w)).exp();
        let b1 = (1.0 - p) * (0.5 - 0.105 * w + 0.008 * w * w).clamp(0.0, 0.5);
        OnePole { b0: 1.0 - p - b1, b1, p }
    }
    /// Real and imaginary part at `w` = 2 pi f / rate.
    fn at(&self, w: f64) -> (f64, f64) {
        let (sin, cos) = w.sin_cos();
        let (a, b) = (self.b0 + self.b1 * cos, -self.b1 * sin);
        let (c, d) = (1.0 - self.p * cos, self.p * sin);
        let m = c * c + d * d;
        ((a * c + b * d) / m, (b * c - a * d) / m)
    }
}

/// The filters for one rate, and the gains of the three ways for a volume.
#[derive(Clone, Copy, Debug)]
pub struct Curve {
    pub(crate) low: OnePole,
    pub(crate) high: OnePole,
    /// Absolute sum of the impulse response of the upper way.
    high_sum: f64,
    rate_hz: f64,
}

impl Curve {
    pub fn new(rate_hz: u32) -> Curve {
        let rate_hz = rate_hz.max(1);
        let (low, high) = (OnePole::new(LOW_HZ, rate_hz), OnePole::new(HIGH_HZ, rate_hz));
        // The upper way is H^2 + ONCE H with H = 1 - low-pass. With c = p + b1 and q = 1 - p the impulse response of H is c, then -c q p^(n-1).
        // So that of the way is c^2 + ONCE c, and from n = 1 on c q p^(n-2) (c (n q - (1 + p)) - ONCE p): negative up to one n, positive from there.
        let (c, p, q) = (high.p + high.b1, high.p, 1.0 - high.p);
        // All after the first sample sum to minus the first, as there is no gain at 0 Hz. So the absolute sum is twice what is positive: the
        // first sample and the end.
        let n = ((1.0 + p + ONCE * p / c) / q).ceil().max(2.0);
        // sum over k >= n of p^(k-2) q = p^(n-2), and of p^(k-2) q (k q - (1 + p)) = p^(n-2) (n q - 1)
        let end = c * p.powf(n - 2.0) * (c * (n * q - 1.0) - ONCE * p);
        Curve { low, high, high_sum: 2.0 * c * (c + ONCE) + 2.0 * end.max(0.0), rate_hz: rate_hz as f64 }
    }

    /// The largest sum of absolute values that a full-scale signal can make of each way: plain, low, high.
    pub fn absolute_sums(&self) -> [f64; 3] {
        [1.0, 1.0, self.high_sum]
    }

    /// The gains of the three ways. The first is the volume; the others are 0 at and above the reference.
    ///
    /// The sum of the three, each times its [`absolute_sums`](Curve::absolute_sums), is at most the gain of the ceiling, or of the volume if that
    /// is higher. This one line is what makes the stage safe; no constant above it matters for that.
    pub fn gains(&self, l: Level) -> [f64; 3] {
        let volume = from_db(l.volume_db);
        let drop = l.reference_db.map_or(0.0, |r| r - l.volume_db);
        // Also for a reference that is no number, and for silence.
        if !(drop > 0.0 && volume > 0.0) {
            return [volume, 0.0, 0.0];
        }
        let drop = drop.min(HOLD_DB);
        // A tone at 0 Hz is as loud as at the reference at most, and with that one at any frequency: tests/safety.rs.
        let low = (LOW_PER_DB * drop).min(from_db(drop) - 1.0);
        let high = HIGH_PER_DB * drop;
        let room = (from_db(l.ceiling_db - l.volume_db) - 1.0) * (1.0 - MARGIN) - MARGIN;
        let part = if room > 0.0 { (room / (low + self.high_sum * high)).min(1.0) } else { 0.0 };
        [volume, volume * low * part, volume * high * part]
    }

    /// The gain of the whole for a steady tone.
    pub fn response(&self, hz: f64, l: Level) -> f64 {
        let w = PI.min(TAU * hz / self.rate_hz);
        let [g, a, b] = self.gains(l);
        let (lr, li) = self.low.at(w);
        let (r, i) = self.high.at(w);
        let (r, i) = (1.0 - r, -i);
        let (r, i) = (r * r - i * i + ONCE * r, 2.0 * r * i + ONCE * i);
        (g + a * lr + b * r).hypot(a * li + b * i)
    }
}

/// 0 dB is exactly 1.
pub(crate) fn from_db(db: f64) -> f64 {
    if db == 0.0 { 1.0 } else { 10f64.powf(db / 20.0) }
}
