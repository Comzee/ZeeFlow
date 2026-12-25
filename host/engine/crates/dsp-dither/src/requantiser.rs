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
    carry: i8,
    restore: bool,
    full_scale: f64,
    // SOURCE: own | reset only needs the initial generator. Filter coefficients never change and memories start at zero.
    start: D,
    now: State<D, N>,
}

#[derive(Clone, Copy)]
struct State<D, const N: usize> {
    dither: D,
    filter: [Section; N],
    memory: [[f64; 2]; N],
}

impl<D: Dither + 'static, const N: usize> Requantiser<D, N> {
    pub(crate) fn boxed(bits: u32, rate_hz: u32, dither: D, filter: [Section; N]) -> Box<dyn Quantiser> {
        let start = State { dither, filter, memory: [[0.0; 2]; N] };
        // SOURCE: own | docs/dsp/dither-notes.md "Clipped crests". At lower rates little is gained in the audio band.
        let restore = N > 0 && rate_hz >= 176_400;
        Box::new(Requantiser { bits, carry: 0, restore, full_scale: (1u64 << (bits - 1)) as f64, start: dither, now: start })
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
        let mut carry = self.carry;
        let mut state = self.now; // a local copy stays in registers
        for (&x, out) in input.iter().zip(output) {
            // SOURCE: own | NaN counts as silence, anything beyond full scale as full scale
            let x = if x.is_nan() { 0.0 } else { x.clamp(-1.0, 1.0) } * self.full_scale;
            let owed = state.owed();
            let word = round(x + owed + state.dither.next());
            state.push(word - x - owed);
            // SOURCE: own | docs/dsp/dither.md "The loop": clip only the output, so that the loop never winds up
            // SOURCE: own | docs/dsp/dither-notes.md "Clipped crests". Return at most four lost steps on the same crest.
            let clipped = if N > 0 {
                clip_crest(word, x, self.full_scale, self.restore, &mut carry)
            } else {
                word.clamp(-self.full_scale, self.full_scale - 1.0)
            };
            *out = (clipped as i32) << (32 - self.bits);
        }
        self.carry = carry;
        self.now = state;
    }

    fn reset(&mut self) {
        self.carry = 0;
        self.now.dither = self.start;
        self.now.memory = [[0.0; 2]; N];
    }

    fn bits(&self) -> u32 {
        self.bits
    }
}

/// Clip outside the loop. With room on the next sample of the same crest,
/// return at most four lost steps. See docs/dsp/dither-notes.md.
#[inline(always)]
pub(crate) fn clip_crest(word: f64, x: f64, scale: f64, restore: bool, carry: &mut i8) -> f64 {
    let mut wanted = word;
    if *carry != 0 {
        let adjusted = word + *carry as f64;
        if x.abs() >= 0.5 * scale && x * *carry as f64 > 0.0 && (adjusted - x).abs() <= 16.5 {
            wanted = adjusted;
        }
    }
    let clipped = wanted.clamp(-scale, scale - 1.0);
    *carry = if clipped != wanted && restore { ((wanted - clipped) as i8).clamp(-4, 4) } else { 0 };
    clipped
}

/// To the nearest whole number, halves to even, for |v| below 2^51.
// SOURCE: common | adding and subtracting 1.5 * 2^52; it needs no function call on any processor
#[inline(always)]
pub(crate) fn round(v: f64) -> f64 {
    const SHIFT: f64 = 6_755_399_441_055_744.0;
    (v + SHIFT) - SHIFT
}
