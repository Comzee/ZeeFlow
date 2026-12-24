// SPDX-License-Identifier: MIT
//! Music that is loud from its first sample to its last, through more than one stage.
//!
//! Every stage gives its output from time 0 on. But a filter rings before the first sample too, and the short filter after it
//! needs the last bit of that ringing: without it, it sees a sudden start and answers with up to -37 dB of error in the first
//! millisecond. So a few zeros go in ahead of the music and behind it, and what comes out for them is dropped.
// SOURCE: own | measured with tests/exactness.rs loud_from_the_first_sample_to_the_last; docs/dsp/interpolate-notes.md "The first and the last sample"

use dsp_api::{Fir, Resampler};

fn ratio(source_hz: u32, output_hz: u32) -> (u64, u64) {
    let common = (1..=source_hz.min(output_hz)).rev().find(|d| source_hz % d == 0 && output_hz % d == 0).unwrap_or(1);
    ((output_hz / common) as u64, (source_hz / common) as u64)
}

/// Source samples that cover half the length of all the filters `rest`, and give a whole number of outputs. 0 without any.
pub fn zeros_ahead(rest: &[Fir], source_hz: u32, output_hz: u32) -> usize {
    let mut rate = output_hz as f64;
    let mut reach = 0.0;
    for fir in rest.iter().rev() {
        // Half the taps, at the rate of the filter's own table.
        reach += (fir.taps.len() / 2) as f64 / (rate * fir.down as f64) * source_hz as f64;
        rate *= fir.down as f64 / fir.up as f64;
    }
    (reach.ceil() as usize).next_multiple_of(ratio(source_hz, output_hz).1 as usize)
}

pub struct WholeEnds {
    inner: Box<dyn Resampler>,
    /// Output over input rate, in lowest terms.
    up: u64,
    down: u64,
    zeros: Vec<f64>,
    /// Takes what comes out for the zeros ahead.
    spare: Vec<f64>,
    /// Outputs still to be dropped; then inputs taken and outputs given.
    drop: usize,
    taken: u64,
    given: u64,
}

impl WholeEnds {
    /// `inner`: stages whose whole delay is taken off, the last ones of which are `rest`.
    pub fn around(inner: Box<dyn Resampler>, rest: &[Fir], source_hz: u32, output_hz: u32) -> Box<dyn Resampler> {
        if rest.is_empty() {
            return inner;
        }
        let (up, down) = ratio(source_hz, output_hz);
        let zeros = vec![0.0; zeros_ahead(rest, source_hz, output_hz)];
        let mut whole = WholeEnds { inner, up, down, zeros, spare: Vec::new(), drop: 0, taken: 0, given: 0 };
        // The same comes out at every start, so `spare` now gets the room it will ever need.
        whole.begin();
        whole.spare.shrink_to_fit();
        Box::new(whole)
    }

    fn begin(&mut self) {
        self.spare.clear();
        self.inner.process(&self.zeros, &mut self.spare);
        self.drop = (self.zeros.len() as u64 * self.up / self.down) as usize - self.spare.len();
        (self.taken, self.given) = (0, 0);
    }

    fn count(&mut self, start: usize, output: &mut Vec<f64>) {
        let gone = self.drop.min(output.len() - start);
        output.drain(start..start + gone);
        self.drop -= gone;
        self.given += (output.len() - start) as u64;
    }
}

impl Resampler for WholeEnds {
    fn process(&mut self, input: &[f64], output: &mut Vec<f64>) {
        let start = output.len();
        self.inner.process(input, output);
        self.taken += input.len() as u64;
        self.count(start, output);
    }
    fn flush(&mut self, output: &mut Vec<f64>) {
        let start = output.len();
        self.inner.process(&self.zeros, output);
        self.inner.flush(output);
        self.count(start, output);
        let owed = (self.taken * self.up).div_ceil(self.down);
        output.truncate(output.len() - (self.given - owed) as usize);
        self.begin();
    }
    fn reset(&mut self) {
        self.inner.reset();
        self.begin();
    }
    fn max_output(&self, input_len: usize) -> usize {
        self.inner.max_output(input_len)
    }
    fn delay(&self) -> f64 {
        self.inner.delay()
    }
}
