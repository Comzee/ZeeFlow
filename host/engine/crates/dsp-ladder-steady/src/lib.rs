// SPDX-License-Identifier: MIT
//! PCM error feedback optimised for the threshold in quiet and the cost of
//! ultrasound. Optional calibration for the -1 to 0 transition of an offset
//! binary DAC. See docs/dsp/ladder-steady.md.
mod taps;

use dsp_api::{About, Cost, Group, Kind, Quantiser, Registry};
use dsp_dither::dither::Xoshiro;
use std::sync::Arc;
use taps::{ORDER, taps};

/// One channel. Levels and feedback are in units of one retained bit.
pub struct Ladder {
    bits: u32,
    scale: f64,
    half_excess: f64,
    reciprocal: f64,
    taps: &'static [f64; ORDER],
    initial: Xoshiro,
    random: Xoshiro,
    restore: bool,
    lost: f64,
    owed: [f64; ORDER],
}

impl Ladder {
    /// The gap is the measured size of the -1 to 0 step divided by one ideal
    /// step at `bits`. Use 1.0 for an unknown DAC. Same seed across channels.
    pub fn new(rate: u32, bits: u32, gap: f64, seed: u64, channel: u32) -> Option<Self> {
        let taps = taps(rate)?;
        if !(16..=32).contains(&bits) || !STEPS.contains(&gap) || channel >= 256 {
            return None;
        }
        let initial = Xoshiro::new(seed, channel);
        Some(Self {
            bits,
            scale: (1_u64 << (bits - 1)) as f64,
            half_excess: (gap - 1.0) * 0.5,
            reciprocal: gap.recip(),
            taps,
            initial,
            random: initial,
            restore: rate >= 176400,
            lost: 0.0,
            owed: [0.0; ORDER],
        })
    }

    #[inline(always)]
    fn run<const CALIBRATED: bool>(&mut self, input: &[f64], output: &mut [i32]) {
        let mut owed = self.owed;
        let mut random = self.random;
        let scale = self.scale;
        let mut lost = self.lost;
        for (&x, dest) in input.iter().zip(output) {
            // Keep ordinary overs on the rail. Drop non-finite or implausible samples.
            let x = if x.abs() <= 2.0 { x.clamp(-1.0, 1.0) } else { 0.0 };
            let v = x * scale + owed[0];

            // SOURCE: own | docs/dsp/ladder-steady.md "The rounding". Midpoints of 2^32 equal cells.
            // A small independent uniform before stochastic rounding prevents
            // silence from becoming an absorbing state. Width = 1/4 step.
            let draw = random.next();
            const UNIT: f64 = 1.0 / 4294967296.0;
            let jitter = ((draw >> 32) as f64 + 0.5) * (UNIT * 0.25) - 0.125;
            let u = (draw as u32 as f64 + 0.5) * UNIT;
            let t = v + jitter;
            // SOURCE: own | the line between the levels -1-d and d has slope
            // gap. Invert it there, and the unit-slope lines outside.
            let index = if CALIBRATED {
                t - self.half_excess * ((2.0 * t + 1.0) * self.reciprocal).clamp(-1.0, 1.0)
            } else {
                t
            };
            let code = (index + u).floor();
            // SOURCE: research | docs/research/dsp/06-dither-noise-shaping/known-level-shaper.md §1
            // Feedback uses the predicted physical level of the *unclipped* word.
            let level = if CALIBRATED {
                code + if code < 0.0 { -self.half_excess } else { self.half_excess }
            } else {
                code
            };
            let error = (level - x * scale) - owed[0];
            // Transposed FIR. Each iteration consumes the next cell before
            // overwriting it. No output saturation error ever enters the state.
            for i in 0..ORDER - 1 {
                owed[i] = owed[i + 1] + self.taps[i] * error;
            }
            owed[ORDER - 1] = self.taps[ORDER - 1] * error;
            // SOURCE: own | docs/dsp/dither-notes.md "Clipped crests".
            // Keep this entirely outside the feedback. Drop the debt at the
            // first change of sign or fall below 99% of full scale.
            let mut wanted = code;
            if lost != 0.0 && x.abs() >= 0.99 && x * lost > 0.0 {
                let adjusted = code + lost;
                if (adjusted - x * scale).abs() <= 9.5 {
                    wanted = adjusted;
                }
            }
            let clipped = wanted.clamp(-scale, scale - 1.0);
            lost = if self.restore { (wanted - clipped).clamp(-4.0, 4.0) } else { 0.0 };
            *dest = (clipped as i32) << (32 - self.bits);
        }
        self.lost = lost;
        self.owed = owed;
        self.random = random;
    }
}

impl Quantiser for Ladder {
    fn process(&mut self, input: &[f64], output: &mut [i32]) {
        if self.half_excess == 0.0 {
            self.run::<false>(input, output);
        } else {
            self.run::<true>(input, output);
        }
    }

    fn reset(&mut self) {
        self.lost = 0.0;
        self.owed.fill(0.0);
        self.random = self.initial;
    }

    fn bits(&self) -> u32 {
        self.bits
    }
}

/// The steps from word -1 to word 0 that can be corrected, in steps of the word. Anything else is a wrong measurement or too many bits.
pub const STEPS: std::ops::RangeInclusive<f64> = 0.5..=1.5;
/// The word lengths a measured step can be given for.
pub const MEASURED_BITS: std::ops::RangeInclusive<u32> = 16..=20;
/// The name of the shaper with a measured step, in the config file and in the player.
pub const MEASURED: &str = "ladder-measured";

fn make(rate_hz: u32, bits: u32, channels: usize, steps: [f64; 2]) -> Option<Vec<Box<dyn Quantiser>>> {
    if !(1..=256).contains(&channels) {
        return None;
    }
    (0..channels).map(|i| Some(Box::new(Ladder::new(rate_hz, bits, steps[i % 2], 1, i as u32)?) as Box<dyn Quantiser>)).collect()
}

fn about(title: &str, summary: &str, ns: f32) -> About {
    About::new(title, summary, Cost::Medium).group(Group::Shaper).measured_ns(ns).offers(|_, rate| taps(rate).is_some())
}

/// Adds `ladder-steady`.
pub fn register(registry: &mut Registry) {
    registry.add_quantiser("ladder-steady", Arc::new(|s| make(s.rate_hz, s.bits, s.channels, [1.0; 2])));
    let summary = "For 16 to 20 good bits, like ladder-quiet, with a hiss that goes on in silence instead of stopping, and 6 dB less of it at 20 to 40 kHz at 352.8 kHz. Up to 1 dB more noise in all.";
    registry.describe(Kind::Quantiser, "ladder-steady", about("Ladder, steady", summary, 11.0));
}

/// Adds `ladder-measured` for a DAC whose step from word -1 to word 0, at `bits` bits, is `steps` (left, right) times as large as it should be.
/// It works for that word length and one or two channels only; mono takes the left. The error says in plain words what is wrong.
pub fn register_measured(registry: &mut Registry, bits: u32, steps: [f64; 2]) -> Result<(), String> {
    if !MEASURED_BITS.contains(&bits) {
        return Err(format!("{MEASURED} works with words of {} to {} bits, not {bits}", MEASURED_BITS.start(), MEASURED_BITS.end()));
    }
    if let Some(step) = steps.iter().find(|s| !STEPS.contains(s)) {
        return Err(format!("{MEASURED} takes measured steps from {} to {}, not {step}: measure again, or send the DAC fewer bits", STEPS.start(), STEPS.end()));
    }
    registry.add_quantiser(MEASURED, Arc::new(move |s| if s.bits == bits && s.channels <= 2 { make(s.rate_hz, bits, s.channels, steps) } else { None }));
    let summary = format!("Only for the DAC you measured: steps of {} left and {} right at {bits} bits. Takes out that one error, for loud and quiet music. An error of 0.15 in the figure undoes much of it, and with another DAC it adds distortion.", steps[0], steps[1]);
    registry.describe(Kind::Quantiser, MEASURED, about("Ladder, measured", &summary, 15.7));
    Ok(())
}
