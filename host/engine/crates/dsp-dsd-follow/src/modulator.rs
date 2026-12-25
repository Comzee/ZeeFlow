// SPDX-License-Identifier: MIT
//! The running modulator: one byte of DSD at a time.
use crate::chain::{Advance, BLOCK, Chain, Reach, Vec8};
use crate::curve::{Curve, fit};
use crate::shapes::Shape;
use crate::wide::Wide;
use dsp_api::{Kept, Modulator};
use std::sync::Arc;

/// Modulation of a full-scale input, ±1.0: the "0 dB" of SACD.
// SOURCE: public | Philips and Sony, Super Audio CD System Description Part 2 v2.0, 2004, D.2: 0 dB is half of full modulation
pub const FULL_SCALE: f64 = 0.5;

/// The input is held within this modulation, +3.01 dBFS: a sine whose samples just reach full scale can peak that high
/// between them. A one-bit stream cannot follow ±1.
// SOURCE: own | docs/dsp/dsd-follow-notes.md "Overload"
pub const INPUT_LIMIT: f64 = std::f64::consts::FRAC_1_SQRT_2;

/// The envelope falls by this factor per byte: to 1/e in 16384 samples.
// SOURCE: own | docs/dsp/dsd-follow-notes.md "Following the level": anything from 1/2^9 to 1/2^15 does as well; 1/2^7 is too fast for bass at the limit
const RELEASE: f64 = 1.0 - 1.0 / 2048.0;

/// In digital silence a loop can fall into a short pattern, 1010.. or 01101001.., for good: there the quantiser input keeps 0.25 and more away from zero,
/// out of reach of the steady dither. After so many equal bytes in a row, one sample in 256 gets dither of this half-width until the pattern ends. A change of the signal ends it too.
// SOURCE: own | docs/dsp/dsd-follow-notes.md "Dither": the push itself throws the bolder loops now and then, so it must not come while they are awake
const KICK: f64 = 0.4;
const ASLEEP: u32 = 32;

/// Inputs smaller than this, 2^-256 or -1,541 dBFS, count as silence, and the envelope does not fall below it: arithmetic on subnormal numbers takes many times as long.
// SOURCE: own | docs/dsp/dsd-follow-notes.md "Small inputs"
const TINY: f64 = f64::from_bits((1023 - 256) << 52);

/// The modulation of one input sample: half of it, made by taking 1 from the exponent. A multiplication would be slow on a subnormal number even where its result is thrown away.
/// NaN becomes 0 here, before the peak is taken: the vector maximum can lose a clipped sample beside a NaN. Infinities become finite numbers far beyond the limit.
// SOURCE: common | IEEE 754 binary64: 52 bits of fraction below the exponent
// SOURCE: own | docs/dsp/dsd-follow-notes.md "Small inputs"
#[inline(always)]
fn modulation(x: f64) -> f64 {
    const { assert!(FULL_SCALE == 0.5) };
    if (TINY.to_bits()..=f64::INFINITY.to_bits()).contains(&x.abs().to_bits()) { f64::from_bits(x.to_bits() - (1 << 52)) } else { 0.0 }
}

/// The bits taken to come before the first sample: four ones, four zeros.
// SOURCE: common | 0x69, the usual byte for DSD silence
const IDLE: usize = 0b0110_1001;

/// Everything that is worked out before the music starts. Takes some 15 ms and 70 kB; all channels of a stream share one.
pub struct Tables {
    order: usize,
    advance: Advance,
    /// By input level, quiet to loud.
    loops: Vec<Loop>,
}

/// One set of weights as the running code uses it, the limits of the states under it, the bend that keeps its decision straight, and half-widths of the dither:
/// the steady one, and the rare one that wakes the loop up.
struct Loop { reach: Reach, limit: Vec8, curve: Curve, dither: [f64; 2] }

impl Tables {
    /// `compensated`: off only for studies.
    pub fn new(shape: &Shape, compensated: bool) -> Tables {
        let chain = Chain::new(shape.zeros);
        let advance = Advance::new(&chain);
        let make = |(k, (poles, limit)): (usize, (_, Vec8))| {
            let weights = chain.weights(&poles);
            let dither = shape.dither[(k > 0) as usize];
            let curve = if compensated { fit(&chain, &weights, Shape::served(k), dither) } else { [0.0; 4] };
            Loop { reach: Reach::new(&chain, &advance, &weights), limit, curve, dither: [dither, if dither > 0.0 { KICK } else { 0.0 }] }
        };
        let loops = shape.loops().into_iter().enumerate().map(make).collect();
        Tables { order: chain.order, advance, loops }
    }
}

/// One channel.
pub struct Follow {
    tables: Arc<Tables>,
    seed: u64,
    pub(crate) state: State,
}

#[derive(Clone)]
pub(crate) struct State {
    /// The last byte written, and what the filter's states would be if all its bits had been 0 in value, not ±1.
    bits: usize,
    free: Vec8,
    noise: Noise,
    envelope: f64,
    /// Bytes in a row that were like the one before.
    repeated: u32,
    overloaded: bool,
    /// Stretches in which the input was clipped or the states had to be held.
    overloads: u64,
}

impl State {
    fn new(seed: u64, advance: &Advance) -> Self { State { bits: IDLE, free: advance.output_of(IDLE), noise: Noise::new(seed), envelope: 0.0, repeated: 0, overloaded: false, overloads: 0 } }
}

impl Follow {
    /// Channels that play together should get different seeds, so that their noises are independent; the same seed gives the same bits again.
    pub fn new(tables: Arc<Tables>, seed: u64) -> Follow { Follow { state: State::new(seed, &tables.advance), tables, seed } }

    #[inline(always)]
    fn run<W: Wide, const ORDER: usize>(&mut self, input: &[f64], output: &mut [u8]) {
        let t = &*self.tables;
        let mut st = self.state.clone();
        for (block, out) in input.chunks_exact(BLOCK).zip(output) {
            let Some(block) = block.first_chunk() else { break };
            let raw = W::load(&block.map(modulation));
            let input = raw.cleaned(INPUT_LIMIT);
            // NaN is no clipping: it counts as silence
            let clipped = raw.peak() > INPUT_LIMIT;
            let u = input.store();

            // the loop for the present level
            // SOURCE: public | Yu 1992 in A. J. Magrath, "Algorithms and architectures for high resolution sigma-delta converters", PhD thesis, King's College London, 1996, 2.5.1: poles adapted to the input level from a table
            st.envelope = (st.envelope * RELEASE).max(input.peak()).max(TINY);
            let Loop { reach, limit, curve, dither } = &t.loops[Shape::index(st.envelope).min(t.loops.len() - 1)];

            // quantiser inputs of the eight samples, as if their outputs were 0
            let (hi, lo) = (st.bits >> 4, st.bits & 15);
            let rare = dither[(st.repeated >= ASLEEP) as usize];
            // SOURCE: own | docs/dsp/dsd-compensated.md "The compensation"
            let (square, term) = (input.times(input), |k: usize| W::load(&[curve[k]; 8]));
            let bend = input.times(term(0).plus(square.times(term(1).plus(square.times(term(2).plus(square.times(term(3))))))));
            let v = input.plus(bend).plus(W::load(&st.noise.next(dither[0], rare))).plus(combine(&reach.error, &u, BLOCK - 1));
            let mut v = v.plus(combine(&reach.state, &st.free, ORDER)).minus(W::load(&reach.output[0][hi]).plus(W::load(&reach.output[1][lo])));
            let mut x = W::load(&st.free).minus(W::load(&t.advance.output[0][hi]).plus(W::load(&t.advance.output[1][lo])));

            // hold every integrator but the first within what it needs in normal use
            // SOURCE: public | selective clipping, Naus 1991 and Thurston 1994 in Magrath 1996 (as above), 2.5.1: on overload the higher-order sections drop out and the loop goes on at low order
            // SOURCE: own | docs/dsp/dsd-follow-notes.md "Overload": clipping state i is itself noise-shaped to order i, so the first state is left alone
            let (held, overloaded) = x.held(limit);
            if overloaded {
                v = v.plus(combine(&reach.state, &held.minus(x).store(), ORDER));
                x = held;
                st.envelope = INPUT_LIMIT; // the safest loop takes over, however quiet the music is
            }
            let overloaded = overloaded || clipped;
            st.overloads += (overloaded && !st.overloaded) as u64;
            st.overloaded = overloaded;

            // eight decisions in turn; each one moves the quantiser inputs after it
            let bits = v.decide(&reach.error);
            st.repeated = if bits == st.bits { st.repeated.saturating_add(1) } else { 0 };
            st.bits = bits;
            *out = bits as u8;

            // the states after them, still without the outputs
            let free: W = combine(&t.advance.input, &u, BLOCK);
            st.free = free.plus(combine(&t.advance.state, &x.store(), ORDER)).store();
        }
        self.state = st;
    }

    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "avx2,fma")]
    fn run_avx<const ORDER: usize>(&mut self, input: &[f64], output: &mut [u8]) { self.run::<crate::wide::Avx, ORDER>(input, output) }

    fn run_order<const ORDER: usize>(&mut self, input: &[f64], output: &mut [u8]) {
        #[cfg(target_arch = "x86_64")]
        if is_x86_feature_detected!("avx2") && is_x86_feature_detected!("fma") {
            // SAFETY: the processor has what the function was compiled for.
            return unsafe { self.run_avx::<ORDER>(input, output) };
        }
        self.run::<Vec8, ORDER>(input, output)
    }
}

impl Modulator for Follow {
    fn process(&mut self, input: &[f64], output: &mut [u8]) { if self.tables.order == 5 { self.run_order::<5>(input, output) } else { self.run_order::<7>(input, output) } }
    fn reset(&mut self) { self.state = State::new(self.seed, &self.tables.advance); }
    /// Times the input was clipped or the loop had to hold back its later integrators; one unbroken stretch counts once.
    fn overloads(&self) -> u64 { self.state.overloads }
    fn save(&self, place: &mut Kept) -> bool { place.put(&self.state, |kept, now| *kept = now.clone()) }
    fn restore(&mut self, kept: &Kept) -> bool { kept.get::<State>().map(|kept| self.state = kept.clone()).is_some() }
}

/// `Σ columns[i] · x[i]`, added in two halves so that neither waits for the other.
#[inline(always)]
fn combine<W: Wide>(columns: &[Vec8], x: &Vec8, count: usize) -> W {
    let (mut even, mut odd) = (W::load(&[0.0; 8]), W::load(&[0.0; 8]));
    for i in (0..count).step_by(2) { even = even.plus_scaled(&columns[i], x[i]); }
    for i in (1..count).step_by(2) { odd = odd.plus_scaled(&columns[i], x[i]); }
    even.plus(odd)
}

/// Eight independent generators, one per sample of the block.
#[derive(Clone)]
pub(crate) struct Noise([u64; 8]);

impl Noise {
    // SOURCE: common | splitmix64 (Steele, Lea and Flood 2014; S. Vigna's public-domain constants) spreads the seed
    pub(crate) fn new(seed: u64) -> Self {
        let mut s = seed;
        Noise(std::array::from_fn(|_| {
            s = s.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let z = (s ^ s >> 30).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            let z = (z ^ z >> 27).wrapping_mul(0x94D0_49BB_1331_11EB);
            (z ^ z >> 31) | 1
        }))
    }
    /// Uniform in ±`size`, one number in 256 in ±`rare`.
    // SOURCE: common | xorshift64 with shifts 13, 7, 17 (G. Marsaglia, "Xorshift RNGs", 2003); the top 52 bits become the fraction of a number in 1..2
    #[inline(always)]
    pub(crate) fn next(&mut self, size: f64, rare: f64) -> Vec8 {
        let mut noise = [0.0; 8];
        for (s, n) in self.0.iter_mut().zip(&mut noise) {
            *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17;
            let size = if *s & 0xFF == 0 { rare } else { size }; // these eight bits do not enter the fraction
            *n = 2.0 * size * f64::from_bits(*s >> 12 | 0x3FF0_0000_0000_0000) - 3.0 * size;
        }
        noise
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// After the last sound the envelope falls for 12 million samples before its numbers would become subnormal, and slow. It stops well above.
    #[test]
    fn the_envelope_stays_a_normal_number() {
        let mut m = Follow::new(crate::tables("five-follow", 2_822_400).unwrap(), 1);
        let (silence, mut out) = (vec![0.0; 1 << 20], vec![0; 1 << 17]);
        m.process(&[1.0; 64], &mut out);
        for _ in 0..16 { m.process(&silence, &mut out); }
        assert_eq!(m.state.envelope, TINY);
    }
}
