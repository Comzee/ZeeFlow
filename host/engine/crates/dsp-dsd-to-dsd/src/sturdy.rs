// SPDX-License-Identifier: MIT
//! A modulator that does not lose its step on peaks which are too loud for it.

use dsp_api::Modulator;
use std::collections::VecDeque;

/// Runs a modulator of any kind, and keeps the running sum of its error beside it. At the first overload a loop of second order takes over from just that sum, within the same byte, until `reset`. That loop
/// is noisier, but it holds up to the last few per cent of full modulation, so a disc with peaks far above 0 dB still gets a copy that is the same music.
///
/// The byte is the unit, so the size of the blocks has no influence on the bits.
// SOURCE: own | docs/dsp/dsd-to-dsd-notes.md "A copy of discs that are too loud"
pub(crate) struct Sturdy {
    inner: Box<dyn Modulator>,
    /// The input, as late as the inner modulator's output is, in bits of ±1.
    waiting: VecDeque<f64>,
    look_ahead: usize,
    lost: bool,
    clipped: bool,
    overloads: u64,
    /// Running sum of input minus output, and in the second loop the running sum of that.
    sum: f64,
    second: f64,
}

impl Sturdy {
    // SOURCE: own | the same notes: the weight that leaves little noise from quiet music up to 98 % modulation
    const SECOND_WEIGHT: f64 = 0.5;
    /// Bound of the second sum: beyond what 98 % modulation needs, and little enough to come back from at once.
    // SOURCE: public | clipping of the later integrators, Naus 1991 and Thurston 1994 in A. J. Magrath, "Algorithms and architectures for high resolution sigma-delta converters", PhD thesis, King's College London, 1996, 2.5.1
    // SOURCE: own | the value: the same notes
    const SECOND_LIMIT: f64 = 64.0;

    pub fn new(inner: Box<dyn Modulator>, look_ahead: usize) -> Self {
        let mut waiting = VecDeque::with_capacity(look_ahead + 8);
        waiting.resize(look_ahead, 0.0);
        Sturdy { inner, waiting, look_ahead, lost: false, clipped: false, overloads: 0, sum: 0.0, second: 0.0 }
    }

    /// One byte of the second-order loop.
    // SOURCE: common | delta-sigma modulator of second order: the quantiser sees the input and the weighted sums of the error so far
    fn own(&mut self, input: &[f64; 8]) -> u8 {
        let mut byte = 0;
        for u in input {
            let up = u + self.sum + Self::SECOND_WEIGHT * self.second >= 0.0;
            self.sum += u - if up { 1.0 } else { -1.0 };
            self.second = (self.second + self.sum).clamp(-Self::SECOND_LIMIT, Self::SECOND_LIMIT);
            byte = byte << 1 | up as u8;
        }
        byte
    }

    /// Keeps the sum of what the inner modulator wrote.
    fn follow(&mut self, input: &[f64; 8], byte: u8) {
        for (bit, u) in input.iter().enumerate() {
            self.sum += u - if byte >> (7 - bit) & 1 == 1 { 1.0 } else { -1.0 };
        }
    }
}

impl Modulator for Sturdy {
    fn process(&mut self, input: &[f64], output: &mut [u8]) {
        for (samples, out) in input.chunks_exact(8).zip(output) {
            // a bit stream cannot say more than ±1; what is no number is silence
            // SOURCE: common | 1.0 is 50 % modulation, a sum of ±1 can reach 2.0 (dsp-api)
            self.waiting.extend(samples.iter().map(|x| if x.is_nan() { 0.0 } else { (0.5 * x).clamp(-1.0, 1.0) }));
            let mut now = [0.0; 8];
            now.iter_mut().zip(self.waiting.drain(..8)).for_each(|(n, w)| *n = w);
            if !self.lost {
                let before = self.inner.overloads();
                self.inner.process(samples, std::slice::from_mut(out));
                self.lost = self.inner.overloads() != before;
            }
            if self.lost {
                let clipped = samples.iter().any(|x| !(x.abs() < 2.0 + 1e-6));
                self.overloads += (clipped && !self.clipped) as u64;
                self.clipped = clipped;
                *out = self.own(&now);
            } else {
                self.follow(&now, *out);
            }
        }
    }

    fn reset(&mut self) {
        self.inner.reset();
        self.waiting.clear();
        self.waiting.resize(self.look_ahead, 0.0);
        (self.lost, self.clipped, self.overloads) = (false, false, 0);
        (self.sum, self.second) = (0.0, 0.0);
    }

    /// Stretches in which the input said more than a bit stream can hold.
    fn overloads(&self) -> u64 { self.overloads }

    fn delay(&self) -> usize { self.look_ahead }
}
