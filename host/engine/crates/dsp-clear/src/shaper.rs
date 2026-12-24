// SPDX-License-Identifier: MIT
//! The noise shaper `clear-24`: 24th order, for 705.6 kHz and up.
//!
//! ```text
//! owed  = what the filter makes of all earlier errors
//! word  = round(x + owed + dither)
//! error = x - word
//! ```
//!
//! The filter is a chain of twelve resonators. Each one rings at a frequency where the finished noise shall be nothing, and
//! `owed` is a weighted sum of all their states. Rounding errors inside the chain pass through the resonators behind them, so
//! they are shaped as well, and 64-bit numbers are enough for a floor of -287 dBFS.

use dsp_api::Quantiser;
use dsp_dither::dither::{Dither, Tri, Xoshiro};

const STAGES: usize = 12;

/// One resonator: `a += scale * input - turn * b`, then `b += a`; b is the input of the next. Its frequency is
/// acos(1 - turn / 2) in radians per sample.
struct Stage {
    scale: f64,
    turn: f64,
    /// Its share of what is owed.
    from_a: f64,
    from_b: f64,
}

// SOURCE: own | printed by design/shaper.py
#[rustfmt::skip]
const CHAIN: [Stage; STAGES] = [
    Stage { scale: 0.25, turn: 3.0693895167775973e-06, from_a: 4.105645436190722, from_b: 10.827833848047437 },
    Stage { scale: 1.0, turn: 2.800324771998736e-05, from_a: 7.707865411325115, from_b: 6.077865081912329 },
    Stage { scale: 0.015625, turn: 0.0019662914966179427, from_a: 133.6217980001487, from_b: 41.04746911685432 },
    Stage { scale: 0.0078125, turn: 0.006633921217175389, from_a: 824.9927032717719, from_b: 20.684972667028887 },
    Stage { scale: 0.015625, turn: 0.012785363693249964, from_a: -943.2835484171333, from_b: -299.8657085390537 },
    Stage { scale: 0.015625, turn: 0.015002144986177161, from_a: -1472.7327155514172, from_b: 408.6388309427778 },
    Stage { scale: 0.015625, turn: 0.01636075374873786, from_a: 3727.6465310405056, from_b: -43.63424535233647 },
    Stage { scale: 0.015625, turn: 0.01822879357378806, from_a: -3206.601904876498, from_b: -606.9104891970011 },
    Stage { scale: 0.0078125, turn: 0.019620182627440964, from_a: 723.2575367107219, from_b: 2485.5020825301167 },
    Stage { scale: 0.0078125, turn: 0.024776262899617395, from_a: 11430.227211680389, from_b: -6429.848232910048 },
    Stage { scale: 0.015625, turn: 0.03162623354429467, from_a: -16484.37474098089, from_b: 4869.856999595085 },
    Stage { scale: 0.015625, turn: 0.03162623354429467, from_a: 5636.58772724196, from_b: -913.3451015164728 },
];

const fn column(which: u8) -> [f64; STAGES] {
    let (mut out, mut i) = ([0.0; STAGES], 0);
    while i < STAGES {
        let s = &CHAIN[i];
        out[i] = match which { 0 => s.scale, 1 => s.turn, 2 => s.from_a, _ => s.from_b };
        i += 1;
    }
    out
}
const SCALE: [f64; STAGES] = column(0);
const TURN: [f64; STAGES] = column(1);
const FROM_A: [f64; STAGES] = column(2);
const FROM_B: [f64; STAGES] = column(3);

/// Steps of the word kept free above full scale. The music is scaled down by them, so a word never clips and the shaping holds up
/// to and at 0 dBFS. With 24 bits that is 0.00002 dB.
// SOURCE: own | the largest distance of a word from the music, 1.5 steps times the sum of the filter's impulse response, is 20.2 steps
pub const HEAD: f64 = 23.0;

/// Below this rate the noise it moves up would lie in the audio band.
pub const LOWEST_RATE: u32 = 705_600;

/// One channel.
pub struct Clear24 {
    bits: u32,
    seed: (u64, u32),
    state: State,
    fast: bool,
}

#[derive(Clone, Copy)]
struct State {
    a: [f64; STAGES],
    b: [f64; STAGES],
    dither: Tri,
}

impl State {
    fn new((seed, channel): (u64, u32)) -> State {
        State { a: [0.0; STAGES], b: [0.0; STAGES], dither: Tri(Xoshiro::new(seed, channel)) }
    }
}

impl Clear24 {
    /// `None` below 705.6 kHz, or if `bits` is not 16 to 32. Channels of one `seed` get independent dither.
    pub fn new(rate_hz: u32, bits: u32, seed: u64, channel: u32) -> Option<Clear24> {
        if rate_hz < LOWEST_RATE || !(16..=32).contains(&bits) {
            return None;
        }
        #[cfg(target_arch = "x86_64")]
        let fast = is_x86_feature_detected!("avx2");
        #[cfg(not(target_arch = "x86_64"))]
        let fast = false;
        Some(Clear24 { bits, seed: (seed, channel), state: State::new((seed, channel)), fast })
    }
}

/// The loop. Only + - * and rounding, in one fixed order: the words are the same on every machine.
#[inline(always)]
fn run(state: &mut State, bits: u32, input: &[f64], output: &mut [i32]) {
    let full_scale = (1u64 << (bits - 1)) as f64 - 1.0 - HEAD;
    let State { mut a, mut b, mut dither } = *state; // local copies stay in registers
    for (&x, out) in input.iter().zip(output) {
        // SOURCE: own | NaN counts as silence, anything beyond full scale as full scale
        let x = if x.is_nan() { 0.0 } else { x.clamp(-1.0, 1.0) } * full_scale;
        let mut share = [0.0; 4];
        for i in 0..STAGES {
            share[i % 4] += FROM_A[i] * a[i] + FROM_B[i] * b[i];
        }
        let owed = (share[0] + share[1]) + (share[2] + share[3]);
        let word = round(x + owed + dither.next());
        let mut from = [x - word; STAGES]; // exact: both are whole multiples of one small step, and close to each other
        from[1..].copy_from_slice(&b[..STAGES - 1]);
        for i in 0..STAGES {
            a[i] = a[i] + SCALE[i] * from[i] - TURN[i] * b[i];
            b[i] += a[i];
        }
        *out = (word as i32) << (32 - bits);
    }
    *state = State { a, b, dither };
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
fn run_avx2(state: &mut State, bits: u32, input: &[f64], output: &mut [i32]) {
    run(state, bits, input, output);
}

impl Quantiser for Clear24 {
    fn process(&mut self, input: &[f64], output: &mut [i32]) {
        #[cfg(target_arch = "x86_64")]
        if self.fast {
            // SAFETY: `new` has asked the processor for AVX2.
            return unsafe { run_avx2(&mut self.state, self.bits, input, output) };
        }
        run(&mut self.state, self.bits, input, output);
    }

    fn reset(&mut self) {
        self.state = State::new(self.seed);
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

/// Power of the noise at `turns` (frequency / rate) against that of the rounding error itself, by the formula of the chain.
/// 0 to 1/2; for tests and tables.
pub fn noise_gain(turns: f64) -> f64 {
    // The impulse response of 1 + chain is what one error adds to the words; its spectrum is the shape of the noise.
    let (mut a, mut b) = ([0.0; STAGES], [0.0; STAGES]);
    let (mut re, mut im) = (0.0, 0.0);
    for n in 0..60_000 {
        let owed: f64 = (0..STAGES).map(|i| FROM_A[i] * a[i] + FROM_B[i] * b[i]).sum();
        let out = owed + if n == 0 { 1.0 } else { 0.0 };
        let (s, c) = (std::f64::consts::TAU * (turns * n as f64).fract()).sin_cos();
        re += out * c;
        im -= out * s;
        let mut from = [-out; STAGES];
        from[1..].copy_from_slice(&b[..STAGES - 1]);
        for i in 0..STAGES {
            a[i] = a[i] + SCALE[i] * from[i] - TURN[i] * b[i];
            b[i] += a[i];
        }
    }
    re * re + im * im
}
