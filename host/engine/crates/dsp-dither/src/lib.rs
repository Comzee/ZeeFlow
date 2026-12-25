// SPDX-License-Identifier: MIT
//! From 64-bit floats to words of 16 to 32 bits: dithers and noise shapers.
//!
//! ```
//! use dsp_dither::{Mode, quantiser};
//! // 20-bit words for a ladder DAC at 705.6 kHz, left channel
//! let mut left = quantiser(Mode::Slope15, 705_600, 20, 1, 0).unwrap();
//! let (input, mut words) = ([0.25; 512], [0i32; 512]);
//! left.process(&input, &mut words);
//! ```
//!
//! Every fixed mode is one [`Requantiser`]: a rounding quantiser, a [`dither`] source, and an error filter of zero or more
//! [`Section`]s from [`design`]. Which one to take, with figures: docs/dsp/dither.md.

pub mod design;
pub mod dither;
mod follow;
pub use follow::mask_follow;
mod requantiser;

pub use design::Section;
pub use requantiser::Requantiser;

use dither::{Nothing, Xoshiro};
use dsp_api::{About, Cost, Group, Kind, Quantiser, Registry};
use std::sync::Arc;

/// The choices, from plain rounding to the deepest shaper.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// Rounding only: bit-perfect when the input already fits the word, distorts otherwise.
    Round,
    /// White dither, rectangular, 1 step wide: no distortion, but the noise breathes with the signal.
    Rect,
    /// White dither, triangular, 2 steps wide: no distortion, steady noise. The standard.
    Tri,
    /// Triangular dither tilted towards high frequencies.
    Tilt,
    /// White dither, close to Gaussian with sigma = 1/2 step: as clean as `Tri`, 1.25 dB more noise.
    Bell,
    /// White Gaussian dither, sigma = 0.65 step: clean to 1/10,000 step, 3 dB more noise than `Tri`.
    Gaussian,
    /// First order, 1 - 1/z.
    Shelf1,
    /// First order with a pole: deeper at 20 kHz, a high narrow peak at the top.
    Peak1,
    /// Fourth order, follows the ear at 88.2 kHz.
    Slope4,
    /// Fourth order without poles: the least noise in 0 to 20 kHz at 88.2 kHz.
    Fir4,
    /// Fifth order, flat above the band edge: little ultrasonic noise.
    Shelf5,
    /// Fifth order, deepest below 10 kHz, scales with the rate.
    Deep5,
    /// Ninth order, flat above the band edge.
    Shelf9,
    /// Ninth order, 7 dB deeper than `Shelf9` at 176.4 kHz for 3 dB more noise in all.
    Deep9,
    /// Fifteenth order: a smooth slope without a peak.
    Slope15,
    /// Fifth order: the steep slope with a peak at a fifth of the rate.
    Slope5,
    /// White rectangular dither two steps wide, for high-resolution words.
    WideRect,
    /// Coloured dither with a lower floor on silence.
    Treble,
    /// First order with a narrow high peak. Quiet on silence, signal-dependent.
    Rise1,
    /// White dither, bell-shaped with sigma = 1/3 step: no distortion, 1.1 dB less noise than `Tri`, which moves by 2.8 dB.
    NarrowBell,
    /// Fourth order, a gentle, even tilt from -9 to +9 dB.
    Tilt4,
    /// Fifth order: a step at a seventeenth of the rate, flat above. Scales with the rate.
    Step5,
    /// Ninth order: a step at a thirteenth of the rate, with a 9 dB peak behind it. Scales with the rate.
    Step9,
}

use Mode::*;

impl Mode {
    pub const ALL: [Mode; 23] = [
        Round, Rect, Tri, Tilt, Bell, Gaussian, Shelf1, Peak1, Slope4, Fir4, Shelf5, Deep5, Shelf9, Deep9, Slope15, Slope5,
        WideRect, Treble, Rise1, NarrowBell, Tilt4, Step5, Step9,
    ];

    /// The name in the config file.
    pub fn name(self) -> &'static str {
        match self {
            Round => "rounding",
            Rect => "rectangular",
            Tri => "triangular",
            Tilt => "triangular-high",
            Bell => "bell",
            Gaussian => "gaussian",
            Shelf1 => "shelf-1",
            Peak1 => "peak-1",
            Slope4 => "slope-4",
            Fir4 => "fir-4",
            Shelf5 => "shelf-5",
            Deep5 => "deep-5",
            Shelf9 => "shelf-9",
            Deep9 => "deep-9",
            Slope15 => "slope-15",
            Slope5 => "slope-5",
            WideRect => "wide-rect",
            Treble => "treble",
            Rise1 => "rise-1",
            NarrowBell => "bell-narrow",
            Tilt4 => "tilt-4",
            Step5 => "step-5",
            Step9 => "step-9",
        }
    }

    pub fn from_name(name: &str) -> Option<Mode> {
        Mode::ALL.into_iter().find(|m| m.name() == name)
    }

    /// Lowest rate offered, including rates used for comparison below the recommended range.
    // SOURCE: own | docs/dsp/dither.md "The choices": noise in 0 to 20 kHz at each rate
    pub fn lowest_rate(self) -> u32 {
        match self {
            // SOURCE: own | docs/dsp/dither-notes.md "Fixed shapes", lowest rates with comparison spectra
            Peak1 | Fir4 | Treble | Rise1 | Tilt4 | Step5 | Step9 => 88_200,
            Deep9 | Slope5 => 176_400,
            Deep5 => 352_800,
            _ => 1,
        }
    }
}

/// One channel of `mode` at `rate_hz`, writing words of `bits` bits. Channels of one `seed` get independent dither.
/// `None` if `bits` is not 16 to 32 or the rate is below [`Mode::lowest_rate`]. Allocates; the returned object does not.
pub fn quantiser(mode: Mode, rate_hz: u32, bits: u32, seed: u64, channel: u32) -> Option<Box<dyn Quantiser>> {
    if !(16..=32).contains(&bits) || rate_hz < mode.lowest_rate() {
        return None;
    }
    Some(build(mode, bits, rate_hz, Xoshiro::new(seed, channel), &design::error_filter(mode, rate_hz)))
}

fn build(mode: Mode, bits: u32, rate_hz: u32, random: Xoshiro, filter: &[Section]) -> Box<dyn Quantiser> {
    // SOURCE: public | R. A. Wannamaker, "The Theory of Dithered Quantization", PhD thesis, University of Waterloo, 1997, Corollary 5.3:
    //         inside a shaper, white triangular dither makes the error's mean and spectrum independent of the signal; rectangular or
    //         differenced dither does not. https://uwspace.uwaterloo.ca/items/3e8336cc-a6ea-43c9-bdbc-7256bfdbcca8
    match mode {
        Round => Requantiser::boxed(bits, rate_hz, Nothing, []),
        Rect => Requantiser::boxed(bits, rate_hz, dither::Rect(random), []),
        Tri => Requantiser::boxed(bits, rate_hz, dither::Tri(random), []),
        Tilt => Requantiser::boxed(bits, rate_hz, dither::Tilt::new(random), []),
        Bell => Requantiser::boxed(bits, rate_hz, dither::Bell(random), []),
        Gaussian => Requantiser::boxed(bits, rate_hz, dither::Gaussian(random), []),
        WideRect => Requantiser::boxed(bits, rate_hz, dither::WideRect(random), []),
        NarrowBell => Requantiser::boxed(bits, rate_hz, dither::NarrowBell(random), []),
        Treble => Requantiser::boxed(bits, rate_hz, dither::Treble::new(random), []),
        // SOURCE: own | docs/dsp/dither-notes.md "Fixed shapes", lower drive for the first-order peak only
        Rise1 => Requantiser::boxed(bits, rate_hz, dither::Rect(random), sections::<1>(filter)),
        Shelf1 | Peak1 => Requantiser::boxed(bits, rate_hz, dither::Tri(random), sections::<1>(filter)),
        Slope4 | Fir4 | Tilt4 => Requantiser::boxed(bits, rate_hz, dither::Tri(random), sections::<2>(filter)),
        Shelf5 | Deep5 | Slope5 | Step5 => Requantiser::boxed(bits, rate_hz, dither::Tri(random), sections::<3>(filter)),
        Shelf9 | Deep9 | Step9 => Requantiser::boxed(bits, rate_hz, dither::Tri(random), sections::<5>(filter)),
        Slope15 => Requantiser::boxed(bits, rate_hz, dither::Tri(random), sections::<8>(filter)),
    }
}

/// The filter's length is fixed by the order, so the inner loop can be compiled for it.
fn sections<const N: usize>(filter: &[Section]) -> [Section; N] {
    filter.try_into().expect("each order has a fixed number of sections")
}

/// The text for the listener's list and measured times per sample (docs/dsp/dither.md).
fn about(mode: Mode) -> About {
    let (title, summary, ns) = match mode {
        Round => ("Rounding only", "Passes words that already fit unchanged; adds distortion to everything else.", 2.1),
        Rect => ("Rectangular dither", "1.8 dB less noise than triangular and no distortion; its hiss comes and goes with the music.", 3.0),
        Tri => ("Triangular dither", "Steady, faint hiss and no distortion: at 24 bits -142 dBFS or lower, under the noise of the DAC chips we know figures of.", 3.2),
        Tilt => ("Triangular, tilted up", "As clean as triangular, up to 4.8 dB less noise to 20 kHz, a little more above.", 2.8),
        Bell => ("Bell-shaped dither", "As clean as triangular with a softer spread; 1.2 dB more noise.", 3.8),
        Gaussian => ("Gaussian dither", "A true Gaussian; 3 dB more noise than triangular and more computing.", 19.0),
        // SOURCE: own | docs/dsp/dither.md "Fixed shapes" and "Cost", stereo timings
        WideRect => ("Wide rectangle", "For 24 bits and up. A stronger random signal at zero, with some noise modulation.", 1.9),
        Treble => ("Treble dither", "Less hiss below 20 kHz at 88.2 kHz and above. Its level varies with the signal.", 3.9),
        Rise1 => ("Rise, 1st order", "For 176.4 or 192 kHz. Silent on digital zero, with variable hiss and a strong ultrasonic peak.", 4.7),
        NarrowBell => ("Bell-shaped dither, narrow", "1.1 dB quieter than triangular and no distortion; the hiss moves by 2.8 dB with the music.", 3.8),
        Tilt4 => ("Tilt, 4th order", "A gentle, even tilt: 5 dB less noise to 20 kHz at 88.2 kHz, 8 at 176.4; 4 dB more in all.", 6.0),
        Step5 => ("Step, 5th order", "For 705.6 and 768 kHz: 40 dB less noise to 20 kHz, a step at 40 kHz, then flat; 4 dB more in all. Not for 88.2 to 192 kHz.", 7.2),
        Step9 => ("Step, 9th order", "For 352.8 kHz and up: 24 dB less noise to 20 kHz, then a step with a 9 dB peak; 4 dB more in all. Not for 88.2 to 192 kHz.", 9.0),
        Shelf1 => ("Shelf, 1st order", "For 16 to 20-bit DACs: 3 dB more noise in all, the least of the shapers; 8 dB less to 20 kHz at 176.4 kHz.", 4.9),
        Peak1 => ("Peak, 1st order", "A little deeper than the shelf, with a 14 dB noise peak at the very top.", 5.0),
        Slope4 => ("Slope, 4th order", "For 16 to 20-bit DACs at 88.2 and 96 kHz: follows the ear, 10 dB quieter to it; 5 dB more noise in all.", 6.0),
        Fir4 => ("Four taps, 4th order", "For 88.2 and 96 kHz: the least noise up to 20 kHz, 2 dB less gain to the ear than the slope.", 6.0),
        Shelf5 => ("Shelf, 5th order", "For 16 to 20-bit DACs at 352.8 and 384 kHz: 30 dB less noise to 20 kHz, 4 dB more in all, from 20 kHz up.", 7.2),
        Deep5 => ("Deep, 5th order", "17 dB deeper than the shelf below 10 kHz at 352.8 kHz; 1.5 dB more noise in all.", 7.2),
        Shelf9 => ("Shelf, 9th order", "For 16-bit DACs at 176.4 and 192 kHz: 23 dB less noise to 20 kHz; 7 dB more in all.", 9.0),
        Deep9 => ("Deep, 9th order", "7 dB deeper than the shelf at 176.4 kHz; 3 dB more noise in all.", 9.0),
        Slope15 => ("Slope, 15th order", "For ladder DACs at 705.6 and 768 kHz with 18 to 20 bits: keeps 20 to 50 kHz clean too; 8 dB more noise in all, no peak.", 11.3),
        Slope5 => ("Steep slope, 5th order", "For the same DACs: 15 dB deeper below 10 kHz than the 15th order; a 16 dB noise peak near a fifth of the rate.", 7.2),
    };
    let cost = if ns < 7.0 { Cost::Low } else if ns < 20.0 { Cost::Medium } else { Cost::High };
    let group = if matches!(mode, Round | Rect | Tri | Tilt | Bell | Gaussian | WideRect | Treble | NarrowBell) { Group::Dither } else { Group::Shaper };
    let about = About::new(title, summary, cost).group(group).measured_ns(ns).offers(move |_, rate_hz| rate_hz >= mode.lowest_rate());
    // One for the whole list. Which shaper suits a DAC with too few good bits depends on the rate: docs/sound-settings.md.
    if mode == Tri { about.recommended() } else { about }
}

/// Puts all modes into the registry. The dither is the same in every run; each channel has its own.
pub fn register(registry: &mut Registry) {
    follow::register(registry);
    for mode in Mode::ALL {
        registry.add_quantiser(mode.name(), Arc::new(move |s| {
            if !(16..=32).contains(&s.bits) || s.rate_hz < mode.lowest_rate() {
                return None;
            }
            // SOURCE: own | jumping once from channel c gives c+1. Share the design and advance the seed in one pass.
            let filter = design::error_filter(mode, s.rate_hz);
            let mut random = Xoshiro::new(1, 0);
            Some((0..s.channels).map(|c| {
                if c > 0 && mode != Round {
                    random.jump();
                }
                build(mode, s.bits, s.rate_hz, random, &filter)
            }).collect())
        }));
        registry.describe(Kind::Quantiser, mode.name(), about(mode));
    }
}
