// SPDX-License-Identifier: MIT
//! Soft ends for a stream made from DSD.

/// Length of both fades.
// SOURCE: own | docs/dsp/from-dsd-notes.md "Starts and ends"
pub const FADE_SECONDS: f64 = 0.005;

/// Lets the first [`FADE_SECONDS`] of a stream swell and the last ones die away. A DSD file that is cut out of a recording starts and ends in the middle of its shaping noise, and that is a click. To know the last
/// samples when they come, as many are always held back: the stream comes out [`length`](Fades::length) samples late, behind as many zeros. Between the fades the samples are untouched.
#[derive(Clone)]
pub struct Fades {
    /// Samples given out since the start, up to the length of a fade.
    risen: usize,
    length: usize,
    held: Vec<f64>,
    oldest: usize,
}

impl Fades {
    /// For samples at this rate.
    pub fn new(output_hz: u32) -> Self {
        let length = ((FADE_SECONDS * output_hz as f64) as usize).max(1);
        Fades { risen: 0, length, held: Vec::with_capacity(length), oldest: 0 }
    }

    /// Samples held back, and so the delay.
    pub fn length(&self) -> usize { self.length }

    /// Ready for another stream.
    pub fn reset(&mut self) {
        self.held.clear();
        (self.risen, self.oldest) = (0, 0);
    }

    /// The gain of step `at` of a fade.
    // SOURCE: common | cubic smoothstep, 3u² - 2u³
    fn gain(&self, at: usize) -> f64 {
        let u = at as f64 / self.length as f64;
        u * u * (3.0 - 2.0 * u)
    }

    /// Takes the samples from `from` on into the stream and leaves in their place as many: zeros at first, then those that are ready.
    pub fn pass(&mut self, output: &mut [f64], from: usize) {
        for y in &mut output[from..] {
            let mut x = *y;
            if self.risen < self.length {
                x *= self.gain(self.risen);
                self.risen += 1;
            }
            if self.held.len() < self.length {
                self.held.push(x);
                *y = 0.0;
                continue;
            }
            *y = std::mem::replace(&mut self.held[self.oldest], x);
            self.oldest = if self.oldest + 1 == self.length { 0 } else { self.oldest + 1 };
        }
    }

    /// The end of the stream: what is held back dies away. Always [`length`](Fades::length) samples; a stream shorter than that still owes some of its zeros.
    pub fn finish(&mut self, output: &mut Vec<f64>) {
        let count = self.held.len();
        output.resize(output.len() + self.length - count, 0.0);
        for k in 0..count {
            output.push(self.held[(self.oldest + k) % count] * self.gain(count - 1 - k));
        }
        self.reset();
    }
}
