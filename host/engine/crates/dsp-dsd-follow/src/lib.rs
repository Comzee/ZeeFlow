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
//! [`chain`]: the loop filter. [`shapes`]: zeros and poles. [`modulator`]: the running loop. [`curve`]: its compensation. `wide`: eight numbers at once.
pub mod chain;
pub mod curve;
pub mod modulator;
pub mod shapes;
mod wide;

pub use modulator::{FULL_SCALE, Follow, INPUT_LIMIT, Tables};
pub use shapes::{ALL, Shape, shape};

use dsp_api::{About, Cost, Group, Kind, Modulator, Registry};
use std::sync::Arc;

/// Works out the tables of a modulator for one rate; `None` where [`shape`] gives none.
pub fn tables(name: &str, dsd_hz: u32) -> Option<Arc<Tables>> {
    Some(Arc::new(Tables::new(&shape(name, dsd_hz)?, true)))
}

/// The text for the listener's list. Times: `cargo run --release -p dsp-dsd-follow --example follow_table -- speed 256`.
fn about(name: &'static str) -> About {
    let (title, summary, ns) = match name {
        "five-follow" => ("Fifth order, follows the loudness", "Peaks to +3 dBFS, −123 dB in the audio band at DSD64 and −152 at DSD256 with a full-level tone; 5 to 10 dB less ultrasound than seven-follow at DSD64 and DSD128.", 4.3),
        "five-follow-deep" => ("Fifth order, follows the loudness, deep", "20 to 30 dB less noise in the audio band than five-follow, more from 30 to 100 kHz.", 3.3),
        "seven-follow" => ("Seventh order, follows the loudness", "Peaks to +3 dBFS, −143 dB in the audio band at DSD64 and −162 at DSD256 with a full-level tone; 40 % of the computing of seven-pair, 3 to 5 dB more ultrasound at DSD64 and DSD128.", 4.4),
        "seven-follow-deep" => ("Seventh order, follows the loudness, deep", "The least noise in the audio band of the five; more from 50 to 100 kHz.", 3.5),
        _ => ("Seventh order, follows the loudness, wide", "Quiet to 100 kHz at DSD256 and to 200 kHz at DSD512, for 13 dB more noise in the audio band than seven-follow.", 3.5),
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
                Some((0..s.channels as u64).map(|channel| Box::new(Follow::new(tables.clone(), channel + 1)) as Box<dyn Modulator>).collect())
            }),
        );
        registry.describe(Kind::Modulator, name, about(name));
    }
}
