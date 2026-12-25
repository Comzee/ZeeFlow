// SPDX-License-Identifier: MIT
//! The running part: error feedback with 16 taps that may move.
//!
//! ```text
//! owed  = h1 * error[-1] + ... + h16 * error[-16]
//! word  = round(x + owed + dither)
//! error = word - x - owed                 so that  word = x + error + owed
//! ```
//!
//! There is no memory but the last 16 errors, each at most 1.5 steps. So whatever the taps do, the word is within 1.5 * (1 + sum |h|) steps of
//! the music, and a change of the taps leaves nothing behind that could ring or run away.

use crate::listener::{Listener, Tables};
use crate::solve::ORDER;
use crate::Mode;
use dsp_api::Quantiser;
use dsp_dither::dither::{Dither, Tri, Xoshiro};
use std::sync::Arc;

/// Room for errors: they are written downwards, and moved back up when the room is used up.
const ROOM: usize = 256;

/// One channel.
pub struct Shaper {
    bits: u32,
    full_scale: f64,
    /// Whether steps lost at full scale are given back on the same crest.
    restore: bool,
    carry: i8,
    start: Tri,
    dither: Tri,
    errors: [f64; ROOM],
    newest: usize,
    tables: Arc<Tables>,
    listener: Option<Listener>,
    taps: [f64; ORDER],
    /// Where the taps go in this hop, and how far with each sample.
    goal: [f64; ORDER],
    glide: [f64; ORDER],
    /// Samples left in this hop.
    left: usize,
}

impl Shaper {
    /// As [`quantiser`](crate::quantiser), with a look at the filter.
    pub fn new(mode: Mode, rate_hz: u32, bits: u32, seed: u64, channel: u32) -> Option<Shaper> {
        if !(16..=32).contains(&bits) {
            return None;
        }
        Some(Shaper::with(Arc::new(Tables::new(rate_hz)?), mode, bits, seed, channel))
    }

    pub(crate) fn with(tables: Arc<Tables>, mode: Mode, bits: u32, seed: u64, channel: u32) -> Shaper {
        // SOURCE: public | triangular dither in the loop, one stream for each channel: see dsp-dither
        let dither = Tri(Xoshiro::new(seed, channel));
        Shaper {
            bits,
            full_scale: (1u64 << (bits - 1)) as f64,
            // SOURCE: research | docs/dsp/dither-notes.md "Clipped crests": the same rule as every shaper of dsp-dither
            restore: tables.rate_hz >= 176_400,
            carry: 0,
            start: dither,
            dither,
            errors: [0.0; ROOM],
            newest: ROOM - ORDER,
            taps: tables.rest,
            goal: tables.rest,
            glide: [0.0; ORDER],
            left: 0,
            listener: (mode == Mode::Music).then(|| Listener::new(tables.clone())),
            tables,
        }
    }

    /// The taps h1 to h16 as they were for the last sample.
    pub fn filter(&self) -> [f64; ORDER] {
        self.taps
    }

    /// Samples from one look at the music to the next.
    pub fn hop(&self) -> usize {
        self.tables.hop
    }

    /// At most a hop, in which the taps move in a straight line.
    fn run(&mut self, input: &[f64], output: &mut [i32]) {
        // Local copies stay in registers.
        let (mut taps, glide, full_scale) = (self.taps, self.glide, self.full_scale);
        let (mut dither, mut newest, mut carry) = (self.dither, self.newest, self.carry);
        for (&x, out) in input.iter().zip(output) {
            // SOURCE: own | a little over full scale is full scale; what is no number, or cannot be music, is silence, for the listener too
            let x = if x.abs() <= 2.0 { x.clamp(-1.0, 1.0) } else { 0.0 };
            if let Some(l) = &mut self.listener {
                l.hear(x);
                taps.iter_mut().zip(&glide).for_each(|(t, g)| *t += g);
            }
            let x = x * full_scale;
            let owed = dot(&taps, self.errors[newest..].first_chunk().expect("the newest 16 are in the room"));
            let word = round(x + owed + dither.next());
            if newest == 0 {
                self.errors.copy_within(..ORDER, ROOM - ORDER);
                newest = ROOM - ORDER;
            }
            newest -= 1;
            self.errors[newest] = word - x - owed;

            let mut wanted = word;
            if carry != 0 {
                let adjusted = word + carry as f64;
                if x.abs() >= 0.5 * full_scale && x * carry as f64 > 0.0 && (adjusted - x).abs() <= 16.5 {
                    wanted = adjusted;
                }
            }
            let clipped = wanted.clamp(-full_scale, full_scale - 1.0);
            carry = if clipped != wanted && self.restore { ((wanted - clipped) as i8).clamp(-4, 4) } else { 0 };
            *out = (clipped as i32) << (32 - self.bits);
        }
        (self.taps, self.dither, self.newest, self.carry) = (taps, dither, newest, carry);
    }
}

impl Quantiser for Shaper {
    fn process(&mut self, input: &[f64], output: &mut [i32]) {
        let count = input.len().min(output.len());
        if self.listener.is_none() {
            return self.run(&input[..count], &mut output[..count]);
        }
        let mut done = 0;
        while done < count {
            if self.left == 0 {
                self.left = self.tables.hop;
                self.taps = self.goal; // no rounding adds up
                if let Some(l) = &mut self.listener {
                    self.goal = l.filter();
                }
                self.glide = std::array::from_fn(|i| (self.goal[i] - self.taps[i]) / self.tables.hop as f64);
            }
            let to = count.min(done + self.left);
            self.run(&input[done..to], &mut output[done..to]);
            self.left -= to - done;
            done = to;
        }
    }

    fn reset(&mut self) {
        self.carry = 0;
        self.dither = self.start;
        self.errors = [0.0; ROOM];
        self.newest = ROOM - ORDER;
        (self.taps, self.goal, self.glide, self.left) = (self.tables.rest, self.tables.rest, [0.0; ORDER], 0);
        if let Some(l) = &mut self.listener {
            l.reset();
        }
    }

    fn bits(&self) -> u32 {
        self.bits
    }
}

/// In an order that a compiler can turn into vector instructions, and that gives the same digits without them.
#[inline(always)]
fn dot(a: &[f64; ORDER], b: &[f64; ORDER]) -> f64 {
    let mut lanes = [0.0; 4];
    for (a, b) in a.as_chunks::<4>().0.iter().zip(b.as_chunks::<4>().0) {
        for i in 0..4 {
            lanes[i] += a[i] * b[i];
        }
    }
    (lanes[0] + lanes[1]) + (lanes[2] + lanes[3])
}

/// To the nearest whole number, halves to even, for |v| below 2^51.
// SOURCE: common | adding and subtracting 1.5 * 2^52
#[inline(always)]
fn round(v: f64) -> f64 {
    const SHIFT: f64 = 6_755_399_441_055_744.0;
    (v + SHIFT) - SHIFT
}
