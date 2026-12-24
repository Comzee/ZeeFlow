// SPDX-License-Identifier: MIT
//! Whole-sample delay of a one-bit stream, for speaker distances. The bits themselves are untouched.

use crate::remodulator::SILENCE;

/// A delay given in any of the three usual ways.
// SOURCE: public | the arguments s, t, d and v of the "delay" plug-in, HQPlayer Desktop User Manual 6.3.0, section 7.2
#[derive(Clone, Copy, Debug)]
pub enum Delay { Samples(u64), Seconds(f64), Metres { distance: f64, velocity: f64 } }

/// Speed of sound in m/s used unless another is given.
// SOURCE: public | the default of the same plug-in, same section
pub const SPEED_OF_SOUND: f64 = 343.956;

impl Delay {
    /// The nearest whole number of samples at `rate`: never more than 0.18 µs, or 0.06 mm, off at DSD64.
    pub fn samples(self, rate: u32) -> usize {
        let exact = match self {
            Delay::Samples(n) => return n as usize,
            Delay::Seconds(t) => t * rate as f64,
            // SOURCE: common | propagation time is distance over a positive finite speed
            Delay::Metres { distance, velocity } if velocity.is_finite() && velocity > 0.0 => distance / velocity * rate as f64,
            Delay::Metres { .. } => return 0,
        };
        if exact.is_finite() && exact < usize::MAX as f64 { exact.max(0.0).round() as usize } else { 0 }
    }
}

/// Delays a packed stream by any number of bits; the gap at the start is filled with the silence pattern.
#[derive(Clone, Debug)]
pub struct BitDelay { ring: Vec<u8>, at: usize, shift: u32, previous: u8 }

impl BitDelay {
    pub fn new(samples: usize) -> BitDelay {
        BitDelay { ring: vec![SILENCE; samples / 8], at: 0, shift: (samples % 8) as u32, previous: SILENCE }
    }

    /// Strict pass-through, including both ends. With zero delay this does no work.
    pub fn process(&mut self, block: &mut [u8]) {
        // SOURCE: public | Jussi Laako, HQPlayer Desktop User Manual 6.3.0, 2026, §4.5 and speaker distance, https://signalyst.com/hqplayer-desktop/
        if self.ring.is_empty() && self.shift == 0 { return }
        for byte in block {
            if !self.ring.is_empty() {
                std::mem::swap(byte, &mut self.ring[self.at]);
                self.at = (self.at + 1) % self.ring.len();
            }
            let pair = u16::from_be_bytes([self.previous, *byte]);
            self.previous = *byte;
            *byte = (pair >> self.shift) as u8;
        }
    }

    pub fn reset(&mut self) {
        self.ring.fill(SILENCE);
        (self.at, self.previous) = (0, SILENCE);
    }
}
