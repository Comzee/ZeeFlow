// SPDX-License-Identifier: MIT
//! A small, honest set of DSP parts from the textbooks, so that the host works as it is.
//!
//! | Name in the config | Part | File |
//! | --- | --- | --- |
//! | filter `kaiser` | upsampling by 2, 4, 8 or 16; flat to 0.4535 of the source rate (20 kHz at 44.1 kHz) | `kaiser.rs` |
//! | filter `kaiser-long` | the same with a transition a fifth as wide: flat to 0.49 of the source rate, more ringing | `kaiser.rs` |
//! | process `limiter` | looks 1.5 ms ahead and turns down peaks above full scale | `limiter.rs` |
//! | dither `round` | rounds to the word length, nothing else | `quantise.rs` |
//! | dither `tpdf` | adds triangular noise of two steps peak to peak, then rounds: the error is noise, not distortion | `quantise.rs` |
//! | dither `shaped` | `tpdf`, with the error fed back so that most of the noise lies above 20 kHz; from 176.4 kHz up | `quantise.rs` |
//! | modulator `simple-2` | makes DSD, second order: quiet from DSD256 up; with [`dsd::step`], the last step up | `dsd.rs` |
//!
//! [`gain::Gain`] is the volume. The player core uses it directly, because a volume takes commands while it runs.

pub mod convolve;
pub mod dsd;
pub mod fft;
pub mod gain;
pub mod kaiser;
pub mod limiter;
pub mod quantise;

use std::sync::Arc;
use dsp_api::{About, Cost, Group, Kind, Modulator, Process, Quantiser, Registry};

/// Puts every part of this crate into `registry`.
pub fn register(registry: &mut Registry) {
    registry.add_fir(Arc::new(kaiser::KAISER), Arc::new(convolve::resamplers));
    registry.add_fir(Arc::new(kaiser::KAISER_LONG), Arc::new(convolve::resamplers));
    registry.add_process("limiter", Arc::new(|s| Some((0..s.channels).map(|_| Box::new(limiter::Limiter::new(s.rate_hz)) as Box<dyn Process>).collect())));
    for (name, dither) in [("round", quantise::Dither::None), ("tpdf", quantise::Dither::Tpdf), ("shaped", quantise::Dither::Shaped)] {
        registry.add_quantiser(
            name,
            Arc::new(move |s| {
                (0..s.channels).map(|c| quantise::Reducer::new(dither, s.rate_hz, s.bits, c as u64).map(|q| Box::new(q) as Box<dyn Quantiser>)).collect()
            }),
        );
    }

    registry.add_modulator("simple-2", Arc::new(|s| Some((0..s.channels).map(|c| Box::new(dsd::SecondOrder::new(c as u64)) as Box<dyn Modulator>).collect())));
    registry.set_dsd_step(Arc::new(dsd::step));

    let up = |source_hz: u32, output_hz: u32| [2, 4, 8, 16].iter().any(|n| source_hz * n == output_hz);
    let mut tell = |kind, name: &str, about| registry.describe(kind, name, about);
    tell(Kind::Filter, "kaiser", About::new("Kaiser", "Flat to 20 kHz, then a clean cut. Short, with little ringing.", Cost::Low).group(Group::SharpEdge).offers(up).measured_ns(11.0));
    tell(Kind::Filter, "kaiser-long", About::new("Kaiser, long", "Flat to 21.6 kHz on a CD. Rings five times as long.", Cost::Low).group(Group::SharpEdge).offers(up).measured_ns(14.0));
    tell(Kind::Process, "limiter", About::new("Limiter", "Turns peaks down that would be cut off. Changes loud moments a little.", Cost::Low));
    tell(Kind::Quantiser, "round", About::new("Rounding", "Nothing is added. Very quiet music is slightly distorted.", Cost::Low).group(Group::Dither).measured_ns(3.0));
    tell(Kind::Quantiser, "tpdf", About::new("Plain dither", "A faint, even hiss instead of distortion. Works at every rate.", Cost::Low).group(Group::Dither).measured_ns(3.0));
    let high = |_: u32, output_hz: u32| output_hz >= quantise::SHAPED_FROM_HZ;
    tell(Kind::Quantiser, "shaped", About::new("Simple noise shaper", "Moves most of the hiss above 20 kHz. Only from 176.4 kHz up.", Cost::Low).group(Group::Shaper).offers(high).measured_ns(6.0));
    tell(Kind::Modulator, "simple-2", About::new("Simple, second order", "The textbook's, in a few lines of code. Quiet only from DSD256 up, and no lighter than better ones.", Cost::Low).group(Group::Modulator).offers(|_, _| true).measured_ns(5.0));
}
