// SPDX-License-Identifier: MIT
//! Everyday filters: seven responses, each a sinc under a Kaiser window, in linear, intermediate or minimum phase, and
//! each in a second length. What each is for, with figures: docs/dsp/classic-sinc.md.
//!
//! With t in samples of the lower of the two rates and |t| <= length / 2,
//!
//! ```text
//! h(t) = g * sinc(cut * t) * I0(beta sqrt(1 - (2t / length)^2)) / I0(beta)
//! ```
//!
//! and g such that the taps sum to `up`. A response is therefore three numbers: `cut` places the edge, `length` sets
//! steepness, ringing and cost, `beta` trades steepness for depth.

use dsp_api::{About, Cost, Fir, FirDesign, Group, Kind, Phase, Registry, registry::Convolver};
use dsp_fir_tools::exact::{ratio, sum};
use dsp_fir_tools::phase::Curve;
use dsp_fir_tools::{stages, window::Window};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Response {
    /// The frequency 6 dB down, as a share of the lower Nyquist frequency.
    pub cut: f64,
    /// Length of the window in samples of the lower rate. Half of it lies before the peak in linear phase.
    pub length: u32,
    pub beta: f64,
    /// The stopband is at least this many dB down in linear phase, and to 3 dB in the other phases. The number only steers
    /// the conversion to another phase; `beta` is what makes the depth.
    pub depth: f64,
}

/// `cut_hz` is for a lower rate of 44,100 Hz.
const fn response(cut_hz: f64, length: u32, beta: f64, depth: f64) -> Response {
    Response { cut: cut_hz / 22_050.0, length, beta, depth }
}

// SOURCE: own | the numbers meet the band edges and ringing published by Sautium, HQPlayer atlas v1 (2026), CC BY 4.0,
// https://sautium.net/hqplayer/atlas/ ; design/fit.py shows how closely, and what one step to either side does
pub const BALANCED: Response = response(21_025.0, 120, 23.0, 216.0);
pub const QUICK: Response = response(20_513.0, 72, 22.55, 212.0);
pub const CLOSED: Response = response(20_515.0, 203, 21.27, 200.0);
pub const CRISP: Response = response(21_022.0, 120, 12.55, 122.0);
pub const STEEP: Response = response(21_792.0, 584, 28.1, 250.0);
pub const DEEP: Response = response(20_723.0, 256, 27.6, 250.0);
pub const GENTLE: Response = response(19_007.0, 46, 11.67, 114.0);

// The second lengths. "Trim" is as short as a depth of 200 dB (246 for steep and deep) allows, "long" goes deeper.
// SOURCE: own | docs/dsp/classic-sinc-notes.md "Two sets of numbers"
pub const BALANCED_TRIM: Response = response(21_022.47, 116, 21.271, 200.0);
pub const QUICK_TRIM: Response = response(20_515.32, 70, 21.271, 200.0);
pub const CLOSED_LONG: Response = response(20_512.0, 212, 22.9, 214.0);
pub const CRISP_LONG: Response = response(21_025.0, 130, 14.58, 140.0);
pub const STEEP_TRIM: Response = response(21_789.81, 570, 26.458, 246.0);
pub const DEEP_TRIM: Response = response(20_727.0, 252, 26.458, 246.0);
pub const GENTLE_LONG: Response = response(19_000.0, 52, 14.15, 136.0);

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
    ("quick-linear", "Quick", "Rings 0.6 ms on each side, with a stopband of -212 dB. Treble falls from 18.5 kHz on a CD.", 2.6),
    ("quick-minimum", "Quick, minimum phase", LATE, 2.7),
    ("closed-linear", "Closed", "Flat to 19.8 kHz on a CD and -200 dB at the end of the recording's band, 22.05 kHz. Rings 1.6 ms on each side.", 2.8),
    ("closed-intermediate", "Closed, mixed phase", "As Closed, with most of the ringing moved behind the sound; 5 dB of headroom.", 4.0),
    ("closed-minimum", "Closed, minimum phase", LATE, 3.1),
    ("crisp-linear", "Crisp", "A steeper fall than Balanced for the same length, flat to 20.1 kHz on a CD. Its stopband ends at -123 dB.", 2.7),
    ("steep-linear", "Steep", "Flat to 21.5 kHz on a CD, -34 dB at 22.05 kHz. Rings 3.8 ms on each side.", 4.5),
    ("steep-minimum", "Steep, minimum phase", "As Steep, with nothing before a sound and 8 ms of ringing after it.", 3.7),
    ("deep-linear", "Deep", "Flat to 20.1 kHz on a CD, -146 dB at 22.05 kHz, -257 dB beyond. Rings 1.8 ms on each side.", 3.1),
    ("deep-minimum", "Deep, minimum phase", LATE, 3.0),
    ("gentle-linear", "Gentle", "Rings 0.5 ms on each side. Falls from 16.7 kHz on a CD, from 36 kHz on a 96 kHz file.", 1.9),
    ("gentle-minimum", "Gentle, minimum phase", LATE, 2.2),
    ("balanced-trim-linear", "Balanced, trimmed", "As Balanced, 3 % shorter; the stopband ends at -201 instead of -216 dB.", 2.7),
    ("balanced-trim-minimum", "Balanced, trimmed, minimum phase", LATE, 2.7),
    ("quick-trim-linear", "Quick, trimmed", "As Quick, 3 % shorter; the stopband ends at -201 instead of -212 dB.", 3.0),
    ("quick-trim-minimum", "Quick, trimmed, minimum phase", LATE, 2.8),
    ("closed-long-linear", "Closed, longer", "As Closed, 4 % longer; the stopband goes to -216 instead of -201 dB.", 3.0),
    ("closed-long-intermediate", "Closed, longer, mixed phase", "As Closed, mixed phase, 14 dB deeper.", 3.9),
    ("closed-long-minimum", "Closed, longer, minimum phase", LATE, 3.0),
    ("crisp-long-linear", "Crisp, deeper", "As Crisp, with the stopband at -141 instead of -123 dB, for 0.03 ms more ringing.", 3.0),
    ("steep-trim-linear", "Steep, trimmed", "As Steep, 2 % shorter; the stopband ends at -246 instead of -261 dB.", 3.7),
    ("steep-trim-minimum", "Steep, trimmed, minimum phase", "As Steep, minimum phase, 10 dB less deep.", 3.7),
    ("deep-trim-linear", "Deep, trimmed", "As Deep; 4 dB more rejection at the band's edge, 10 dB less far above it.", 3.3),
    ("deep-trim-minimum", "Deep, trimmed, minimum phase", LATE, 3.1),
    ("gentle-long-linear", "Gentle, deeper", "As Gentle, with the stopband at -137 instead of -116 dB, for 0.02 ms more ringing.", 2.2),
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
        let Response { cut, length, beta, depth } = self.response;
        let steps = up.max(down); // table steps per sample of the lower rate
        if length as u64 * steps as u64 * 9 / 4 > MAX_TAPS {
            return None; // 9/4: the longest a mixed phase gets
        }
        let window = Window::kaiser(beta);
        if self.phase != Phase::Linear {
            let share = if self.phase == Phase::Minimum { 0.0 } else { LINEAR_SHARE };
            let curve = Curve::new(|t| window.low_pass(cut, length as f64, t), length as usize, depth, share);
            return Some(curve.fir(self.name, up, down, self.phase));
        }
        let centre = length as usize * steps as usize / 2;
        let mut taps = vec![0.0; 2 * centre + 1];
        for n in 0..=centre {
            let tap = window.low_pass(cut, length as f64, n as f64 / steps as f64);
            taps[centre + n] = tap;
            taps[centre - n] = tap;
        }
        let gain = up as f64 / sum(taps.iter().copied());
        taps.iter_mut().for_each(|t| *t *= gain);
        Some(Fir { name: self.name, up, down, taps, centre: centre as f64, phase: Phase::Linear })
    }
}
