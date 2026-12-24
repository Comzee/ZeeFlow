// SPDX-License-Identifier: MIT
//! The filters, as data: eleven names, one routine.

use crate::gaussian::{Bell, DEEP, HALF_LENGTH, NYQUIST};
use crate::phase;
use dsp_api::{Fir, FirDesign, Phase};
use dsp_fir_tools::{exact::ratio, stages};
use std::f64::consts::PI;

/// Which rate pairs a filter offers.
// SOURCE: public | Signalyst, HQPlayer Desktop User Manual 6.3.0 (2026), section 4.6, column "Ratio"
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Rates {
    IntegerUp,
    AnyUp,
    Any,
}

/// An edge, as a cut and a Gaussian window of a certain length. Lengths are in samples of the lower rate.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    /// The -6 dB point in millionths of Nyquist, as in [`Bell`].
    pub cut: u32,
    /// The window's length, and how many standard deviations it holds on each side of its middle. Only their ratio counts
    /// here: the finished filter goes on to 7.75 of them, where nothing is left.
    pub span: f64,
    pub ends: f64,
}

impl Shape {
    /// The filter at `density` taps per sample. A window of `span` samples has one tap less than `span * density`, so
    /// the standard deviation is a trifle smaller at low densities.
    // SOURCE: own | design/11_window_law.py: with the missing tap the widths fit the published edges at 8x and at 16x, without it only one of the two
    pub fn bell(&self, density: u32) -> Bell {
        Bell { cut: self.cut, sigma: (self.span - 2.0 / density as f64) / (2.0 * self.ends) }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Filter {
    pub name: &'static str,
    pub rates: Rates,
    /// Shape for sources below 50 kHz, and for all higher ones.
    pub base: Shape,
    pub hires: Shape,
    /// Share of the minimum phase: 0 linear, 1 minimum.
    pub minimum: f64,
}

// SOURCE: own | every cut, span and end below: design/11_window_law.py, fitted to the edges printed in Sautium, HQPlayer atlas v1 (2026), CC BY 4.0, https://sautium.net/hqplayer/atlas/
/// Halfway from Nyquist down to 20 kHz (with CDs), a quarter of the way up from 20 kHz, and seven eighths.
const HALFWAY: u32 = 953_515;
const EARLY: u32 = 930_272;
const LATE: u32 = 988_379;
const GENTLE: Shape = Shape { cut: 843_750, span: 256.0, ends: 7.843 };

/// The clean-up filters before they have heard anything.
// SOURCE: own | a reason for the base cut: design/04_converter_leak.py, docs/dsp/gauss-notes.md "What adaptive can mean"
pub(crate) const CLEAN: Filter = Filter {
    name: "bell-clean",
    rates: Rates::AnyUp,
    base: Shape { cut: 880_000, span: 160.0, ends: 6.3873 },
    hires: Shape { cut: 725_020, span: 80.0, ends: 6.4245 },
    minimum: 0.0,
};

const fn fixed(name: &'static str, rates: Rates, cut: u32, span: f64, ends: f64) -> Filter {
    let shape = Shape { cut, span, ends };
    Filter { name, rates, base: shape, hires: shape, minimum: 0.0 }
}

const fn gentle(name: &'static str, minimum: f64) -> Filter {
    Filter { name, rates: Rates::Any, base: GENTLE, hires: GENTLE, minimum }
}

/// Share of the minimum phase in the blended version.
// SOURCE: own | design/02_phase_and_length.py (c), docs/dsp/gauss-notes.md "Phase"
const BLEND: f64 = 0.25;

pub const FILTERS: [Filter; 11] = [
    fixed("bell-short", Rates::IntegerUp, HALFWAY, 128.0, 5.7591),
    fixed("bell-medium", Rates::Any, EARLY, 256.0, 5.7369),
    fixed("bell-long", Rates::Any, EARLY, 512.0, 8.0154),
    fixed("bell-xlong-low", Rates::Any, EARLY, 4096.0, 8.0),
    fixed("bell-xlong-full", Rates::Any, LATE, 4096.0, 8.0),
    gentle("bell-gentle-linear", 0.0),
    gentle("bell-gentle-blend", BLEND),
    gentle("bell-gentle-minimum", 1.0),
    fixed("bell-half", Rates::Any, NYQUIST, 448.0, 7.947),
    fixed("bell-half-short", Rates::Any, NYQUIST, 192.0, 5.0262),
    CLEAN,
];

pub fn find(name: &str) -> Option<Filter> {
    FILTERS.into_iter().find(|f| f.name == name)
}

/// Sources below this rate are "1x".
// SOURCE: public | HQPlayer Desktop User Manual 6.3.0, p. 27: "1x" covers source rates below 50 kHz
pub(crate) const BASE_BELOW: u32 = 50_000;

/// Designs above this many taps (256 MB) are refused; [`Filter::stages`] does the same job with far fewer.
// SOURCE: own | a limit on memory, not on quality: 44.1 -> 1536 kHz with the longest filter still fits
const MOST_TAPS: usize = 1 << 25;

impl Filter {
    pub fn offers(&self, source: u32, output: u32) -> bool {
        source > 0
            && output > 0
            && match self.rates {
                Rates::IntegerUp => output.is_multiple_of(source),
                Rates::AnyUp => output >= source,
                Rates::Any => true,
            }
    }

    /// Whether [`Filter::stages`] has an answer, without designing anything.
    pub fn runs(&self, source: u32, output: u32) -> bool {
        self.offers(source, output) && stages::offers(source, output)
    }

    /// The shape for this conversion, at the density of the first filter of [`Filter::stages`]: 1, 2, 4, 8 or 16.
    pub fn bell(&self, source: u32, output: u32) -> Bell {
        let multiple = source.max(output).div_ceil(source.min(output).max(1)).min(16).next_power_of_two();
        if source < BASE_BELOW { self.base } else { self.hires }.bell(multiple)
    }

    /// The conversion as it runs: this filter up to 16 times the lower rate, and a short second one for the rest. The two
    /// together differ from [`FirDesign::design`] by less than -225 dB and need a fraction of its taps at odd ratios.
    pub fn stages(&self, source: u32, output: u32) -> Option<Vec<Fir>> {
        if self.offers(source, output) { stages::stages(self, source, output) } else { None }
    }

    fn build(&self, source: u32, output: u32) -> Option<Fir> {
        let (up, down) = ratio(source, output)?;
        let density = up.max(down);
        let bell = self.bell(source, output);
        if self.minimum == 0.0 {
            return linear(self.name, &bell, source, output);
        }
        if 2.0 * phase::AFTER * bell.sigma * density as f64 > MOST_TAPS as f64 {
            return None;
        }
        let (taps, centre) = phase::taps(&bell, self.minimum, density, up as f64);
        let phase = if self.minimum == 1.0 { Phase::Minimum } else { Phase::Intermediate };
        Some(Fir { name: self.name, up, down, taps, centre: centre as f64, phase })
    }
}

impl FirDesign for Filter {
    fn name(&self) -> &'static str {
        self.name
    }

    fn design(&self, source_hz: u32, output_hz: u32) -> Option<Fir> {
        if self.offers(source_hz, output_hz) { self.build(source_hz, output_hz) } else { None }
    }
}

pub(crate) fn linear(name: &'static str, bell: &Bell, source: u32, output: u32) -> Option<Fir> {
    let (up, down) = ratio(source, output)?;
    let density = up.max(down);
    let half = bell.half_taps(density);
    if 2 * half + 1 > MOST_TAPS {
        return None;
    }
    let taps = bell.taps(density, half, up as f64);
    Some(Fir { name, up, down, taps, centre: half as f64, phase: Phase::Linear })
}

/// The cheapest middle rate between `low` and `high`, with the short filter that joins it to `high`.
/// `length` is the sharp filter's, in samples of `low`.
// SOURCE: own | docs/dsp/gauss-notes.md "One stage or two"
pub(crate) fn split(bell: &Bell, length: f64, low: u32, high: u32) -> Option<(u32, Bell)> {
    // Highest frequency the sharp filter lets through (-300 dB), in Nyquists of `low`.
    let edge = bell.cut_nyquists() + DEEP * bell.width();
    let mut best = (length * high as f64, None);
    let mut mid = high;
    while mid.is_multiple_of(2) && mid / 4 >= low {
        mid /= 2;
        // Passes everything below `edge`, and removes everything whose mirror image lies below `edge`.
        let tail = Bell { cut: NYQUIST, sigma: DEEP / (PI * (1.0 - edge * low as f64 / mid as f64)) };
        let cost = length * mid as f64 + 2.0 * HALF_LENGTH * tail.sigma * high as f64;
        if cost < best.0 {
            best = (cost, Some((mid, tail)));
        }
    }
    best.1
}
