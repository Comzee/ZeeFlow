// SPDX-License-Identifier: MIT
//! Two noise shapers for the rates with little or no room above hearing, 44.1 to 192 kHz.
//!
//! - `hearing-16` keeps one curve: the one that is hardest to hear in silence.
//! - `music-16` starts from the same curve and moves it with the music, so that the noise lies where the music hides it.
//!
//! ```
//! use dsp_dither_follow::{Mode, quantiser};
//! // 16-bit words at 44.1 kHz, left channel
//! let mut left = quantiser(Mode::Music, 44_100, 16, 1, 0).unwrap();
//! let (input, mut words) = ([0.25; 512], [0i32; 512]);
//! left.process(&input, &mut words);
//! ```
//!
//! How it works, figures and price: docs/dsp/dither-follow.md. The plain version it is checked against: design/follow.py.

mod hearing;
mod listener;
mod shaper;
mod solve;

pub use shaper::Shaper;
pub use solve::{MOST_SUM, ORDER, noise_db};

use dsp_api::{About, Cost, Group, Kind, Quantiser, Registry};
use listener::Tables;
use std::sync::Arc;

/// The rates it is made for.
pub const RATES: [u32; 6] = [44_100, 48_000, 88_200, 96_000, 176_400, 192_000];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// The curve that is hardest to hear in silence.
    Hearing,
    /// The same at rest, and moving with the music.
    Music,
}

impl Mode {
    pub const ALL: [Mode; 2] = [Mode::Hearing, Mode::Music];

    /// The name in the config file.
    pub fn name(self) -> &'static str {
        match self {
            Mode::Hearing => "hearing-16",
            Mode::Music => "music-16",
        }
    }
}

/// One channel, writing words of `bits` bits. Channels of one `seed` get independent dither. `None` if `bits` is not 16 to 32 or the rate is
/// none of [`RATES`]. Allocates; the returned object does not.
pub fn quantiser(mode: Mode, rate_hz: u32, bits: u32, seed: u64, channel: u32) -> Option<Box<dyn Quantiser>> {
    Some(Box::new(Shaper::new(mode, rate_hz, bits, seed, channel)?))
}

fn about(mode: Mode) -> About {
    let (title, summary, ns, cost) = match mode {
        Mode::Hearing => (
            "Hearing, 16th order",
            "For 16 to 20 good bits at 44.1 and 48 kHz and quiet music played loud: the least audible hiss there. 7 dB more noise in all than ladder-quiet, nearly all above 14 kHz.",
            7.0,
            Cost::Medium,
        ),
        Mode::Music => (
            "Follows the music, 16th order",
            "For quiet music that is held, such as strings: the hiss moves under it, 6 dB less audible than with hearing-16. For 5 to 10 ms after a sound stops it lies bare, in speech up to 6.5 dB over what the music hides: then take hearing-16 or mask-follow. Ten times the computing.",
            79.0,
            Cost::High,
        ),
    };
    About::new(title, summary, cost).group(Group::Shaper).measured_ns(ns).offers(|_, rate_hz| RATES.contains(&rate_hz))
}

/// Puts both into the registry. The dither is the same in every run; each channel has its own.
pub fn register(registry: &mut Registry) {
    for mode in Mode::ALL {
        registry.add_quantiser(mode.name(), Arc::new(move |s| {
            if !(16..=32).contains(&s.bits) {
                return None;
            }
            let tables = Arc::new(Tables::new(s.rate_hz)?);
            Some((0..s.channels).map(|c| Box::new(Shaper::with(tables.clone(), mode, s.bits, 1, c as u32)) as Box<dyn Quantiser>).collect())
        }));
        registry.describe(Kind::Quantiser, mode.name(), about(mode));
    }
}
