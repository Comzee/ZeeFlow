// SPDX-License-Identifier: MIT
//! Keep the first filter's ringing until the second one has used it.
//! Shared by the edge, long and Gaussian filters.

use dsp_api::{Fir, Resampler, registry::Convolver};
use dsp_fir_tools::{exact::ratio, stages};

/// With a delay-removing convolver, pad the stream at both ends and trim only at the final rate.
/// Convolvers returning the full impulse already pass the whole tail to the next stage.
// SOURCE: own | docs/dsp/edge-sinc-notes.md "Ends of a stream"
pub fn resamplers(filters: &[Fir], convolver: &Convolver, channels: usize) -> Option<Vec<Box<dyn Resampler>>> {
    let chain = stages::resamplers(filters, convolver, channels)?;
    let [first, second] = filters else { return Some(chain) };
    if chain.first().is_none_or(|r| r.delay() != 0.0) {
        return Some(chain);
    }

    // The overlapping tails need at most the shorter span in middle-rate samples.
    // Round up to a whole period of BOTH converters, so no phase changes.
    let overlap = first.taps.len().div_ceil(first.down as usize).min(second.taps.len().div_ceil(second.up as usize));
    let (mult, periods) = ratio(second.down, first.up)?;
    let middle = first.up as u64 * periods as u64;
    let cycles = (overlap as u64).div_ceil(middle);
    let down = first.down as u64 * periods as u64;
    let up = second.up as u64 * mult as u64;
    Some(chain.into_iter().map(|inner| {
        Box::new(Padded { inner, up, down, padding: cycles * down, skip: cycles * up, taken: 0, given: 0 }) as Box<dyn Resampler>
    }).collect())
}

struct Padded {
    inner: Box<dyn Resampler>,
    up: u64,
    down: u64,
    padding: u64,
    skip: u64,
    taken: u64,
    given: u64,
}

// SOURCE: own | fixed scratch chunk, small enough for the stack (2 KiB)
const ZERO: [f64; 256] = [0.0; 256];

impl Padded {
    fn pad(&mut self, y: &mut Vec<f64>, leading: bool) {
        let mut left = self.padding;
        while left > 0 {
            let n = left.min(ZERO.len() as u64);
            let start = y.len();
            self.inner.process(&ZERO[..n as usize], y);
            if leading {
                self.given += (y.len() - start) as u64;
                y.truncate(start);
            }
            left -= n;
        }
    }

    fn trim(&mut self, start: usize, y: &mut Vec<f64>) {
        let n = (y.len() - start) as u64;
        let discard = self.skip.saturating_sub(self.given).min(n) as usize;
        y.drain(start..start + discard);
        self.given += n;
    }
}

impl Resampler for Padded {
    fn process(&mut self, input: &[f64], y: &mut Vec<f64>) {
        if input.is_empty() {
            return;
        }
        if self.taken == 0 {
            self.pad(y, true);
        }
        self.taken += input.len() as u64;
        let start = y.len();
        self.inner.process(input, y);
        self.trim(start, y);
    }

    fn flush(&mut self, y: &mut Vec<f64>) {
        if self.taken != 0 {
            let start = y.len();
            self.pad(y, false);
            self.inner.flush(y);
            self.trim(start, y);
            // Round once, even for a fractional first stage followed by decimation.
            let end = (self.taken as u128 * self.up as u128).div_ceil(self.down as u128) as u64 + self.skip;
            y.truncate(y.len() - self.given.saturating_sub(end) as usize);
        }
        self.taken = 0;
        self.given = 0;
    }

    fn reset(&mut self) {
        self.inner.reset();
        self.taken = 0;
        self.given = 0;
    }

    fn max_output(&self, input_len: usize) -> usize {
        self.inner.max_output(input_len.max(ZERO.len().min(self.padding as usize)))
    }

    fn delay(&self) -> f64 {
        0.0
    }
}
