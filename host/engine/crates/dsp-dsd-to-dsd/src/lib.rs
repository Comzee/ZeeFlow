// SPDX-License-Identifier: MIT
//! DSD in, DSD out. What to choose and why: docs/dsp/dsd-to-dsd.md.
//!
//! * [`Remodulator`]: a new stream at the same or any other DSD rate, with volume control. [`filters`] has the noise filters, [`convert`] the change of rate.
//! * [`DirectPath`]: the original bits, untouched but for the few hundredths of a second in which music starts or stops.
//! * [`BitDelay`]: a delay by whole bits, for speakers at different distances. It leaves the bits as they are.
//!
//! ```
//! use dsp_dsd_to_dsd::{Remodulator, Settings, filters};
//! let (from, to) = (2_822_400, 11_289_600); // DSD64 to DSD256
//! let spec = dsp_dsd_compensated::by_name("seven-single").unwrap();
//! let modulator = dsp_dsd_compensated::modulator(&spec.tune(to).unwrap(), spec.paths, 1); // another seed for each channel
//! let settings = Settings { volume_db: -10.0, ..Settings::new(from, to, filters::by_name("matched").unwrap()) };
//! let mut left = Remodulator::new(&settings, modulator, dsp_dsd_compensated::delay(spec.paths)).unwrap();
//! left.play();
//! let mut out = Vec::new();
//! left.process(&[0x69; 4096], &mut out); // the DSD pattern for silence, first bit in the highest place
//! left.finish(&mut out);
//! assert_eq!(out.len(), 4 * 4096);
//! ```

pub mod convert;
pub mod delay;
pub mod direct;
pub mod filters;
pub mod remodulator;
pub mod switch;

pub use convert::Width;
pub use delay::BitDelay;
pub use direct::DirectPath;
pub use remodulator::{Remodulator, SILENCE, Settings};

use convert::{is_dsd_rate, plan};
use dsp_api::{About, Cost, Kind, Registry, Resampler, registry::Group};
use filters::{FILTERS, NoiseFilter};
use std::sync::Arc;

/// Filters that end above 30 kHz, for which the width of a rate change makes a difference.
fn reaches_far(filter: &NoiseFilter) -> bool {
    matches!(filter.name, "gentle" | "gentle-deep" | "early-50k" | "average" | "average-long" | "comb" | "comb-plain")
}

/// The text for the listener's list.
fn about(filter: &NoiseFilter, width: Width) -> About {
    let (title, summary) = match filter.name {
        "matched" => ("matched to the noise", "Takes most of the recording's noise away and rings for less than 0.1 ms: 0.04 dB down at 20 kHz, 3.5 dB at 30 kHz. The one to start with."),
        "gentle" => ("gentle", "Keeps what lies between 20 and 50 kHz and rings for only 24 microseconds; a good part of the recording's noise stays too."),
        "gentle-deep" => ("gentle, deep", "Like gentle, with nothing left above 100 kHz and 3 to 4 dB less noise; rings nearly twice as long."),
        "band" => ("flat to 24 kHz", "Changes nothing up to 24 kHz and removes everything from 45 kHz on. Rings for 0.15 ms on both sides."),
        "wall" => ("wall at 30 kHz", "The least noise of all, nothing changed up to 21.5 kHz. Rings the longest, 0.34 ms on both sides."),
        "early-50k" => ("no ringing ahead, 50 kHz", "The filter the SACD standard measures with: all ringing comes after the sound. Much noise stays."),
        "early-30k" => ("no ringing ahead, 30 kHz", "Little noise, flat to 20 kHz, and all ringing comes after the sound, for 0.2 ms."),
        "early-30k-deep" => ("no ringing ahead, 30 kHz, deep", "4 dB less noise than the other one at 30 kHz, and half as much longer ringing."),
        "early-25k" => ("no ringing ahead, 25 kHz", "Less noise still, for 0.16 dB at 20 kHz. All ringing comes after the sound."),
        "early-25k-deep" => ("no ringing ahead, 25 kHz, deep", "The least noise without ringing ahead: 5 to 10 dB under the other one at 25 kHz, which rings two thirds as long."),
        "average" => ("weighted average", "No ringing and no overshoot at all, half a decibel down at 20 kHz. The most noise of all stays."),
        "average-long" => ("long weighted average", "No ringing and no overshoot, 13 dB less noise than the short one; 1.1 dB down at 20 kHz."),
        "comb" => ("comb", "Six plain averages in a row with the treble put right: 0.1 dB down at 20 kHz. Much noise stays."),
        _ => ("comb, plain", "Five plain averages in a row: no overshoot, 0.9 dB down at 20 kHz."),
    };
    let (kept, more) = match width {
        _ if !reaches_far(filter) => ("", ""),
        Width::Medium => ("", " A change of rate keeps the range up to 50 kHz."),
        Width::Narrow => (", narrow", " A change of rate keeps only the range up to 25 kHz, and so the least noise."),
        Width::Wide => (", wide", " A change of rate keeps the range up to 100 kHz."),
    };
    // the flag `recommended` belongs to the filters for PCM, one to a list; `matched` says it in its text
    About::new(&format!("DSD to DSD, {title}{kept}"), &format!("{summary}{more}"), Cost::Low)
        .group(Group::Dsd)
        .measured_ns(5.0)
        .offers(move |source_hz, output_hz| is_dsd_rate(source_hz) && is_dsd_rate(output_hz) && (width == Width::Medium || source_hz != output_hz))
}

/// Puts the noise filters into the registry as filters from one DSD rate to another. In goes +1 or -1 for every bit of the source, out comes what the registry's modulators take. For a host that plays DSD
/// files: its chain then needs no step up to the DSD rate after the filter. The names begin with `dsd-dsd-` and end in `-narrow` or `-wide` where that differs.
pub fn register(registry: &mut Registry) {
    for filter in &FILTERS {
        for (word, width) in Width::ALL {
            if width != Width::Medium && !reaches_far(filter) {
                continue;
            }
            let name = if width == Width::Medium { format!("dsd-dsd-{}", filter.name) } else { format!("dsd-dsd-{}-{word}", filter.name) };
            registry.add_filter(
                &name,
                Arc::new(move |source_hz, output_hz, channels| {
                    let plan = plan(filter, width, source_hz, output_hz, None)?;
                    Some((0..channels).map(|_| Box::new(plan.channel()) as Box<dyn Resampler>).collect())
                }),
            );
            registry.describe(Kind::Filter, &name, about(filter, width));
        }
    }
}
