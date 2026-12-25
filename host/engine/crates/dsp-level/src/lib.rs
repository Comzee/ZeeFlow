// SPDX-License-Identifier: MIT
//! The level of the music: volume without clicks, limiters that let nothing past full scale, loudness and true peak of a
//! track, and advice on how much room to leave. What to choose and why: `docs/dsp/level.md`.
//!
//! ```
//! use dsp_api::Process;
//! use dsp_level::{limiter::{Limiter, LimiterSettings}, volume::Volume};
//! let mut volume = Volume::new(705_600, 0.5);
//! let mut limiter = Limiter::new(705_600, LimiterSettings::PCM);
//! let mut block = vec![3.0; 8192];
//! volume.process(&mut block);
//! limiter.process(&mut block);
//! assert!(block.iter().all(|x| *x <= 1.0));
//! ```
#![forbid(unsafe_code)]

pub mod advice;
pub mod analysis;
pub mod crest;
pub mod fader;
pub mod knee;
mod lanes;
pub mod limiter;
pub mod loudness;
pub mod sacd;
pub mod settings;
mod spline;
pub mod units;
pub mod volume;

use dsp_api::{About, Cost, Kind, LinkedProcess, Process, Registry, Setup};
use std::sync::Arc;

/// Puts the limiters into the registry. `limiter-patient` and `limiter-crest` give both channels one gain, in the others
/// each channel limits by itself.
///
/// The volumes are not in it: a volume takes commands while it runs, which the registry's `Process` has no way to give.
pub fn register(registry: &mut Registry) {
    fn add<P: Process + 'static>(registry: &mut Registry, name: &str, about: About, new: fn(u32) -> P) {
        let make = move |s: &Setup| Some((0..s.channels).map(|_| Box::new(new(s.rate_hz)) as Box<dyn Process>).collect());
        registry.add_process(name, Arc::new(make));
        registry.describe(Kind::Process, name, about);
    }
    use knee::{Hold, KneeLimiter};
    use limiter::{Limiter, LimiterSettings, LinkedLimiter};
    registry.add_linked_process("limiter-patient", Arc::new(|s| Some(Box::new(LinkedLimiter::new(s.rate_hz, s.channels, LimiterSettings::PCM)) as Box<dyn LinkedProcess>)));
    registry.describe(Kind::Process, "limiter-patient",
        About::new("Patient limiter", "One gain for left and right. Back 0.2 s after one stray peak; dense, clipped music gets one steady level, 1 to 4 dB lower.", Cost::Low).measured_ns(1.7).recommended());
    registry.add_linked_process("limiter-crest", Arc::new(|s| Some(Box::new(crest::CrestLimiter::new(s.rate_hz, s.channels)) as Box<dyn LinkedProcess>)));
    registry.describe(Kind::Process, "limiter-crest",
        About::new("Crest limiter", "Loud music: the mildest worst moment, 0.8 dB softer on average. Adds ultrasound, answers 0.16 s later; from 88.2 kHz up.", Cost::Low).measured_ns(12.0));
    add(registry, "limiter-patient-separate",
        About::new("Patient limiter, channels apart", "0.2 to 0.4 dB louder on dense music; the balance can shift by 2 dB, or 3 when one side is louder.", Cost::Low).measured_ns(2.0),
        |hz| Limiter::new(hz, LimiterSettings::PCM));
    add(registry, "limiter-quick",
        About::new("Quick limiter", "Takes 1 dB off dense, clipped music; the level moves on every loud beat, in each channel by itself.", Cost::Low).measured_ns(2.0),
        |hz| KneeLimiter::new(hz, Hold::Short));
    add(registry, "limiter-steady",
        About::new("Steady limiter", "The level stands still on the beat; one single peak turns its channel down for 4 s.", Cost::Low).measured_ns(2.0),
        |hz| KneeLimiter::new(hz, Hold::Long));
    add(registry, "limiter-keep",
        About::new("Limiter that stays down", "Turns down once for the loudest peak so far and stays there until the stream ends or a quick pause, in each channel by itself.", Cost::Low),
        |hz| KneeLimiter::new(hz, Hold::Always));
}
