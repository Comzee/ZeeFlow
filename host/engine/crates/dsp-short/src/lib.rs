// SPDX-License-Identifier: MIT
//! Short upsampling filters. Which to take, with figures: docs/dsp/short.md.
//!
//! * [`HalfBand`]: a sinc cut exactly at the lower of the two Nyquist frequencies, in four lengths and one of them under
//!   two windows, for any pair of rates. The source samples come out unchanged.
//! * [`Lanczos`]: a sinc under the main lobe of a wider sinc, in linear and in minimum phase, for any pair of rates.
//! * [`Cosines`]: two shapes found by optimisation, flat to 20 kHz from a 44.1 kHz source with little ringing, each in linear
//!   and in minimum phase, for whole-number upsampling.
//! * [`Interpolator`]: curves through the nearest 2 or 4 samples, for whole-number upsampling.
//!
//! This crate only designs. Any convolution engine runs the result.

mod cosines;
mod half_band;
mod interpolate;
mod lanczos;

pub use cosines::{COSINES, Cosines};
pub use half_band::{HALF_BANDS, HalfBand};
pub use interpolate::Interpolator;
pub use lanczos::{LANCZOS, Lanczos};

use dsp_api::{About, Cost, FirDesign, Group, Kind, Registry, registry::Convolver};
use dsp_fir_tools::stages;
use std::sync::Arc;

pub const INTERPOLATORS: [Interpolator; 2] = [Interpolator::Crossfade2, Interpolator::Cubic4];

/// Every design of this crate.
pub fn all() -> Vec<Box<dyn FirDesign>> {
    let mut all: Vec<Box<dyn FirDesign>> = Vec::new();
    HALF_BANDS.iter().for_each(|d| all.push(Box::new(*d)));
    LANCZOS.iter().for_each(|d| all.push(Box::new(*d)));
    COSINES.iter().for_each(|d| all.push(Box::new(*d)));
    INTERPOLATORS.iter().for_each(|d| all.push(Box::new(*d)));
    all
}

/// What a listener reads: name, title, what you gain and what you pay, group, and nanoseconds per output sample and channel,
/// 44.1 to 705.6 kHz through the engine's convolver on an i9-12900K.
const TEXTS: [(&str, &str, &str, Group, f32); 13] = [
    ("half-band-34", "Half-band 34", "Rings 0.3 ms with CDs, half that at 88.2 kHz. Images at -110 dB from 96 kHz sources, -25 dB with CDs.", Group::LightOnCpu, 1.5),
    ("half-band-64", "Half-band 64", "Rings 0.4 ms. -0.04 dB at 20 kHz; mirror images at -48 dB with CDs.", Group::Gentle, 2.9),
    ("half-band-128", "Half-band 128", "-0.1 dB at 21.1 kHz with CDs, images at -159 dB, source samples kept. Rings 0.7 ms on each side.", Group::Gentle, 3.0),
    ("half-band-248", "Half-band 248", "-0.1 dB at 21.5 kHz with CDs, images at -211 dB and falling further up, source samples kept. Rings 1.1 ms on each side.", Group::SharpEdge, 3.2),
    ("half-band-256", "Half-band 256", "The edge of 248 with images at -208 dB, equally strong far up. Rings 1.2 ms on each side.", Group::SharpEdge, 3.3),
    ("lanczos-47", "Lanczos", "-13 dB at 22.05 kHz with CDs, rings 0.5 ms on each side. Images at -47 dB.", Group::Gentle, 1.9),
    ("lanczos-47-min", "Lanczos, minimum phase", "The same tone, nothing before a sound, 0.8 ms of ringing after it. Twice the overshoot.", Group::MinimumPhase, 1.9),
    ("least-ringing-44", "Least ringing", "-0.1 dB at 20.5 kHz with CDs, rings 0.4 ms on each side. Mirror images at -60 dB.", Group::Gentle, 2.0),
    ("least-ringing-44-min", "Least ringing, minimum phase", "The same tone, nothing before a sound, 0.7 ms of ringing after it. Twice the overshoot.", Group::MinimumPhase, 1.8),
    ("early-fall-52", "Early fall", "-13 instead of -6 dB at 22.05 kHz with CDs, rings 0.5 ms on each side. Images at -48 dB.", Group::Gentle, 2.2),
    ("early-fall-52-min", "Early fall, minimum phase", "The same tone, nothing before a sound, 0.8 ms of ringing after it. Twice the overshoot.", Group::MinimumPhase, 2.2),
    ("crossfade-2", "Crossfade", "No ringing. With CDs -4.9 dB at 20 kHz and strong ultrasound: images only 7 dB down. To compare with.", Group::LightOnCpu, 0.4),
    ("cubic-4", "Cubic curve", "Rings 0.02 ms. With CDs -4.4 dB at 20 kHz and strong ultrasound: images only 8 dB down. To compare with.", Group::LightOnCpu, 0.3),
];

/// Puts all of them into the registry, run by `convolver`. The half-bands and the Lanczos pair run in stages.
pub fn register(registry: &mut Registry, convolver: &Convolver) {
    let tell = |registry: &mut Registry, name: &str, offers: fn(u32, u32) -> bool| {
        for (_, title, summary, group, ns) in TEXTS.into_iter().filter(|t| t.0 == name) {
            let about = About::new(title, summary, Cost::Low).group(group).measured_ns(ns).offers(offers);
            registry.describe(Kind::Filter, name, about);
        }
    };
    for design in HALF_BANDS {
        let convolver = convolver.clone();
        let make = move |source, output, channels| stages::resamplers(&design.stages(source, output)?, &convolver, channels);
        registry.add_filter(design.name, Arc::new(make));
        tell(registry, design.name, stages::offers);
    }
    for design in LANCZOS {
        let convolver = convolver.clone();
        let make = move |source, output, channels| stages::resamplers(&design.stages(source, output)?, &convolver, channels);
        registry.add_filter(design.name, Arc::new(make));
        tell(registry, design.name, stages::offers);
    }
    for design in COSINES {
        registry.add_fir(Arc::new(design), convolver.clone());
        tell(registry, design.name, |source, output| whole_ratio(source, output, 26).is_some());
    }
    for design in INTERPOLATORS {
        registry.add_fir(Arc::new(design), convolver.clone());
        tell(registry, design.name(), |source, output| whole_ratio(source, output, 2).is_some());
    }
}

/// Longest table a design will build (128 MiB).
// SOURCE: own | a limit on memory
const MOST_TAPS: u64 = 1 << 24;

/// `up` when `output_hz` is a whole multiple (2 or more) of `source_hz`, and the table for `reach` source samples on each
/// side of the centre is of a sane size.
fn whole_ratio(source_hz: u32, output_hz: u32, reach: u32) -> Option<u32> {
    let up = output_hz.checked_div(source_hz)?;
    (output_hz.is_multiple_of(source_hz) && up >= 2 && 2 * reach as u64 * up as u64 <= MOST_TAPS).then_some(up)
}
