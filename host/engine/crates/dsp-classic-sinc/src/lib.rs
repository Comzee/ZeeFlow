// SPDX-License-Identifier: MIT
//! Everyday filters: seven responses, each a sinc under a taper, in linear, intermediate or minimum phase, and each in a
//! second length. What each is for, with figures: docs/dsp/classic-sinc.md.
//!
//! With t in samples of the lower of the two rates and |t| <= length / 2,
//!
//! ```text
//! h(t) = g * sinc(cut * t) * taper(2t / length)
//! ```
//!
//! and g such that the taps sum to `up`. A response is therefore three things: `cut` places the edge, `length` sets
//! steepness, ringing and cost, and the taper trades steepness for depth.

pub mod low_pass;

use dsp_api::{About, Cost, Fir, FirDesign, Group, Kind, Phase, Registry, registry::Convolver};
use dsp_fir_tools::{exact::ratio, stages};
use low_pass::Taper;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Response {
    /// The frequency 6 dB down, as a share of the lower Nyquist frequency.
    pub cut: f64,
    /// Length of the window in samples of the lower rate. Half of it lies before the peak in linear phase.
    pub length: u32,
    pub taper: Taper,
    /// The stopband is at least this many dB down in linear phase, and to 3 dB in the other phases. For the reader and the
    /// tests: the taper is what makes the depth.
    pub depth: f64,
}

const fn response(cut: f64, length: u32, taper: Taper, depth: f64) -> Response {
    Response { cut, length, taper, depth }
}

/// The depths are those of words of 16, 20, 24 and 32 bits, 20 log10 2^bits.
// SOURCE: common | the step of an n-bit word lies 6.02 n dB below its full scale
pub const BITS_16: Taper = Taper::Even(96.329_598_612_473_98);
pub const BITS_20: Taper = Taper::Even(120.411_998_265_592_48);
pub const BITS_24: Taper = Taper::Even(144.494_397_918_710_97);
pub const BITS_32: Taper = Taper::Even(192.659_197_224_947_96);

// SOURCE: own | cut, length and taper give the edges, the decay in every bin of time and the visible stopband published by
// Sautium, HQPlayer atlas v1 (2026), CC BY 4.0, https://sautium.net/hqplayer/atlas/ ; design/fit.py shows how closely, and what
// other tapers and lengths do
pub const BALANCED: Response = response(0.953515, 117, BITS_32, 200.0);
pub const QUICK: Response = response(0.930275, 71, BITS_32, 200.0);
pub const CLOSED: Response = response(0.930275, 207, BITS_32, 200.0);
pub const CRISP: Response = response(0.953515, 117, Taper::Cosines, 111.0);
pub const STEEP: Response = response(0.988285, 577, Taper::Kaiser(27.48), 250.0);
pub const DEEP: Response = response(0.93986, 255, Taper::Kaiser(27.46), 250.0);
pub const GENTLE: Response = response(0.86169, 47, Taper::Cosines, 111.0);

// The second lengths. "Trim" is as short as a depth of 200 dB (246 for steep and deep) allows, "long" goes deeper.
// SOURCE: own | docs/dsp/classic-sinc-notes.md "Two sets of numbers"
pub const BALANCED_TRIM: Response = response(21_022.47 / 22_050.0, 116, Taper::Kaiser(21.271), 200.0);
pub const QUICK_TRIM: Response = response(20_515.32 / 22_050.0, 70, Taper::Kaiser(21.271), 200.0);
pub const CLOSED_LONG: Response = response(20_512.0 / 22_050.0, 212, Taper::Kaiser(22.9), 214.0);
pub const CRISP_LONG: Response = response(21_025.0 / 22_050.0, 130, Taper::Kaiser(14.58), 140.0);
pub const STEEP_TRIM: Response = response(21_789.81 / 22_050.0, 570, Taper::Kaiser(26.458), 246.0);
pub const DEEP_TRIM: Response = response(20_727.0 / 22_050.0, 252, Taper::Kaiser(26.458), 246.0);
pub const GENTLE_LONG: Response = response(19_000.0 / 22_050.0, 52, Taper::Kaiser(14.15), 136.0);

/// How much of the linear delay the intermediate phase keeps.
// SOURCE: own | 0.75 gives the published ringing and the published energy before the peak, design/fit.py
const LINEAR_SHARE: f64 = 0.75;

/// A single table longer than this (2 GB) is refused; `stages` needs far less.
const MAX_TAPS: u64 = 1 << 28;

/// One filter. The fields are public: a new filter is a new value of this type.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClassicSinc {
    pub name: &'static str,
    pub response: Response,
    pub phase: Phase,
}

const fn filter(name: &'static str, response: Response, phase: Phase) -> ClassicSinc {
    ClassicSinc { name, response, phase }
}

pub const ALL: [ClassicSinc; 28] = [
    filter("balanced-linear", BALANCED, Phase::Linear),
    filter("balanced-minimum", BALANCED, Phase::Minimum),
    filter("quick-linear", QUICK, Phase::Linear),
    filter("quick-minimum", QUICK, Phase::Minimum),
    filter("closed-linear", CLOSED, Phase::Linear),
    filter("closed-intermediate", CLOSED, Phase::Intermediate),
    filter("closed-minimum", CLOSED, Phase::Minimum),
    filter("crisp-linear", CRISP, Phase::Linear),
    filter("steep-linear", STEEP, Phase::Linear),
    filter("steep-minimum", STEEP, Phase::Minimum),
    filter("deep-linear", DEEP, Phase::Linear),
    filter("deep-minimum", DEEP, Phase::Minimum),
    filter("gentle-linear", GENTLE, Phase::Linear),
    filter("gentle-minimum", GENTLE, Phase::Minimum),
    filter("balanced-trim-linear", BALANCED_TRIM, Phase::Linear),
    filter("balanced-trim-minimum", BALANCED_TRIM, Phase::Minimum),
    filter("quick-trim-linear", QUICK_TRIM, Phase::Linear),
    filter("quick-trim-minimum", QUICK_TRIM, Phase::Minimum),
    filter("closed-long-linear", CLOSED_LONG, Phase::Linear),
    filter("closed-long-intermediate", CLOSED_LONG, Phase::Intermediate),
    filter("closed-long-minimum", CLOSED_LONG, Phase::Minimum),
    filter("crisp-long-linear", CRISP_LONG, Phase::Linear),
    filter("steep-trim-linear", STEEP_TRIM, Phase::Linear),
    filter("steep-trim-minimum", STEEP_TRIM, Phase::Minimum),
    filter("deep-trim-linear", DEEP_TRIM, Phase::Linear),
    filter("deep-trim-minimum", DEEP_TRIM, Phase::Minimum),
    filter("gentle-long-linear", GENTLE_LONG, Phase::Linear),
    filter("gentle-long-minimum", GENTLE_LONG, Phase::Minimum),
];

/// What a listener reads: name, title, what you gain and what you pay, and nanoseconds per output sample from 44.1 to
/// 705.6 kHz (the cost mode of dsp-fir-tools' example `options`).
const TEXTS: [(&str, &str, &str, f32); 28] = [
    ("balanced-linear", "Balanced", "Flat to 19.8 kHz on a CD, rings 0.9 ms on each side. At -30 dB by 22.05 kHz and under -100 dB from 23.2 kHz.", 2.7),
    ("balanced-minimum", "Balanced, minimum phase", LATE, 2.7),
    ("quick-linear", "Quick", "Rings 0.6 ms on each side, with a stopband of -208 dB. Treble falls from 18.5 kHz on a CD.", 2.6),
    ("quick-minimum", "Quick, minimum phase", LATE, 2.7),
    ("closed-linear", "Closed", "Flat to 19.8 kHz on a CD and -208 dB at the end of the recording's band, 22.05 kHz. Rings 1.6 ms on each side.", 2.8),
    ("closed-intermediate", "Closed, mixed phase", "As Closed, with most of the ringing moved behind the sound; 5 dB of headroom.", 4.0),
    ("closed-minimum", "Closed, minimum phase", LATE, 3.1),
    ("crisp-linear", "Crisp", "A steeper fall than Balanced for the same length, flat to 20.1 kHz on a CD. Its stopband ends at -112 dB.", 2.7),
    ("steep-linear", "Steep", "Flat to 21.5 kHz on a CD, -34 dB at 22.05 kHz. Rings 3.8 ms on each side.", 4.5),
    ("steep-minimum", "Steep, minimum phase", "As Steep, with nothing before a sound and 8 ms of ringing after it.", 3.7),
    ("deep-linear", "Deep", "Flat to 20.1 kHz on a CD, -145 dB at 22.05 kHz, -255 dB beyond. Rings 1.8 ms on each side.", 3.1),
    ("deep-minimum", "Deep, minimum phase", LATE, 3.0),
    ("gentle-linear", "Gentle", "Rings 0.5 ms on each side. Falls from 16.7 kHz on a CD, from 36 kHz on a 96 kHz file.", 1.9),
    ("gentle-minimum", "Gentle, minimum phase", LATE, 2.2),
    ("balanced-trim-linear", "Balanced, trimmed", "As Balanced, 1 % shorter; the stopband ends at -201 instead of -208 dB.", 2.7),
    ("balanced-trim-minimum", "Balanced, trimmed, minimum phase", LATE, 2.7),
    ("quick-trim-linear", "Quick, trimmed", "As Quick, 1 % shorter; the stopband ends at -201 instead of -208 dB.", 3.0),
    ("quick-trim-minimum", "Quick, trimmed, minimum phase", LATE, 2.8),
    ("closed-long-linear", "Closed, longer", "As Closed, 2 % longer; the stopband goes to -215 instead of -208 dB.", 3.0),
    ("closed-long-intermediate", "Closed, longer, mixed phase", "As Closed, mixed phase, 4 dB deeper.", 3.9),
    ("closed-long-minimum", "Closed, longer, minimum phase", LATE, 3.0),
    ("crisp-long-linear", "Crisp, deeper", "As Crisp, with the stopband at -141 instead of -112 dB, for 0.05 ms more ringing.", 3.0),
    ("steep-trim-linear", "Steep, trimmed", "As Steep, 1 % shorter; the stopband ends at -246 instead of -256 dB.", 3.7),
    ("steep-trim-minimum", "Steep, trimmed, minimum phase", "As Steep, minimum phase, 10 dB less deep.", 3.7),
    ("deep-trim-linear", "Deep, trimmed", "As Deep; 4 dB more rejection at the band's edge, 8 dB less far above it.", 3.3),
    ("deep-trim-minimum", "Deep, trimmed, minimum phase", LATE, 3.1),
    ("gentle-long-linear", "Gentle, deeper", "As Gentle, with the stopband at -137 instead of -112 dB, for 0.02 ms more ringing.", 2.2),
    ("gentle-long-minimum", "Gentle, deeper, minimum phase", LATE, 2.6),
];
const LATE: &str = "Nothing rings before a sound, more after it; the top treble comes a little late, and peaks need 2.5 dB more headroom.";

/// Puts the filters into the registry. Each runs in the stages of [`ClassicSinc::stages`], by `convolver`.
pub fn register(registry: &mut Registry, convolver: &Convolver) {
    for design in ALL {
        let convolver = convolver.clone();
        let make = move |source, output, channels| stages::resamplers(&design.stages(source, output)?, &convolver, channels);
        registry.add_filter(design.name, Arc::new(make));
        let &(name, title, summary, ns) = TEXTS.iter().find(|t| t.0 == design.name).expect("every filter has its text");
        let group = match design.phase {
            Phase::Linear if name.starts_with("gentle") || name.starts_with("quick") => Group::Gentle,
            Phase::Linear => Group::SharpEdge,
            _ => Group::MinimumPhase,
        };
        let about = About::new(title, summary, Cost::Low).group(group).measured_ns(ns).offers(stages::offers);
        registry.describe(Kind::Filter, name, if name == "deep-linear" { about.recommended_1x() } else { about });
    }
}

impl ClassicSinc {
    /// The one or two filters, in the order they run, that make `source_hz` into `output_hz`: this one up to 16x, and a
    /// short second one for what is left. None only if the two rates are a few hundred Hz apart, or zero.
    pub fn stages(&self, source_hz: u32, output_hz: u32) -> Option<Vec<Fir>> {
        stages::stages(self, source_hz, output_hz)
    }
}

impl FirDesign for ClassicSinc {
    fn name(&self) -> &'static str {
        self.name
    }

    /// The whole conversion in one table, for any two rates. Equal rates give a single tap: nothing to do.
    fn design(&self, source_hz: u32, output_hz: u32) -> Option<Fir> {
        let (up, down) = ratio(source_hz, output_hz)?;
        if up == down {
            return Some(Fir { name: self.name, up, down, taps: vec![1.0], centre: 0.0, phase: self.phase });
        }
        let Response { cut, length, taper, .. } = self.response;
        let steps = up.max(down); // table steps per sample of the lower rate
        let taps = length as u64 * steps as u64;
        if taps > MAX_TAPS {
            return None;
        }
        match self.phase {
            Phase::Linear => Some(low_pass::linear(self.name, up, down, &low_pass::sampled(taper.values(taps), cut, taps, steps))),
            phase => {
                let share = if phase == Phase::Minimum { 0.0 } else { LINEAR_SHARE };
                low_pass::converted(self.name, up, down, &low_pass::sampled(taper.values(taps), cut, taps, steps), share)
            }
        }
    }
}
