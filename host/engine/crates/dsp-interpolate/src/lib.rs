// SPDX-License-Identifier: MIT
//! Interpolation by one explicit formula. Which to take, with figures: docs/dsp/interpolate.md.
//!
//! * [`SinhSinc`]: very long filters, 8,192 taps per source sample up to 16 million in all, upward by any ratio. The source
//!   samples come back: at twice the rate bit for bit, above it to -220 dB or better.
//! * [`FreeRatio`]: any rate to any other, up or down, with a ratio that may drift while the music plays.
//! * [`ClockFollower`]: finds that drift from the fill of the buffer between two clocks.
//!
//! The long filters are run by the engine's convolver. [`FreeRatio`] runs by itself: its taps are different for every output.

mod follower;
mod free_ratio;
pub mod kernel;
mod long;
mod short;
mod vector;

pub use follower::ClockFollower;
pub use free_ratio::{FREE_RATIOS, FreeRatio, Sharp};
pub use long::{Length, SINH_SINCS, SinhSinc};
pub use short::MOST_DRIFT;

use dsp_api::{About, Cost, Group, Kind, Registry, Resampler, registry::Convolver};
use std::sync::Arc;

/// Puts the four long filters, run by `convolver`, and the two free-ratio ones into the registry. A ratio that drifts needs
/// a host that calls [`FreeRatio::set_drift`]; from the registry it stands still.
pub fn register(registry: &mut Registry, convolver: &Convolver) {
    let long = [
        ("Sinc, 8 thousand taps", "-0.1 dB at 22.03 kHz with CDs, source samples kept. Rings 7 ms on each side, 50 ms above -100 dB. Needs 0.8 s of music ahead.", Cost::Low, 3.0),
        ("Sinc, 16 thousand taps", "-0.1 dB at 22.04 kHz with CDs, source samples kept. Rings 7 ms on each side, 80 ms above -100 dB. Needs 1.1 s of music ahead.", Cost::Low, 3.0),
        ("Sinc, 1 million taps", "-0.1 dB at 22.05 kHz with CDs. The faint part of the ringing lasts 230 ms. Needs 1 s of music ahead at 705.6 kHz, 7 s at 88.2.", Cost::Low, 5.0),
        ("Sinc, 16 million taps", "Needs 15 s of music ahead and 0.12 GB for stereo at 705.6 kHz with CDs, 119 s and 0.93 GB at 88.2 kHz.", Cost::Low, 8.5),
    ];
    for (filter, (title, summary, cost, ns)) in SINH_SINCS.into_iter().zip(long) {
        let run = convolver.clone();
        registry.add_filter(filter.name, Arc::new(move |source, output, channels| filter.resamplers(source, output, &run, channels)));
        // Measured from 44.1 to 705.6 kHz with examples/interpolate.rs, through the engine's convolver.
        let about = About::new(title, summary, cost).group(Group::Long).measured_ns(ns).offers(|source, output| output > source && source > 0);
        registry.describe(Kind::Filter, filter.name, about);
    }
    let free = [
        ("Free ratio", "Any rate to any other, needs 2 ms of music ahead, rings 0.8 ms. -0.1 dB at 21.2 kHz with CDs, -6 dB at 22.05 kHz.", Group::LightOnCpu, 14.5),
        ("Free ratio, closed", "Any rate to any other, needs 5 ms of music ahead, rings 1.5 ms. -0.1 dB at 20.8 kHz with CDs, -195 dB at 22.05 kHz.", Group::SharpEdge, 17.0),
    ];
    for (sharp, (title, summary, group, ns)) in FREE_RATIOS.into_iter().zip(free) {
        let make = move |source, output, channels: usize| {
            let channel = FreeRatio::new(sharp, source, output)?;
            Some((0..channels).map(|_| Box::new(channel.clone()) as Box<dyn Resampler>).collect())
        };
        registry.add_filter(sharp.name, Arc::new(make));
        registry.describe(Kind::Filter, sharp.name, About::new(title, summary, Cost::Low).group(group).measured_ns(ns).offers(FreeRatio::offers));
    }
}
