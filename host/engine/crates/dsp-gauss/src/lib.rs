// SPDX-License-Identifier: MIT
//! Gaussian filters for changing sample rates. Which to take, with figures: docs/dsp/gauss.md.
//!
//! * [`FILTERS`]: eleven fixed filters, one routine. [`Filter::design`](dsp_api::FirDesign::design) gives one FIR for any
//!   convolution engine, [`Filter::stages`] the same conversion as it runs: one, or two shorter ones at large and odd ratios.
//! * [`Survey`]: hears a recording before it plays and sets the edge of `bell-clean` for all of it.
//! * [`Follow`]: `bell-clean-follow`, which hears the music as it plays and moves its edge slowly.
//!
//! Where every number comes from is said beside it (`SOURCE:`).

pub mod family;
pub mod follow;
pub mod gaussian;
pub mod phase;
pub mod polyphase;
pub mod survey;

pub use family::{FILTERS, Filter, Shape, find};
pub use follow::{Follow, FollowMono};
pub use survey::Survey;

use dsp_api::{About, Cost, Group, Kind, Registry, Resampler, registry::Convolver};
use std::sync::Arc;

/// What a listener reads about each of [`FILTERS`], in its order: title, what you gain and what you pay, group, and
/// nanoseconds per output sample and channel, 44.1 to 705.6 kHz through the engine's convolver on an i9-12900K.
const TEXTS: [(&str, &str, Group, f32); 11] = [
    ("Bell, short", "-0.1 dB at 19.6 kHz with CDs, rings 0.5 ms on each side. -26 dB at 22.05 kHz: some ultrasound passes.", Group::Gentle, 3.0),
    ("Bell, medium", "-0.1 dB at 19.8 kHz with CDs, -126 dB at 22.05 kHz. Rings 1.0 ms on each side.", Group::SharpEdge, 3.3),
    ("Bell, long", "-0.1 dB at 20.0 kHz with CDs, -100 dB from 21.5 kHz. Rings 1.3 ms on each side.", Group::SharpEdge, 3.9),
    ("Bell, very long, closes early", "-0.1 dB at 20.45 kHz with CDs, -100 dB from 20.6 kHz. Rings 5 ms on each side.", Group::Long, 5.3),
    ("Bell, very long, keeps all", "-0.1 dB at 21.7 kHz with CDs, -100 dB from 21.9 kHz. Rings 5 ms on each side.", Group::Long, 5.9),
    ("Bell, gentle", "At 88.2 kHz -0.1 dB at 35 kHz and 0.4 ms of ringing on each side; with CDs -0.1 dB at 17.6 kHz, 0.8 ms.", Group::Gentle, 3.3),
    ("Bell, gentle, leaning", "The same tone; with CDs rings 0.5 ms before a sound and 1.0 ms after it. Twice the overshoot.", Group::Gentle, 3.4),
    ("Bell, gentle, minimum phase", "The same tone; nothing before a sound, 1.8 ms after it with CDs. Twice the overshoot.", Group::MinimumPhase, 3.2),
    ("Bell, keeps the samples", "Source samples kept. -0.1 dB at 21.5 kHz with CDs, -6 dB at 22.05 kHz: images just above it pass.", Group::SharpEdge, 3.9),
    ("Bell, keeps the samples, short", "Source samples kept, rings 0.9 instead of 1.2 ms. -0.1 dB at 21.2 kHz with CDs, -6 dB at 22.05 kHz.", Group::SharpEdge, 3.7),
    ("Bell, clean", "Shortens a steep converter's ringing in the recording from 1.7 to 0.6 ms. -0.1 dB at 18.1 kHz with CDs.", Group::Gentle, 3.1),
];

/// Puts the eleven fixed filters, run by `convolver`, and `bell-clean-follow` into the registry.
///
/// The registry has one object per channel and nothing they share, so here each channel's edge follows its own signal. A
/// host that holds all channels in one place can use [`Follow`], which gives them one edge.
pub fn register(registry: &mut Registry, convolver: &Convolver) {
    for (filter, (title, summary, group, ns)) in FILTERS.into_iter().zip(TEXTS) {
        let (name, convolver) = (filter.name, convolver.clone());
        registry.add_filter(name, Arc::new(move |source, output, channels| dsp_edge_sinc::playback::resamplers(&filter.stages(source, output)?, &convolver, channels)));
        let about = About::new(title, summary, Cost::Low).group(group).measured_ns(ns).offers(move |source, output| filter.runs(source, output));
        // One start for CDs, one for the rest.
        let about = if filter.name == "bell-gentle-linear" { about.recommended_hires() } else { about };
        registry.describe(Kind::Filter, filter.name, about);
    }
    let follow = "bell-clean-follow";
    registry.add_filter(
        follow,
        Arc::new(|source, output, channels| {
            (0..channels).map(|_| Some(Box::new(FollowMono(Follow::new(source, output, 1)?)) as Box<dyn Resampler>)).collect()
        }),
    );
    let summary = "Moves its edge with the music, from 18.1 to 19.8 kHz with CDs, and closes on the noise of files made from DSD.";
    let about = About::new("Bell, follows the music", summary, Cost::Medium).group(Group::Adaptive).measured_ns(18.4);
    registry.describe(Kind::Filter, follow, about.offers(Follow::offers));
}
