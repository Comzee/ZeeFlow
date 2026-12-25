// SPDX-License-Identifier: MIT
//! The running part of both shapers.
//!
//! In steps of the output word, with H the filter on past errors:
//!
//! ```text
//! wanted = music * scale + lift + what H makes of all earlier errors
//! word   = round(wanted + dither)          dither: evenly spread, exactly one step wide
//! error  = word - wanted                   so that  word = music * scale + lift + (1 + H) * error
//! ```
//!
//! **Why one step of dither is enough here.** Rounding with this dither goes up or down so that the mean is exactly `wanted`, whatever `wanted`
//! is. So the mean of each error is 0 for any music and any past: the error has no distortion in it and is not related to the errors
//! before, which makes its spectrum flat. Only its power depends on where `wanted` lies between two words, and there the filter's own memory of
//! past errors spreads it: the power stays at 1/6 step^2 (tests/noise.rs). Triangular dither makes 1/4, 1.8 dB more, at every frequency.
//!
//! **Where that is not enough.** A constant that lands on a whole step lets the loop come to rest: below 100 kHz at once, at 176.4 and 352.8 kHz
//! after a while by chance. The noise then goes away and comes back with the music. A second even dither, [`second`] steps wide, keeps it going.
//!
//! **Why no word ever clips.** No error is larger than one step and half the second dither, so no word is farther from `music * scale + lift` than
//! that times `reach`, the sum of the sizes of the filter's impulse response. `scale` leaves that much room.

use crate::shapes::{SHAPES, Shape};
use dsp_api::Quantiser;
use dsp_dither::dither::Xoshiro;

/// The two choices.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// No direct current.
    Quiet,
    /// The music runs [`lift`] above the middle of the scale.
    Lifted,
}

impl Kind {
    /// The name in the config file.
    pub fn name(self) -> &'static str {
        match self {
            Kind::Quiet => "ladder-quiet",
            Kind::Lifted => "ladder-lifted",
        }
    }
}

/// How far the music is lifted, as a part of full scale: 0.13 %, or -57.7 dB.
///
/// 4/3 of 2^-10. A tone of -60 dBFS stays above the middle, and in binary the place is ...0101: no large switch of the ladder is nearer than a
/// third of its own weight, so quieter music moves smaller switches only. [`place`] says where exactly.
// SOURCE: public | moving a ladder's quiet music off its main switch by a small constant: Philips SAA7220 for the TDA1541A, 1980s, -63 dB,
//         as told in docs/research/dsp/08-dac-architecture/r2r-ladder-dacs.md section 4b
// SOURCE: own | the size: design/ladder.py lift
pub const LIFT: f64 = 4.0 / 3.0 / 1024.0;

/// The lift for words of so many bits. More than 20 bits are for a DAC that is straight, and there the program keeps each word within 0.1 % of
/// full scale of the music (zeeflow-host/tests/parts.rs): half the lift, for music below -64 dBFS.
pub fn lift(bits: u32) -> f64 {
    if bits > 20 { LIFT / 2.0 } else { LIFT }
}

/// The lift in steps of the word: one above a multiple of 8. There the noise itself turns the lowest four switches over all the time, whether music
/// plays or not, and the charge they leave is steadier. The rule was the best of twelve places at each of 16 to 20 bits: at 705.6 kHz the
/// loudest harmonic over all levels of a tone falls by 3.5 dB.
// SOURCE: own | design/ladder.py place
fn place(bits: u32) -> f64 {
    (lift(bits) * (1u64 << (bits - 1)) as f64 / 8.0).floor() * 8.0 + 1.0
}

/// A constant part of a step for both kinds. With exactly nothing to add, music that rests on a whole step would leave nothing to round,
/// and the noise would come and go; away from whole steps it is steady.
// SOURCE: own | the golden section, the number farthest from simple fractions
const REST: f64 = 0.381_966_011_250_105;

/// Width of the second dither in steps. A quarter adds 0.13 dB of noise and leaves 0.8 dB of movement at 44.1 kHz and 0.2 dB at 88.2 kHz; a
/// sixteenth adds 0.01 dB, and from 176.4 kHz on, where the filter remembers longer, it leaves 0.03 dB.
// SOURCE: own | below 100 kHz an eighth leaves 1.5 dB of movement and a half costs 0.5 dB: design/rest.py
fn second(rate_hz: u32) -> f64 {
    if rate_hz < 100_000 { 0.25 } else { 0.0625 }
}

/// Below this the input counts as digital silence: -180 dBFS, under the last bit of a 24-bit file and over the rounding of 64-bit numbers.
const SILENT: f64 = 1e-9;
/// The lift goes back to nothing after this much digital silence, and takes this long to come and to go.
// SOURCE: own | design/ladder.py ramp: 50 ms stay 35 dB under the threshold of hearing at 110 dB SPL full scale, a hard step is 11 dB over it
const HOLD_S: f64 = 0.1;
const RAMP_S: f64 = 0.05;

const STAGES: usize = 4;

/// One channel.
pub struct Shaper {
    shape: &'static Shape,
    bits: u32,
    scale: f64,
    lift: f64,
    hold: u32,
    ramp: u32,
    second: f64,
    start: Xoshiro,
    now: State,
}

#[derive(Clone, Copy)]
struct State {
    random: Xoshiro,
    memory: [[f64; 2]; STAGES],
    /// Samples of digital silence so far, up to `hold`.
    silent: u32,
    /// How far up the ramp, 0 to `ramp`.
    up: u32,
    /// On the way down. It goes all the way, whatever the music does: to turn half way would be a corner, 20 dB louder than the ramp.
    falls: bool,
}

impl Shaper {
    /// `None` if `bits` is not 16 to 32 or there is no filter for the rate.
    pub fn new(kind: Kind, rate_hz: u32, bits: u32, seed: u64, channel: u32) -> Option<Self> {
        let shape = SHAPES.iter().find(|s| s.rate_hz == rate_hz)?;
        if !(16..=32).contains(&bits) {
            return None;
        }
        let full_scale = (1u64 << (bits - 1)) as f64;
        let lift = if kind == Kind::Lifted { place(bits) } else { 0.0 } + REST;
        let samples = |seconds: f64| (seconds * rate_hz as f64) as u32;
        let (hold, ramp, start) = (samples(HOLD_S), samples(RAMP_S), Xoshiro::new(seed, channel));
        let second = second(rate_hz);
        let scale = full_scale - 1.0 - (lift + shape.reach * (1.0 + second / 2.0)).ceil();
        Some(Shaper { shape, bits, scale, lift, hold, ramp, second, start, now: State::at_rest(start, hold) })
    }
}

impl State {
    fn at_rest(random: Xoshiro, hold: u32) -> State {
        State { random, memory: [[0.0; 2]; STAGES], silent: hold, up: 0, falls: false }
    }

    /// Even, one step wide, plus even, `second` steps wide.
    // SOURCE: own | the first takes the upper 53 bits of a random word, the second the lower 11, which are independent of them
    #[inline(always)]
    fn dither(&mut self, second: f64) -> f64 {
        let word = self.random.next();
        ((word >> 11) as f64 * (1.0 / (1u64 << 53) as f64) - 0.5) + second * ((word & 2047) as f64 * (1.0 / 2048.0) - 2047.0 / 4096.0)
    }

    // SOURCE: own | each section passes the present value unchanged, so what is owed now is the sum of the first memories (dsp-dither/src/requantiser.rs)
    #[inline(always)]
    fn owed(&self) -> f64 {
        (self.memory[0][0] + self.memory[1][0]) + (self.memory[2][0] + self.memory[3][0])
    }

    // SOURCE: common | transposed direct form II
    #[inline(always)]
    fn push(&mut self, shape: &Shape, error: f64) {
        let mut v = error;
        for ((b, a), m) in shape.b.iter().zip(&shape.a).zip(&mut self.memory) {
            let out = v + m[0];
            m[0] = b[0] * v - a[0] * out + m[1];
            m[1] = b[1] * v - a[1] * out;
            v = out;
        }
    }
}

impl Quantiser for Shaper {
    fn process(&mut self, input: &[f64], output: &mut [i32]) {
        let mut state = self.now; // a local copy stays in registers
        let (shape, shift) = (self.shape, 32 - self.bits);
        let (low, high) = (-((1u64 << (self.bits - 1)) as f64), (1u64 << (self.bits - 1)) as f64 - 1.0);
        for (&x, out) in input.iter().zip(output) {
            // SOURCE: own | a little over full scale is full scale; what is no number, or cannot be music, is silence
            let x = if x.abs() <= 2.0 { x.clamp(-1.0, 1.0) } else { 0.0 };
            state.silent = if x.abs() < SILENT { (state.silent + 1).min(self.hold) } else { 0 };
            let still = state.silent == self.hold;
            if state.falls {
                state.up -= 1;
                state.falls = state.up > 0;
                if still && state.up == 0 {
                    state.memory = [[0.0; 2]; STAGES];
                }
            } else if still && state.up == self.ramp {
                (state.up, state.falls) = (state.up - 1, true);
            } else if !still || state.up > 0 {
                state.up = (state.up + 1).min(self.ramp);
            }
            if still && state.up == 0 {
                *out = 0;
                continue;
            }
            let lift = if state.up == self.ramp { self.lift } else { self.lift * smooth(state.up as f64 / self.ramp as f64) };
            let wanted = x * self.scale + lift + state.owed();
            let word = round(wanted + state.dither(self.second));
            state.push(shape, word - wanted);
            // Never needed: see "Why no word ever clips". A second lock on the door.
            *out = (word.clamp(low, high) as i32) << shift;
        }
        self.now = state;
    }

    fn reset(&mut self) {
        self.now = State::at_rest(self.start, self.hold);
    }

    fn bits(&self) -> u32 {
        self.bits
    }

    fn lifts(&self) -> bool {
        self.lift != REST // that is less than half a step, under the noise
    }

    fn settle(&self) -> usize {
        if !self.lifts() {
            return 0;
        }
        let State { silent, up, falls, .. } = self.now;
        let (left, ramp) = (self.hold - silent, self.ramp);
        // Down, up again, and down for good; or up, and down.
        let samples = match (falls, up) {
            (false, 0) if left == 0 => 0,
            (true, _) if left <= up => up,
            (true, _) => left.max(up + ramp + 1) - 1 + ramp,
            (false, _) => left.max(ramp - up + 1) - 1 + ramp,
        };
        samples as usize
    }
}

/// From 0 to 1 with no corner: slope and bend are 0 at both ends.
// SOURCE: common | the polynomial 6t^5 - 15t^4 + 10t^3
#[inline(always)]
fn smooth(t: f64) -> f64 {
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

/// To the nearest whole number, halves to even, for |v| below 2^51.
// SOURCE: common | adding and subtracting 1.5 * 2^52; it needs no function call on any processor
#[inline(always)]
fn round(v: f64) -> f64 {
    const SHIFT: f64 = 6_755_399_441_055_744.0;
    (v + SHIFT) - SHIFT
}
