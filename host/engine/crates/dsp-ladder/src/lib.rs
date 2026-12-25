// SPDX-License-Identifier: MIT
//! Noise shapers for resistor-ladder DACs that take 24 bits and are straight to 16 to 20.
//!
//! ```
//! use dsp_ladder::{Kind, quantiser};
//! // 18-bit words for a ladder DAC at 705.6 kHz, left channel
//! let mut left = quantiser(Kind::Lifted, 705_600, 18, 1, 0).unwrap();
//! let (input, mut words) = ([0.25; 512], [0i32; 512]);
//! left.process(&input, &mut words);
//! ```
//!
//! Two choices with the same filters, one for each rate, fitted to the ear by `design/shapes.py`:
//!
//! - **`ladder-quiet`**: the rounding noise only. The one to take.
//! - **`ladder-lifted`**: the music also runs 0.13 % of full scale above the middle. There a ladder turns all its switches over at once, and
//!   that step is its largest error; quiet music no longer crosses it. The price is this much direct current at the output. Words of more than 20 bits get half of it.
//!
//! What each brings and costs, with figures: docs/dsp/ladder.md.

mod loops;
pub mod shapes;

pub use loops::{Kind, LIFT, Shaper, lift};

use dsp_api::{About, Cost, Group, Quantiser, Registry};
use std::sync::Arc;

/// One channel at `rate_hz`, writing words of `bits` bits. Channels of one `seed` get independent dither. `None` if `bits` is not 16 to 32 or
/// there is no filter for the rate. The returned object does not allocate.
pub fn quantiser(kind: Kind, rate_hz: u32, bits: u32, seed: u64, channel: u32) -> Option<Box<dyn Quantiser>> {
    Shaper::new(kind, rate_hz, bits, seed, channel).map(|q| Box::new(q) as Box<dyn Quantiser>)
}

/// Puts both into the registry. The dither is the same in every run; each channel has its own.
pub fn register(registry: &mut Registry) {
    for kind in [Kind::Quiet, Kind::Lifted] {
        registry.add_quantiser(kind.name(), Arc::new(move |s| (0..s.channels).map(|c| quantiser(kind, s.rate_hz, s.bits, 1, c as u32)).collect()));
        let (title, summary) = match kind {
            Kind::Quiet => ("Ladder, quiet", "For any DAC with 16 to 20 good bits, at every rate: the hiss follows the ear, 10 dB less audible at 44.1 kHz than with slope-4 and 2 dB less in all. It cannot mend the DAC's own errors."),
            Kind::Lifted => ("Ladder, lifted", "Only for an R2R ladder with something behind it that blocks DC: it puts 0.13 % of full scale of DC on the output (3.6 mV of 2 V). Music under -57 dBFS then misses the ladder's worst step; louder music gains little."),
        };
        let about = About::new(title, summary, Cost::Medium).group(Group::Shaper).measured_ns(8.6).offers(|_, rate_hz| shapes::SHAPES.iter().any(|s| s.rate_hz == rate_hz));
        registry.describe(dsp_api::Kind::Quantiser, kind.name(), about);
    }
}
