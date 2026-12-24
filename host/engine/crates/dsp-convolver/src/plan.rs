// SPDX-License-Identifier: MIT
//! From finished FIRs to a running channel: alignment, exact lengths, chaining, start and end.

use dsp_api::{Fir, Resampler};
use crate::cost::{self, Method};
use crate::direct::{Direct, DirectPlan};
use crate::kernels::Cpu;
use crate::transform::{Transform, TransformPlan};
use std::sync::Arc;
use std::collections::VecDeque;

/// A reduced conversion ratio.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ratio {
    pub up: usize,
    pub down: usize,
}

impl Ratio {
    pub fn new(up: usize, down: usize) -> Ratio {
        let g = gcd(up, down);
        Ratio { up: up / g, down: down / g }
    }

    /// Samples that `inputs` samples become: ceil(inputs * up / down), without overflow.
    pub fn outputs(self, inputs: u64) -> u64 {
        (inputs as u128 * self.up as u128).div_ceil(self.down as u128) as u64
    }
}

pub(crate) fn gcd(a: usize, b: usize) -> usize {
    if b == 0 { a } else { gcd(b, a % b) }
}

/// One converter in a chain. Takes and gives a plain causal stream: output m depends on taps from
/// tap time m * down backwards, and nothing is trimmed.
pub(crate) trait Stage: Send {
    fn push(&mut self, input: &[f64], output: &mut Vec<f64>);
    fn reset(&mut self);
    /// Bound on the outputs of `push` for that many inputs, whatever came before.
    fn max_output(&self, input: usize) -> usize;
}

/// Where the output starts and ends.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Timing {
    /// In step with the input: output m belongs to input time m * down / up, and n inputs give
    /// exactly ceil(n * up / down) outputs. The filter's delay is taken out. For playing tracks.
    Aligned,
    /// The whole response, delay and tail included. For measuring, or for overlapping two streams.
    Whole,
}

/// How a stage is run.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Run {
    /// Whatever [`crate::cost`] expects to be faster.
    Auto,
    Direct,
    /// Overlap-save, unless its tables would be out of all proportion to the filter.
    Transform,
}

#[derive(Clone, Copy, Debug)]
pub struct Options {
    pub timing: Timing,
    pub run: Run,
    /// The most input samples a transform may wait for before it gives output. `None`: 65536, or a
    /// quarter of the filter's span if that is more. Files need no limit; for a live source set one
    /// (about 4096), which costs time per sample.
    pub max_block: Option<usize>,
}

impl Default for Options {
    fn default() -> Self {
        Options { timing: Timing::Aligned, run: Run::Auto, max_block: None }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PlanError {
    /// No filter, no taps, or a ratio with a zero in it.
    Empty,
    /// A tap is out of range, the centre is invalid or the combined dimensions overflow.
    BadTaps,
    /// The design does not offer this pair of rates.
    NotOffered { source_hz: u32, output_hz: u32 },
}

impl std::fmt::Display for PlanError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PlanError::Empty => write!(f, "the filter is empty or its ratio has a zero in it"),
            PlanError::BadTaps => write!(f, "filter taps, centre or combined dimensions out of range"),
            PlanError::NotOffered { source_hz, output_hz } => write!(f, "the filter is not offered from {source_hz} to {output_hz} Hz"),
        }
    }
}

impl std::error::Error for PlanError {}

enum Tables {
    Direct(Arc<DirectPlan>),
    Transform(Arc<TransformPlan>),
}

/// Everything about a conversion that all channels share: tables, alignment, lengths.
pub struct Plan {
    tables: Vec<Tables>,
    methods: Vec<Method>,
    /// Ratio and tap count of every stage.
    stages: Vec<(Ratio, usize)>,
    total: Ratio,
    timing: Timing,
    skip: u64,
    ahead: usize,
    delay: f64,
}

impl Plan {
    /// Prepares `chain[0]`, then `chain[1]` on its output, and so on. One filter is the usual case.
    pub fn new(chain: &[&Fir], options: &Options) -> Result<Arc<Plan>, PlanError> {
        if chain.is_empty() {
            return Err(PlanError::Empty);
        }
        let cpu = Cpu::detect();
        let (mut tables, mut methods, mut stages) = (Vec::new(), Vec::new(), Vec::new());
        let mut total = Ratio { up: 1, down: 1 };
        let mut delay = 0.0;
        let mut ahead = 0;
        for fir in chain {
            if fir.taps.is_empty() || fir.up == 0 || fir.down == 0 {
                return Err(PlanError::Empty);
            }
            // SOURCE: own | resampling-notes.md "Plan limits". Same upper limit as the adjustable engine.
            if !fir.taps.iter().all(|t| t.abs() < 1e100) || !(0.0..fir.taps.len() as f64).contains(&fir.centre) {
                return Err(PlanError::BadTaps);
            }
            let (up, down) = (fir.up as usize, fir.down as usize);
            // SOURCE: own | resampling-notes.md "Plan limits". Refuse unrepresentable phase banks before padding.
            const MAX_PHASES: usize = 1 << 24;
            let ratio = Ratio::new(up, down);
            if ratio.up > MAX_PHASES || ratio.down > MAX_PHASES {
                return Err(PlanError::BadTaps);
            }
            // Aligned: zeros in front of the taps bring the centre onto the output grid, so that a
            // whole number of outputs can be dropped instead of a fraction.
            // SOURCE: own | docs/dsp/resampling.md "Exact time"
            let lead = match options.timing {
                Timing::Aligned => (-((delay * up as f64 + fir.centre).round() as i64)).rem_euclid(down as i64) as usize,
                Timing::Whole => 0,
            };
            delay = (delay * up as f64 + fir.centre + lead as f64) / down as f64;

            // a common factor of up and down means that only every g-th tap is ever used
            let g = up / ratio.up;
            // SOURCE: own | docs/dsp/resampling.md "Garbage in": a clean input times such a tap is never denormal
            let tiny = |t: f64| if t.abs() < 1e-200 { 0.0 } else { t };
            // SOURCE: common | sample the padded vector directly on the reduced polyphase grid
            let taps: Vec<f64> = (0..lead + fir.taps.len()).step_by(g)
                .map(|i| if i < lead { 0.0 } else { tiny(fir.taps[i - lead]) }).collect();

            let method = cost::choose(taps.len(), ratio, options);
            tables.push(match method {
                Method::Rows | Method::Tiles => Tables::Direct(Arc::new(DirectPlan::new(&taps, ratio, method == Method::Tiles, cpu))),
                Method::Blocks(shape) => Tables::Transform(Arc::new(TransformPlan::new(&taps, ratio, shape, cpu))),
            });
            methods.push(method);
            stages.push((ratio, taps.len()));
            // SOURCE: own | resampling-notes.md "One output clock". Propagate the bound on early results.
            ahead = ratio.outputs(ahead);
            if options.timing == Timing::Whole {
                ahead += ratio.up.saturating_sub(taps.len()).div_ceil(ratio.down) as u64;
            } else if ratio.down > 1 && stages.len() < chain.len() {
                ahead += 1;
            }
            total = Ratio::new(total.up.checked_mul(ratio.up).ok_or(PlanError::BadTaps)?,
                               total.down.checked_mul(ratio.down).ok_or(PlanError::BadTaps)?);
            // SOURCE: own | resampling-notes.md "Plan limits". Bound intermediate channel buffers.
            if ahead > MAX_PHASES as u64 || !delay.is_finite() || delay > u64::MAX as f64 {
                return Err(PlanError::BadTaps);
            }
        }
        // SOURCE: own | resampling-notes.md "Plan limits". Avoid a giant intermediate from compounded ratios.
        let mut room = CHUNK as u64;
        for ((ratio, _), method) in stages.iter().zip(&methods).take(stages.len() - 1) {
            room = match method {
                Method::Blocks(shape) => ratio.outputs(room.next_multiple_of(shape.hop as u64)),
                _ => ratio.outputs(room) + 1,
            };
            if room > 1 << 26 {
                return Err(PlanError::BadTaps);
            }
        }
        let skip = if options.timing == Timing::Aligned { delay.round() } else { 0.0 };
        Ok(Arc::new(Plan { tables, methods, stages, total, timing: options.timing, ahead: ahead as usize, skip: skip as u64, delay: delay - skip }))
    }

    /// A fresh channel. Allocates; nothing it does afterwards does.
    pub fn channel(self: &Arc<Self>) -> Channel {
        let stages: Vec<Box<dyn Stage>> = self
            .tables
            .iter()
            .map(|t| match t {
                Tables::Direct(p) => Box::new(Direct::new(p.clone())) as Box<dyn Stage>,
                Tables::Transform(p) => Box::new(Transform::new(p.clone())),
            })
            .collect();
        let mut room = CHUNK;
        let between = stages[..stages.len() - 1]
            .iter()
            .map(|s| {
                room = s.max_output(room);
                Vec::with_capacity(room)
            })
            .collect();
        Channel { plan: self.clone(), stages, between, early: VecDeque::with_capacity(self.ahead), taken: 0, given: 0, skip_left: self.skip }
    }

    pub fn ratio(&self) -> Ratio {
        self.total
    }

    pub fn timing(&self) -> Timing {
        self.timing
    }

    /// How each stage is run.
    pub fn methods(&self) -> &[Method] {
        &self.methods
    }

    /// Exact number of outputs for a stream of `inputs` samples, flush included. Also tells at which
    /// output a track begins that was fed after `inputs` samples of earlier ones.
    pub fn total_output(&self, inputs: u64) -> u64 {
        match self.timing {
            Timing::Aligned => self.total.outputs(inputs),
            Timing::Whole => self.stages.iter().fold(inputs, |n, &(ratio, taps)| {
                if n == 0 { 0 } else { ((n - 1) as u128 * ratio.up as u128 + taps as u128).div_ceil(ratio.down as u128) as u64 }
            }),
        }
    }
}

/// Inputs handled at once; bounds the buffers between stages.
// SOURCE: own | docs/dsp/resampling.md "Direct running"
pub(crate) const CHUNK: usize = 1024;

/// One channel of a conversion. See [`Resampler`].
pub struct Channel {
    plan: Arc<Plan>,
    stages: Vec<Box<dyn Stage>>,
    between: Vec<Vec<f64>>,
    early: VecDeque<f64>,
    taken: u64,
    given: u64,
    skip_left: u64,
}

impl Channel {
    /// Room `flush` needs in its output to be sure not to allocate.
    pub fn max_flush(&self) -> usize {
        let tail = self.plan.total_output(1).max(self.plan.skip) as usize;
        tail + 2 * self.max_output(CHUNK)
    }

    fn run(&mut self, input: &[f64], output: &mut Vec<f64>) {
        let start = output.len();
        let last = self.stages.len() - 1;
        for i in 0..=last {
            let (before, after) = self.between.split_at_mut(i);
            let source = if i == 0 { input } else { before[i - 1].as_slice() };
            if i == last {
                self.stages[i].push(source, output);
            } else {
                after[0].clear();
                self.stages[i].push(source, &mut after[0]);
            }
        }
        let drop = self.skip_left.min((output.len() - start) as u64);
        if drop > 0 {
            output.drain(start..start + drop as usize);
            self.skip_left -= drop;
        }
        self.given += (output.len() - start) as u64;
    }
}

impl Resampler for Channel {
    fn process(&mut self, input: &[f64], output: &mut Vec<f64>) {
        for chunk in input.chunks(CHUNK) {
            self.taken += chunk.len() as u64;
            if self.plan.ahead == 0 {
                self.run(chunk, output);
                continue;
            }
            // SOURCE: own | resampling-notes.md "One output clock". Retain values at times not yet in the stream.
            let due = self.plan.total_output(self.taken);
            let n = self.early.len().min((due - self.given) as usize);
            output.extend(self.early.drain(..n));
            self.given += n as u64;
            self.run(chunk, output);
            if self.given > due {
                let from = output.len() - (self.given - due) as usize;
                self.early.extend(output.drain(from..));
                self.given = due;
            }
        }
    }

    /// Writes what is still owed for the inputs so far, then resets: the next `process` begins a new
    /// stream. Between tracks of one rate that belong together, do not call it: just go on feeding.
    fn flush(&mut self, output: &mut Vec<f64>) {
        let owed = self.plan.total_output(self.taken).max(self.given);
        while self.given < owed {
            self.run(&[0.0; CHUNK], output);
        }
        output.truncate(output.len() - (self.given - owed) as usize);
        self.reset();
    }

    fn reset(&mut self) {
        self.stages.iter_mut().for_each(|s| s.reset());
        self.early.clear();
        self.taken = 0;
        self.given = 0;
        self.skip_left = self.plan.skip;
    }

    fn max_output(&self, input_len: usize) -> usize {
        self.plan.ahead + self.stages.iter().fold(input_len, |n, s| s.max_output(n))
    }

    /// Aligned: what is left after whole samples were taken out, 0 when the centre is a whole tap.
    fn delay(&self) -> f64 {
        self.plan.delay
    }
}
