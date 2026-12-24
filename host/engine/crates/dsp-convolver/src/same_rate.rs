// SPDX-License-Identifier: MIT
//! A filter at one rate, in place: as many samples come out of every call as went in.

use crate::cost::Method;
use crate::plan::{CHUNK, Channel, Plan, Timing};
use dsp_api::{Process, Resampler};
use std::collections::VecDeque;
use std::sync::Arc;

/// One channel. A transform gives its output a block at a time, so the samples wait in a queue that starts with one block
/// less one of silence: the least with which it can never run dry.
pub struct SameRate {
    channel: Channel,
    centre: usize,
    wait: usize,
    queue: VecDeque<f64>,
    fresh: Vec<f64>,
}

impl SameRate {
    /// `None` unless the plan keeps the rate and leaves the filter's response whole.
    pub fn new(plan: &Arc<Plan>) -> Option<SameRate> {
        if plan.ratio().up != plan.ratio().down || plan.timing() != Timing::Whole || plan.methods().len() != 1 {
            return None;
        }
        // SOURCE: own | after n inputs a transform has given floor(n / hop) * hop outputs, so at most hop - 1 are missing
        let wait = if let Method::Blocks(shape) = plan.methods()[0] { shape.hop - 1 } else { 0 };
        let channel = plan.channel();
        let room = channel.max_output(CHUNK);
        let mut p = SameRate { centre: channel.delay().round() as usize, wait, queue: VecDeque::with_capacity(wait + room), fresh: Vec::with_capacity(room), channel };
        p.reset();
        Some(p)
    }
}

impl Process for SameRate {
    fn process(&mut self, block: &mut [f64]) {
        for piece in block.chunks_mut(CHUNK) {
            self.fresh.clear();
            self.channel.process(piece, &mut self.fresh);
            self.queue.extend(&self.fresh);
            let n = piece.len();
            piece.iter_mut().zip(self.queue.drain(..n)).for_each(|(x, y)| *x = y);
        }
    }

    fn reset(&mut self) {
        self.channel.reset();
        self.queue.clear();
        self.queue.resize(self.wait, 0.0);
    }

    /// The block's wait and the filter's own delay.
    fn delay(&self) -> usize {
        self.wait + self.centre
    }
}
