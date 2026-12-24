// SPDX-License-Identifier: MIT
//! When to step from one bit stream to another that carries the same music.

use num_complex::Complex64;
use std::f64::consts::PI;

fn sample(byte: u8, bit: usize) -> f64 {
    if byte >> (7 - bit) & 1 == 1 { 1.0 } else { -1.0 }
}

/// Finds the instant at which one stream can take over from another that carries the same signal.
///
/// If the switch happens now, what the listener hears of it is the audio-band part of the difference up to now. Four damped
/// resonators follow that part at four frequencies; the switch is made as soon as their sum is below a limit.
///
/// The sum of the differences between two streams of ±1 is always an even number, but it swings around a mean that depends
/// on everything before. Unless that mean is close to an even number too, the difference never comes to rest. So the mean is
/// measured first, and one of the streams has to be shifted by the missing fraction of a sample's area.
///
/// The running sum of that sum moves in steps of two as well, and its mean is just as much an accident. That is why the shift
/// is made a trace too large: the second sum then drifts past an even number every 2 ms, and a quiet instant is never far.
// SOURCE: own | derivation: docs/dsp/dsd-to-dsd-notes.md "Joining two bit streams"
// SOURCE: public | that streams must be joined where their modulators agree: Reefman and Nuijten, Editing and switching in 1-bit audio streams, AES 110, 2001, as described in Reiss and Sandler, Digital audio effects applied directly on a DSD bitstream, DAFx 2004, section 3.6, https://dafx.de/paper-archive/2004/P_372.PDF
#[derive(Clone, Debug)]
pub struct QuietSwitch {
    turn: [Complex64; 4],
    sums: [Complex64; 4],
    /// Squared level that a difference of one sample's area reaches in the audio band.
    unit: f64,
    rate: f64,
    age: f64,
    search_from: f64,
    search: f64,
    total: f64,
    mean: f64,
}

/// What `QuietSwitch::step` found.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Found {
    Nothing,
    /// Add this area, in samples of full scale, to `from`, or take it from `to`.
    Offset(f64),
    /// `to` has taken over within this byte.
    Instant,
}

impl QuietSwitch {
    // SOURCE: common | the upper limit of hearing
    const BAND: f64 = 20_000.0;
    /// How fast the resonators forget, in Hz.
    // SOURCE: own | docs/dsp/dsd-to-dsd-notes.md "Joining two bit streams"
    const FORGET: f64 = 2_000.0;
    /// Time to fill the resonators, more than twelve time constants, and to measure the mean.
    // SOURCE: own | docs/dsp/dsd-to-dsd-notes.md "Joining two bit streams"
    pub const SETTLE_SECONDS: f64 = 0.001;
    /// Time in which the second running sum drifts by one step.
    // SOURCE: own | docs/dsp/dsd-to-dsd-notes.md "Joining two bit streams"
    const DRIFT_SECONDS: f64 = 0.002;
    // SOURCE: common | Gauss-Legendre nodes and weights of order four, on 0 to 1
    const NODES: [f64; 4] = [0.069_431_844_202_973_71, 0.330_009_478_207_571_87, 0.669_990_521_792_428_1, 0.930_568_155_797_026_3];
    const WEIGHTS: [f64; 4] = [0.173_927_422_568_726_93, 0.326_072_577_431_273_07, 0.326_072_577_431_273_07, 0.173_927_422_568_726_93];

    pub fn new(rate: u32) -> QuietSwitch {
        let rate = rate as f64;
        let turn = Self::NODES.map(|x| Complex64::from_polar((-2.0 * PI * Self::FORGET / rate).exp(), 2.0 * PI * Self::BAND * x / rate));
        // SOURCE: common | the peak of an impulse of unit area after an ideal low-pass is twice the cut-off over the sample rate
        let unit = (2.0 * Self::BAND / rate).powi(2);
        QuietSwitch { turn, sums: Default::default(), unit, rate, age: 0.0, search_from: 0.0, search: 1.0, total: 0.0, mean: 0.0 }
    }

    /// Starts anew. The limit begins at −100 dB of full scale and rises by 30 dB in every `search_seconds`, so an instant is
    /// always found. `offset_after`, if given, asks for the mean to be measured; an offset then needs that many samples to
    /// take effect, and the search begins after them. Without it the streams must have started together from nothing.
    pub fn begin(&mut self, search_seconds: f64, offset_after: Option<usize>) {
        self.search = self.rate * search_seconds;
        self.search_from = self.rate * Self::SETTLE_SECONDS + offset_after.unwrap_or(0) as f64;
        (self.sums, self.age, self.total, self.mean) = (Default::default(), 0.0, 0.0, 0.0);
    }

    /// Takes the next byte of both streams and returns the byte to play.
    pub fn step(&mut self, from: u8, to: u8) -> (u8, Found) {
        let settle = self.rate * Self::SETTLE_SECONDS;
        // SOURCE: own | the limit, its start and its slope: the same notes
        let searched = (self.age - self.search_from) / self.search;
        let limit = if searched < 0.0 { 0.0 } else { 10f64.powf(-10.0 + 3.0 * searched) };
        let mut totals = 0.0;
        for bit in 0..8 {
            let difference = sample(from, bit) - sample(to, bit);
            self.total += difference;
            totals += self.total;
            let mut heard = 0.0;
            for ((sum, turn), weight) in self.sums.iter_mut().zip(&self.turn).zip(Self::WEIGHTS) {
                *sum = *sum * turn + difference;
                heard += weight * sum.norm_sqr();
            }
            if heard * self.unit < limit {
                let rest = 0x7F_u8 >> bit;
                return (from & !rest | to & rest, Found::Instant);
            }
        }
        // SOURCE: common | mean under a Hann window, which shuts out the shaped noise
        let before = self.age;
        self.age += 8.0;
        if before < settle {
            let weight = |t: f64| t / settle - (2.0 * PI * t / settle).sin() / (2.0 * PI);
            self.mean += totals / 8.0 * (weight(self.age.min(settle)) - weight(before));
            if self.age >= settle && self.search_from > settle {
                return (from, Found::Offset(2.0 * (0.5 * self.mean).round() - self.mean + 2.0 / (self.rate * Self::DRIFT_SECONDS)));
            }
        }
        (from, Found::Nothing)
    }
}
