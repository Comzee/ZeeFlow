// SPDX-License-Identifier: MIT
//! The running part: one loop for every mode.

use dsp_api::Quantiser;
use crate::design::Section;
use crate::dither::Dither;

/// Rounds one channel to words of `bits` bits, with dither `D` and an error filter of `N` sections.
///
/// In steps of the output word, with H the error filter:
///
/// ```text
/// owed = what H makes of all earlier errors
/// word = round(x + owed + dither)
/// error = word - x - owed                 so that  word = x + H * error
/// ```
///
/// The signal passes with a gain of exactly 1; only the error is filtered. The error never exceeds 1/2 step plus the dither, and
/// H is stable, so the loop cannot run away, whatever comes in.
// SOURCE: public | C. C. Cutler, US patent 2,927,962, filed 1954, granted 1960: error feedback around a quantiser
//         (cited in docs/research/dsp/06-dither-noise-shaping/noise-shaping-theory-and-limits.md section 8)
pub struct Requantiser<D, const N: usize> {
    bits: u32,
    full_scale: f64,
    start: State<D, N>,
    now: State<D, N>,
}

#[derive(Clone, Copy)]
struct State<D, const N: usize> {
    dither: D,
    filter: [Section; N],
    memory: [[f64; 2]; N],
}

impl<D: Dither + 'static, const N: usize> Requantiser<D, N> {
    pub(crate) fn boxed(bits: u32, dither: D, filter: [Section; N]) -> Box<dyn Quantiser> {
        let start = State { dither, filter, memory: [[0.0; 2]; N] };
        Box::new(Requantiser { bits, full_scale: (1u64 << (bits - 1)) as f64, start, now: start })
    }
}

impl<D, const N: usize> State<D, N> {
    /// In a chain of sections that all pass the present value unchanged, the past contributes the sum of the first memories.
    // SOURCE: own | each section is monic, so its output now is its input now plus its first memory; docs/dsp/dither.md "The loop"
    #[inline(always)]
    fn owed(&self) -> f64 {
        self.memory.iter().map(|m| m[0]).sum()
    }

    // SOURCE: common | transposed direct form II
    #[inline(always)]
    fn push(&mut self, error: f64) {
        let mut v = error;
        for (Section { b, a }, m) in self.filter.iter().zip(&mut self.memory) {
            let out = v + m[0];
            m[0] = b[0] * v - a[0] * out + m[1];
            m[1] = b[1] * v - a[1] * out;
            v = out;
        }
    }
}

impl<D: Dither, const N: usize> Quantiser for Requantiser<D, N> {
    fn process(&mut self, input: &[f64], output: &mut [i32]) {
        let mut state = self.now; // a local copy stays in registers
        for (&x, out) in input.iter().zip(output) {
            // SOURCE: own | NaN counts as silence, anything beyond full scale as full scale
            let x = if x.is_nan() { 0.0 } else { x.clamp(-1.0, 1.0) } * self.full_scale;
            let owed = state.owed();
            let word = round(x + owed + state.dither.next());
            state.push(word - x - owed);
            // SOURCE: own | docs/dsp/dither.md "The loop": clip only the output, so that the loop never winds up
            *out = (word.clamp(-self.full_scale, self.full_scale - 1.0) as i32) << (32 - self.bits);
        }
        self.now = state;
    }

    fn reset(&mut self) {
        self.now = self.start;
    }

    fn bits(&self) -> u32 {
        self.bits
    }
}

/// To the nearest whole number, halves to even, for |v| below 2^51.
// SOURCE: common | adding and subtracting 1.5 * 2^52; it needs no function call on any processor
#[inline(always)]
fn round(v: f64) -> f64 {
    const SHIFT: f64 = 6_755_399_441_055_744.0;
    (v + SHIFT) - SHIFT
}
