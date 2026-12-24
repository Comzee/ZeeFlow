// SPDX-License-Identifier: MIT
//! Processes in front of a filter, at the source rate.
//!
//! The engine runs its processes at the output rate, after the upsampling filter. Declipping and edge repair must see the
//! samples as they are in the file. [`ahead`] makes one filter of some processes and a filter: the engine sees a filter like
//! any other, with the same number of samples out and nothing shifted in time.

use dsp_api::registry::{MakeFilter, MakeProcess};
use dsp_api::{Process, Resampler, Setup};
use std::sync::Arc;

/// Source samples worked on at once.
const PIECE: usize = 1024;

struct Ahead {
    before: Vec<Box<dyn Process>>,
    filter: Box<dyn Resampler>,
    delay: usize, // of all processes together
    skip: usize,  // samples of it still to be dropped
    work: Vec<f64>,
}

impl Ahead {
    /// `work` holds the next source samples.
    fn run(&mut self, output: &mut Vec<f64>) {
        for p in &mut self.before {
            p.process(&mut self.work);
        }
        let dropped = self.skip.min(self.work.len());
        self.skip -= dropped;
        self.filter.process(&self.work[dropped..], output);
    }
}

impl Resampler for Ahead {
    fn process(&mut self, input: &[f64], output: &mut Vec<f64>) {
        for piece in input.chunks(PIECE) {
            self.work.clear();
            self.work.extend_from_slice(piece);
            self.run(output);
        }
    }

    fn flush(&mut self, output: &mut Vec<f64>) {
        let mut left = self.delay;
        while left > 0 {
            self.work.clear();
            self.work.resize(left.min(PIECE), 0.0);
            left -= self.work.len();
            self.run(output);
        }
        self.filter.flush(output);
        self.before.iter_mut().for_each(|p| p.reset());
        self.skip = self.delay;
    }

    fn reset(&mut self) {
        self.before.iter_mut().for_each(|p| p.reset());
        self.filter.reset();
        self.skip = self.delay;
    }

    fn max_output(&self, input_len: usize) -> usize {
        self.filter.max_output(input_len + self.delay)
    }

    fn delay(&self) -> f64 {
        self.filter.delay()
    }
}

/// `filter` with `processes` in front of it, in this order. Their delay is taken off.
///
/// Repaired peaks go over full scale, by up to 6 dB: keep the volume that much down, or a limiter behind.
pub fn ahead(processes: Vec<MakeProcess>, filter: MakeFilter) -> MakeFilter {
    if processes.is_empty() {
        return filter;
    }
    Arc::new(move |source_hz, output_hz, channels| {
        let filters = filter(source_hz, output_hz, channels)?;
        let mut rows: Vec<Vec<Box<dyn Process>>> = (0..channels).map(|_| Vec::new()).collect();
        for make in &processes {
            let made = make(&Setup { rate_hz: source_hz, bits: 32, channels })?;
            if made.len() != channels {
                return None;
            }
            rows.iter_mut().zip(made).for_each(|(row, p)| row.push(p));
        }
        let join = |(before, filter): (Vec<Box<dyn Process>>, Box<dyn Resampler>)| {
            let delay = before.iter().map(|p| p.delay()).sum();
            Box::new(Ahead { before, filter, delay, skip: delay, work: Vec::with_capacity(PIECE) }) as Box<dyn Resampler>
        };
        Some(rows.into_iter().zip(filters).map(join).collect())
    })
}
