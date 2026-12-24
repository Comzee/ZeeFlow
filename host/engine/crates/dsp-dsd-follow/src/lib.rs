// SPDX-License-Identifier: MIT
//! DSD modulators whose loop follows the loudness of the music. What to choose and why: docs/dsp/dsd-follow.md.
//!
//! ```
//! use dsp_api::Modulator;
//! let tables = dsp_dsd_follow::tables("seven-follow", 11_289_600).unwrap(); // once per stream
//! let mut left = dsp_dsd_follow::Follow::new(tables.clone(), 1);            // once per channel, each with its own seed
//! let mut right = dsp_dsd_follow::Follow::new(tables, 2);
//! let mut bytes = [0u8; 8];
//! left.process(&[0.0; 64], &mut bytes); // 1.0 is 0 dBFS, 50 % modulation; the first bit is the highest
//! right.process(&[0.0; 64], &mut bytes);
//! ```
//!
//! [`chain`]: the loop filter. [`shapes`]: zeros and poles. [`modulator`]: the running loop. [`curve`]: its compensation. [`twin`]: two loops that take turns. `wide`: eight numbers at once.
pub mod chain;
pub mod curve;
pub mod modulator;
pub mod shapes;
pub mod twin;
mod wide;

pub use modulator::{FULL_SCALE, Follow, INPUT_LIMIT, Tables};
pub use shapes::{ALL, Shape, TWIN, shape};
pub use twin::Twin;

use dsp_api::{About, Cost, Group, Kind, Modulator, Registry};
use std::sync::Arc;

/// Works out the tables of a modulator for one rate; `None` where [`shape`] gives none.
pub fn tables(name: &str, dsd_hz: u32) -> Option<Arc<Tables>> {
    Some(Arc::new(Tables::new(&shape(name, dsd_hz)?, true)))
}

/// The text for the listener's list. Times: `cargo run --release -p dsp-dsd-follow --example follow_table -- speed 256`.
fn about(name: &'static str) -> About {
    let (title, summary, ns) = match name {
        "five-follow" => ("Fifth order, follows the loudness", "Peaks to +3 dBFS, −119 dB in the audio band at DSD64 and −151 at DSD256 with a full-level tone; 4 to 7 dB less ultrasound than seven-follow at DSD64 and DSD128.", 3.3),
        "five-follow-deep" => ("Fifth order, follows the loudness, deep", "30 dB less noise in the audio band than five-follow, more from 30 to 100 kHz.", 3.3),
        "seven-follow" => ("Seventh order, follows the loudness", "Peaks to +3 dBFS, −141 dB in the audio band at DSD64 and −160 at DSD256 with a full-level tone; 30 % of the computing of seven-pair and 1 to 2 dB less ultrasound at DSD64 and DSD128.", 3.4),
        "seven-follow-deep" => ("Seventh order, follows the loudness, deep", "The least noise in the audio band of the six; more from 50 to 100 kHz.", 3.4),
        TWIN => ("Seventh order, two loops in turn", "For converters that err at every change of the bit: 0.50 changes a bit in place of 0.69, for 3 to 4 dB more noise in the audio band than seven-follow and more ultrasound.", 4.2),
        _ => ("Seventh order, follows the loudness, wide", "Quiet to 100 kHz at DSD256 and to 200 kHz at DSD512, for 14 dB more noise in the audio band than seven-follow.", 3.4),
    };
    About::new(title, summary, Cost::Low).group(Group::Adaptive).measured_ns(ns).offers(move |_, dsd_hz| shape(name, dsd_hz).is_some())
}

/// Puts all of them into the registry. Each channel has its own dither, the same in every run.
pub fn register(registry: &mut Registry) {
    for name in ALL {
        registry.add_modulator(
            name,
            Arc::new(move |s| {
                let tables = tables(name, s.rate_hz)?;
                let one = |channel: u64| -> Box<dyn Modulator> {
                    let (tables, seed) = (tables.clone(), channel + 1);
                    if name == TWIN { Box::new(Twin::new(tables, seed)) } else { Box::new(Follow::new(tables, seed)) }
                };
                Some((0..s.channels as u64).map(one).collect())
            }),
        );
        registry.describe(Kind::Modulator, name, about(name));
    }
}
