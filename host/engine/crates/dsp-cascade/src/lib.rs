// SPDX-License-Identifier: MIT
//! Classic rate-change filters. Which to take, with figures: docs/dsp/cascade.md.
//!
//! * [`Recursive`]: feedback (IIR) filters, `recursive-steep` and `recursive-smooth`. They ring only after a sound. Those
//!   named `-throughout` use feedback at every doubling, not only at the first.
//! * [`Plain`]: a low-pass of ordinary length, ringing evenly, mostly after, or only after a sound.
//! * [`Cascade`]: a filter that doubles or halves the rate, used again and again. Its length is the user's choice.
//!
//! All go between any two rates, up and down. Each does its own work near the lower rate, and one short filter of
//! [`dsp_fir_tools::stages`] does the rest. Only the feedback part has code of its own that runs; the taps are run by the
//! engine's convolver.

mod cascade;
mod plain;
mod prototype;
mod recursive;

pub use cascade::Cascade;
pub use plain::{PLAIN, Plain};
pub use prototype::{Prototype, elliptic, inverse_chebyshev};
pub use recursive::{Feedback, RECURSIVE, Recursive, Shape};

use dsp_api::{About, Cost, Group, Kind, Registry, registry::Convolver};
use dsp_fir_tools::stages;
use std::sync::Arc;

/// The lengths of [`Cascade`] that get a name of their own: `cascade-512` and so on.
pub const LENGTHS: [u32; 8] = [128, 256, 512, 1024, 2048, 4096, 16_384, 65_536];

/// Puts them into the registry; `convolver` runs the taps.
pub fn register(registry: &mut Registry, convolver: &Convolver) {
    // The last number of each: nanoseconds per output sample and channel, 44.1 to 705.6 kHz through the engine's convolver on an
    // i9-12900K.
    let tell = |registry: &mut Registry, name: &str, title: &str, summary: &str, group, ns| {
        // At equal rates only the plain ones have something to do.
        let plain = name.starts_with("plain");
        let cost = if ns < 10.0 { Cost::Low } else { Cost::Medium };
        let about = About::new(title, summary, cost).group(group).measured_ns(ns).offers(move |source, output| (source != output || plain) && stages::offers(source, output));
        registry.describe(Kind::Filter, name, about);
    };
    let text = [
        ("Recursive, steep", "-0.1 dB at 20.1 kHz with CDs, -100 dB from 21.8 kHz. Waits 0.2 ms; rings 4 ms after a sound; 20 kHz arrives 0.8 ms late.", 3.6),
        ("Recursive, smooth", "-0.1 dB at 20.1 kHz with CDs, -100 dB from 22.0 kHz. Waits 0.2 ms; rings 2.7 ms after a sound.", 5.0),
        ("Recursive, steep, throughout", "As Recursive, steep, with feedback at every doubling: nothing at all before a sound, images at -120 instead of -132 dB, seven times the work.", 24.6),
        ("Recursive, smooth, throughout", "As Recursive, smooth, with feedback at every doubling: nothing at all before a sound, ten times the work.", 48.8),
    ];
    for (filter, (title, summary, ns)) in RECURSIVE.into_iter().zip(text) {
        let run = convolver.clone();
        registry.add_filter(filter.name, Arc::new(move |source, output, channels| filter.resamplers(source, output, &run, channels)));
        tell(registry, filter.name, title, summary, Group::MinimumPhase, ns);
    }
    let text = [
        ("Plain", "-0.1 dB at 20.0 kHz with CDs, rings 0.7 ms on each side. -41 dB at 22.05 kHz.", Group::Gentle, 3.3),
        ("Plain, leaning", "The same tone; rings 0.6 ms before a sound and 0.9 ms after it. Twice the overshoot.", Group::Gentle, 3.0),
        ("Plain, minimum phase", "The same tone; nothing before a sound, 1.6 ms after it. Twice the overshoot.", Group::MinimumPhase, 3.0),
    ];
    for (filter, (title, summary, group, ns)) in PLAIN.into_iter().zip(text) {
        let run = convolver.clone();
        let make = move |source, output, channels| stages::resamplers(&filter.stages(source, output)?, &run, channels);
        registry.add_filter(filter.name, Arc::new(make));
        tell(registry, filter.name, title, summary, group, ns);
    }
    // Length, nanoseconds, and with CDs to 705.6 kHz: -0.1 dB and -100 dB points in kHz, ringing on each side in ms.
    // SOURCE: own | examples/cascade.rs figures, docs/dsp/cascade.md
    let measured = [
        (6.3, "19.0", "23.8", "0.4"),
        (6.7, "19.7", "22.8", "0.6"),
        (6.5, "20.3", "21.8", "1.2"),
        (7.2, "20.6", "21.3", "2.0"),
        (8.0, "20.7", "21.1", "3.3"),
        (9.3, "20.8", "21.0", "4.8"),
        (13.3, "20.8", "20.9", "7.1"),
        (21.5, "20.8", "20.9", "7.6"),
    ];
    for (length, (ns, flat, closed, rings)) in LENGTHS.into_iter().zip(measured) {
        let run = convolver.clone();
        let make = move |source, output, channels| stages::resamplers(&Cascade { length }.stages(source, output)?, &run, channels);
        let name = format!("cascade-{length}");
        registry.add_filter(&name, Arc::new(make));
        let summary = format!("-0.1 dB at {flat} kHz with CDs, -100 dB from {closed} kHz. Rings {rings} ms on each side.");
        let group = match length {
            ..512 => Group::Gentle,
            512..4096 => Group::SharpEdge,
            _ => Group::Long,
        };
        tell(registry, &name, &format!("Cascade of {length}"), &summary, group, ns);
    }
}
