// SPDX-License-Identifier: MIT
//! `clear` and `clear-faint`, low-passes for any two rates, and `clear-24`, a noise shaper for 705.6 kHz and up. Each works with every
//! other part; `clear` and `clear-24` together keep everything wrong between 20 Hz and 20 kHz near -287 dBFS with 24-bit words. Figures,
//! what they cost and how they were found: docs/dsp/clear.md and docs/dsp/clear-faint.md.

pub mod edge;
pub mod faint;
pub mod shaper;

pub use edge::{Clear, ClearHires};
pub use faint::ClearFaint;
pub use shaper::{Clear24, Clear24Even};

use dsp_api::{About, Cost, Group, Kind, Quantiser, Registry, Resampler, registry::Convolver};
use dsp_convolver::{Options, Plan};
use dsp_fir_tools::stages;
use std::sync::Arc;

/// Puts both into the registry. The filter runs in one or two stages, by `convolver`. The dither is the same in every run; each
/// channel has its own.
pub fn register(registry: &mut Registry, convolver: &Convolver) {
    let one = convolver.clone();
    registry.add_filter("clear", Arc::new(move |source, output, channels| stages::resamplers(&stages::stages(&Clear, source, output)?, &one, channels)));
    registry.describe(
        Kind::Filter,
        "clear",
        About::new("Clear", "Flat to 21.1 kHz on a CD and closed at 22.05 kHz. Rings 3.4 ms on each side; holds back 0.3 s of music.", Cost::Low)
            .group(Group::SharpEdge)
            .offers(stages::offers)
            .measured_ns(5.4),
    );
    let two = convolver.clone();
    registry.add_filter("clear-hires", Arc::new(move |source, output, channels| stages::resamplers(&stages::stages(&ClearHires, source, output)?, &two, channels)));
    registry.describe(
        Kind::Filter,
        "clear-hires",
        About::new("Clear, for hi-res files", "Flat to 44.0 kHz from 88.2 and closed at 44.1. Rings 30 ms on each side; holds back 0.5 s of music.", Cost::Low)
            .group(Group::SharpEdge)
            .offers(stages::offers)
            .measured_ns(11.0),
    );
    // All stages in one plan, so that the ringing at both ends of the music goes through all of them, and in short blocks: the host
    // holds back 50 ms of a CD in place of 319. The samples stay the same within 2e-15.
    registry.add_filter("clear-faint", Arc::new(|source, output, channels| {
        let chain = stages::stages(&ClearFaint, source, output)?;
        let options = Options { max_block: Some(1024), ..Options::default() };
        let plan = Plan::new(&chain.iter().collect::<Vec<_>>(), &options).ok()?;
        Some((0..channels).map(|_| Box::new(plan.channel()) as Box<dyn Resampler>).collect())
    }));
    registry.describe(
        Kind::Filter,
        "clear-faint",
        About::new("Clear, faintest ringing", "From a CD, ringing 13 to 17 dB fainter than Clear's. Price: its treble fades from 20 kHz, not 21; that of 88.2 and 96 kHz files from 30, of 176.4 and 192 from 40.", Cost::Low)
            .group(Group::SharpEdge)
            .offers(stages::offers)
            .measured_ns(6.0),
    );
    registry.add_quantiser(
        "clear-24-even",
        Arc::new(|s| (0..s.channels).map(|c| Clear24Even::new(s.rate_hz, s.bits, 1, c as u32).map(|q| Box::new(q) as Box<dyn Quantiser>)).collect()),
    );
    registry.describe(
        Kind::Quantiser,
        "clear-24-even",
        About::new("Clear, 24th order, even", "At 705.6 and 768 kHz: 56 dB less noise to 20 kHz than plain dither, and 9.5 dB more in all.", Cost::Medium)
            .group(Group::Shaper)
            .offers(|_, rate_hz| rate_hz >= shaper::LOWEST_RATE)
            .measured_ns(10.3),
    );
    registry.add_quantiser(
        "clear-24",
        Arc::new(|s| (0..s.channels).map(|c| Clear24::new(s.rate_hz, s.bits, 1, c as u32).map(|q| Box::new(q) as Box<dyn Quantiser>)).collect()),
    );
    registry.describe(
        Kind::Quantiser,
        "clear-24",
        About::new("Clear, 24th order", "At 705.6 and 768 kHz: 133 dB less noise to 20 kHz than plain dither. 15 dB more in all, most of it above 150 kHz.", Cost::Medium)
            .group(Group::Shaper)
            .offers(|_, rate_hz| rate_hz >= shaper::LOWEST_RATE)
            .measured_ns(10.3),
    );
}
