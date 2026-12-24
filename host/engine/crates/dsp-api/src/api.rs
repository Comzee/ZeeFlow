// SPDX-License-Identifier: MIT
//! Shared types of the engine. Any filter + any transform length + any quantiser or modulator.

/// Phase of a filter.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Phase { Linear, Intermediate, Minimum }

/// A finished FIR design for the conversion source rate * up / down.
/// `taps` runs at source rate * up. Full-scale DC in gives full-scale DC out: the taps sum to `up`.
#[derive(Clone, Debug)]
pub struct Fir { pub name: &'static str, pub up: u32, pub down: u32, pub taps: Vec<f64>, pub centre: f64, pub phase: Phase }

/// Something that designs FIRs for a rate pair. Returns None when it does not offer that pair.
pub trait FirDesign { fn name(&self) -> &'static str; fn design(&self, source_hz: u32, output_hz: u32) -> Option<Fir>; }

/// One channel of a rate converter, FIR or not. Output is appended; how much comes out per call may vary, the total may not.
pub trait Resampler: Send {
    fn process(&mut self, input: &[f64], output: &mut Vec<f64>);   // must not allocate if `output` has room for `max_output(input.len())`
    fn flush(&mut self, output: &mut Vec<f64>);                    // the tail, at the end of the music
    fn reset(&mut self);
    fn max_output(&self, input_len: usize) -> usize;
    fn delay(&self) -> f64;                                        // in output samples
}

/// One channel of any same-rate process: volume, equaliser, limiter, clean-up filter.
pub trait Process: Send { fn process(&mut self, block: &mut [f64]); fn reset(&mut self); fn delay(&self) -> usize { 0 } }

/// A same-rate process that must see all channels at once, like a limiter with one gain for both. `process` gets one block per
/// channel, all of one length, in the same order every time. It runs behind every [`Process`], on one thread.
pub trait LinkedProcess: Send { fn process(&mut self, channels: &mut [&mut [f64]]); fn reset(&mut self); fn delay(&self) -> usize { 0 } }

/// One channel of a word-length reducer. Writes whole numbers of `bits` bits, left-justified in i32.
pub trait Quantiser: Send { fn process(&mut self, input: &[f64], output: &mut [i32]); fn reset(&mut self); fn bits(&self) -> u32; }

/// One channel of a DSD modulator. `input` is at the DSD rate; its length is a multiple of 8. `delay`: so many bits come out before
/// the one that belongs to the first sample, a multiple of 32. One that tries several streams of bits needs that to decide.
pub trait Modulator: Send { fn process(&mut self, input: &[f64], output: &mut [u8]); fn reset(&mut self); fn overloads(&self) -> u64; fn delay(&self) -> usize { 0 } }
