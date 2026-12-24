// SPDX-License-Identifier: MIT
//! Filters with a straight, deep fall: fixed ones, and some that hear whether the top of the band needs cleaning
//! ([`adaptive`]). What each is for, with figures: docs/dsp/plateau.md.
//!
//! With t in samples of the lower of the two rates and u = 2t / length, |u| <= 1,
//!
//! ```text
//! h(t) = g * sinc(cut * t) * top(u) * I0(beta sqrt(1 - u^2)) / I0(beta)
//! ```
//!
//! and g such that the taps sum to `up`. `top` makes the fall steep and even in the middle, where a Kaiser window alone is
//! steepest at one point. The plateau filters have a cosine there, which makes them the mean of two filters with neighbouring
//! cuts whose falls follow on each other; the ramp filters a parabola, which needs no number of its own.

pub mod adaptive;

use dsp_api::{About, Cost, Fir, FirDesign, Group, Kind, Phase, Registry, Resampler, registry::Convolver};
use dsp_fir_tools::exact::{ratio, sum};
use dsp_fir_tools::phase::Curve;
use dsp_fir_tools::{stages, window::Window};
use std::sync::Arc;

/// What the Kaiser window is multiplied by.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Top {
    /// cos(pi spread u / 2); 0 leaves the Kaiser window as it is.
    Spread(f64),
    /// 1 - c u^2, c following from beta.
    Even,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    /// Length in samples of the lower rate. Half of it lies before the peak in linear phase.
    pub length: u32,
    pub beta: f64,
    pub top: Top,
    /// The frequency 6 dB down, as a share of the lower Nyquist frequency.
    pub cut: f64,
}

const fn shape(length: u32, beta: f64, spread: f64, cut: f64) -> Shape {
    Shape { length, beta, top: Top::Spread(spread), cut }
}

// SOURCE: own | beta 32 puts everything beyond the fall about 250 dB down; docs/dsp/plateau-notes.md "The two windows"
const fn ramp(length: u32, cut: f64) -> Shape {
    Shape { length, beta: 32.0, top: Top::Even, cut }
}

impl Shape {
    pub fn window(&self) -> Window {
        match self.top {
            Top::Spread(spread) => Window::kaiser(self.beta).with_spread(spread),
            Top::Even => Window::kaiser(self.beta).with_even_slope(),
        }
    }
}

/// What a filter does with the top of the band.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mode {
    /// Its fall is where it is. At equal rates there is nothing to do.
    Fixed,
    /// The same, but it cleans at equal rates too. For the same rate and upwards.
    Clean,
    /// Runs with an open partner, see [`adaptive`]. For the same rate and upwards.
    Listens,
}

/// One filter. The fields are public: a new filter is a new value of this type.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plateau {
    pub name: &'static str,
    /// For sources below 50 kHz.
    pub normal: Shape,
    /// For all others.
    pub hires: Shape,
    pub phase: Phase,
    pub mode: Mode,
}

const fn same(name: &'static str, shape: Shape, phase: Phase) -> Plateau {
    Plateau { name, normal: shape, hires: shape, phase, mode: Mode::Fixed }
}

const fn tidy(name: &'static str, [normal, hires]: [Shape; 2], mode: Mode) -> Plateau {
    Plateau { name, normal, hires, phase: Phase::Linear, mode }
}

const EARLY: Shape = shape(288, 35.0697, 3.78069, 0.8435287);
const TIDY_PLATEAU: [Shape; 2] = [shape(180, 28.8292, 3.47834, 0.8798396), shape(90, 29.0842, 3.50822, 0.7247040)];
const TIDY_STEEP: [Shape; 2] = [shape(180, 25.4533, 1.22736, 0.8800381), shape(90, 25.6625, 1.25053, 0.7250358)];
const RAMP_EARLY: Shape = ramp(256, 0.844);

// SOURCE: own | design/fit.py solves for beta, spread and cut from three band edges published by Sautium, HQPlayer atlas v1
// (2026), CC BY 4.0, https://sautium.net/hqplayer/atlas/ ; the length is the one that also gives the published ringing
pub const ALL: [Plateau; 24] = [
    same("plateau-sharp", shape(576, 35.1963, 3.73925, 0.9533719), Phase::Linear),
    same("plateau-gentle", shape(136, 25.3292, 3.27635, 0.9532969), Phase::Linear),
    same("plateau-medium", shape(272, 25.0641, 3.27875, 0.9302053), Phase::Linear),
    same("plateau-long", shape(576, 34.7351, 3.80564, 0.9301796), Phase::Linear),
    same("plateau-steep", shape(4608, 34.7351, 3.80564, 0.93028), Phase::Linear),
    same("plateau-full", shape(4608, 34.7351, 3.80564, 0.98837), Phase::Linear),
    same("plateau-early-linear", EARLY, Phase::Linear),
    same("plateau-early-mixed", EARLY, Phase::Intermediate),
    same("plateau-early-minimum", EARLY, Phase::Minimum),
    tidy("tidy-plateau", TIDY_PLATEAU, Mode::Listens),
    tidy("tidy-steep", TIDY_STEEP, Mode::Listens),
    tidy("tidy-plateau-fixed", TIDY_PLATEAU, Mode::Clean),
    tidy("tidy-steep-fixed", TIDY_STEEP, Mode::Clean),
    same("ramp-sharp", ramp(512, 0.9535), Phase::Linear),
    same("ramp-gentle", ramp(144, 0.9535), Phase::Linear),
    same("ramp-medium", ramp(288, 0.9303), Phase::Linear),
    same("ramp-long", ramp(512, 0.9303), Phase::Linear),
    same("ramp-steep", ramp(4096, 0.9303), Phase::Linear),
    same("ramp-full", ramp(4096, 0.9884), Phase::Linear),
    same("ramp-early-linear", RAMP_EARLY, Phase::Linear),
    same("ramp-early-mixed", RAMP_EARLY, Phase::Intermediate),
    same("ramp-early-minimum", RAMP_EARLY, Phase::Minimum),
    tidy("tidy-ramp", [ramp(176, 0.88), ramp(88, 0.725)], Mode::Listens),
    tidy("tidy-plain", [shape(176, 27.2, 0.0, 0.88), shape(88, 27.2, 0.0, 0.725)], Mode::Listens),
];

/// Sources below this rate use `normal`, all others `hires`.
// SOURCE: public | Signalyst, HQPlayer Desktop User Manual 6.3.0 (2026), p. 27: "1x" rates are those below 50 kHz
const HIRES_FROM: u32 = 50_000;

/// How much of the linear delay the intermediate phase keeps.
// SOURCE: own | the published delay of the mixed version varies a quarter as much as that of the minimum one; docs/dsp/plateau.md
const LINEAR_SHARE: f64 = 0.75;

/// Depth to which the conversion to another phase keeps the stopband, in dB. In linear phase it is deeper still.
// SOURCE: own | docs/dsp/plateau.md: below this, 64 bits have nothing left to say
const DEPTH: f64 = 250.0;

/// A single table longer than this (2 GB) is refused; `stages` needs far less.
const MAX_TAPS: u64 = 1 << 28;

/// What a listener reads: name, title, what you gain and what you pay, and nanoseconds per output sample from 44.1 to
/// 705.6 kHz (the cost mode of dsp-fir-tools' example `options`).
const TEXTS: [(&str, &str, &str, f32); 24] = [
    ("plateau-sharp", "Plateau", "Flat to 20.6 kHz on a CD and -300 dB at 22.05 kHz. Rings 1.3 ms on each side above -60 dB, 3.5 above -100.", 3.7),
    ("plateau-gentle", "Plateau, short", "Rings 1 ms on each side. Treble falls from 19.5 kHz on a CD, -21 dB at 22.05 kHz, under -100 dB from 23.5.", 2.8),
    ("plateau-medium", "Plateau, medium", "Flat to 19.7 kHz on a CD, -207 dB at 22.05 kHz. Rings 2 ms on each side, Plateau 3.5.", 3.2),
    ("plateau-long", "Plateau, early", "As Plateau, closing 0.5 kHz earlier: under -100 dB from 21.2 kHz, where a recording's own filter may have left ringing.", 3.6),
    ("plateau-steep", "Plateau, steep", "The early close, eight times steeper: flat to 20.46 kHz on a CD. Rings 23 ms on each side, waits 0.3 s.", 7.6),
    ("plateau-full", "Plateau, full band", "Flat to 21.7 kHz on a CD, with whatever the recording holds there. Rings 22 ms on each side, waits 0.3 s.", 6.6),
    ("plateau-early-linear", "Plateau for hi-res", "Falls from 35 kHz at 88.2 kHz, where files may hold converter noise. On a CD it falls from 17.7 kHz.", 3.4),
    ("plateau-early-mixed", "Plateau for hi-res, mixed phase", "The same with most of the ringing behind the sound.", 3.9),
    ("plateau-early-minimum", "Plateau for hi-res, minimum phase", "The same with nothing before a sound, more after it, and 2.5 dB more headroom needed.", 3.4),
    ("tidy-plateau", "Tidy", "Flat to 19.9 kHz on a CD, or to 18.1 while treble runs level into the end of the band, a sign of folded sound. Runs two filters.", 11.5),
    ("tidy-steep", "Tidy, steep", "As Tidy with a steeper fall: keeps 0.3 kHz more when it closes, and rings 0.8 ms instead of 0.5.", 11.5),
    ("tidy-plateau-fixed", "Tidy, always closed", "Falls from 18.1 kHz on every CD, at a quarter of the work of Tidy.", 2.8),
    ("tidy-steep-fixed", "Tidy, steep, always closed", "Falls from 18.5 kHz on every CD, at a quarter of the work of Tidy, steep.", 2.9),
    ("ramp-sharp", "Ramp", "As Plateau from a simpler formula and 11 % shorter; the edges agree within 60 Hz.", 4.0),
    ("ramp-gentle", "Ramp, short", "As Plateau, short: 0.05 kHz more treble, 0.05 ms more ringing.", 2.9),
    ("ramp-medium", "Ramp, medium", "As Plateau, medium: 14 dB deeper, 0.05 ms more ringing.", 3.8),
    ("ramp-long", "Ramp, early", "As Plateau, early, from a simpler formula and 11 % shorter; the edges agree within 60 Hz.", 3.9),
    ("ramp-steep", "Ramp, steep", "As Plateau, steep, with edges within 60 Hz and a wait of 0.05 instead of 0.3 s.", 6.5),
    ("ramp-full", "Ramp, full band", "As Plateau, full band, with edges within 60 Hz and a wait of 0.05 instead of 0.3 s.", 7.6),
    ("ramp-early-linear", "Ramp for hi-res", "As Plateau for hi-res, from a simpler formula and 11 % shorter; the edges agree within 60 Hz.", 3.3),
    ("ramp-early-mixed", "Ramp for hi-res, mixed phase", "The same with most of the ringing behind the sound.", 3.7),
    ("ramp-early-minimum", "Ramp for hi-res, minimum phase", "The same with nothing before a sound, more after it, and 2.5 dB more headroom needed.", 3.1),
    ("tidy-ramp", "Tidy, ramp", "As Tidy from the simpler formula; the edges agree within 60 Hz.", 11.5),
    ("tidy-plain", "Tidy, steep, plain window", "As Tidy, steep, from a plain window with 14 dB more depth; the edges agree within 60 Hz.", 11.5),
];

/// Puts the filters into the registry. Each runs in the stages of [`Plateau::stages`], by `convolver`.
pub fn register(registry: &mut Registry, convolver: &Convolver) {
    for design in ALL {
        let convolver = convolver.clone();
        registry.add_filter(design.name, Arc::new(move |source, output, channels| design.resamplers(source, output, &convolver, channels)));
        let &(name, title, summary, ns) = TEXTS.iter().find(|t| t.0 == design.name).expect("every filter has its text");
        let group = match (design.mode, design.phase) {
            (Mode::Listens, _) => Group::Adaptive,
            (Mode::Clean, _) => Group::Gentle,
            (_, Phase::Minimum | Phase::Intermediate) => Group::MinimumPhase,
            _ if design.normal.length > 4_000 => Group::Long,
            _ if name.contains("gentle") || name.contains("early") => Group::Gentle,
            _ => Group::SharpEdge,
        };
        let cost = if ns < 10.0 { Cost::Low } else { Cost::Medium };
        let up_only = design.mode != Mode::Fixed;
        let about = About::new(title, summary, cost).group(group).measured_ns(ns);
        let about = about.offers(move |source, output| stages::offers(source, output) && !(up_only && output < source));
        registry.describe(Kind::Filter, name, about);
    }
}

impl Plateau {
    pub fn shape(&self, source_hz: u32) -> Shape {
        if source_hz < HIRES_FROM { self.normal } else { self.hires }
    }

    /// The same filter with its cut moved down: 0 leaves it, 1 moves it as far as makes sense. For a program that has heard
    /// the whole recording first and wants one fixed filter for it.
    // SOURCE: own | docs/dsp/plateau-notes.md "Hearing the recording first"
    pub fn lowered(self, strength: f64) -> Plateau {
        let down = |shape: Shape, most: f64| Shape { cut: shape.cut - most * strength.clamp(0.0, 1.0), ..shape };
        Plateau { normal: down(self.normal, 0.05), hires: down(self.hires, 0.12), ..self }
    }

    /// The one or two filters, in the order they run, that make `source_hz` into `output_hz`: this one up to 16x, and a
    /// short second one for what is left. For an adaptive filter this is its clean state.
    pub fn stages(&self, source_hz: u32, output_hz: u32) -> Option<Vec<Fir>> {
        stages::stages(self, source_hz, output_hz)
    }

    /// The filter as it should run, one object per channel. The channels of a filter that listens decide together: give each the
    /// same blocks, in turn or at the same time, and none its next block before all have had this one.
    pub fn resamplers(&self, source_hz: u32, output_hz: u32, convolver: &Convolver, channels: usize) -> Option<Vec<Box<dyn Resampler>>> {
        let stages = self.stages(source_hz, output_hz)?;
        if self.mode != Mode::Listens {
            return stages::resamplers(&stages, convolver, channels);
        }
        let (clean, rest) = stages.split_first()?;
        let open = self.build(adaptive::open(self.shape(source_hz)), clean.up, clean.down)?;
        let panel = adaptive::panel(channels);
        let pairs = convolver(clean, channels)?.into_iter().zip(convolver(&open, channels)?).enumerate();
        let fades = pairs.map(|(i, (c, o))| Box::new(adaptive::Fade::new(clean, c, o, &panel, i)) as Box<dyn Resampler>).collect();
        Some(adaptive::listen(source_hz, clean, &panel, stages::then(fades, clean, rest, convolver, channels)?))
    }

    fn build(&self, shape: Shape, up: u32, down: u32) -> Option<Fir> {
        let Shape { length, cut, .. } = shape;
        let steps = up.max(down) as usize; // table steps per sample of the lower rate
        if length as u64 * steps as u64 * 9 / 4 > MAX_TAPS {
            return None; // 9/4: the longest a mixed phase gets
        }
        let window = shape.window();
        if self.phase != Phase::Linear {
            let share = if self.phase == Phase::Minimum { 0.0 } else { LINEAR_SHARE };
            let curve = Curve::new(|t| window.low_pass(cut, length as f64, t), length as usize, DEPTH, share);
            return Some(curve.fir(self.name, up, down, self.phase));
        }
        let centre = length as usize * steps / 2;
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

impl FirDesign for Plateau {
    fn name(&self) -> &'static str {
        self.name
    }

    /// The whole conversion in one table. Equal rates give a single tap, nothing to do, except for the tidy filters,
    /// which clean there too. For one that listens this is the clean state.
    fn design(&self, source_hz: u32, output_hz: u32) -> Option<Fir> {
        let (up, down) = ratio(source_hz, output_hz)?;
        match self.mode {
            Mode::Clean | Mode::Listens if up < down => None,
            Mode::Fixed if up == down => Some(Fir { name: self.name, up, down, taps: vec![1.0], centre: 0.0, phase: self.phase }),
            _ => self.build(self.shape(source_hz), up, down),
        }
    }
}
