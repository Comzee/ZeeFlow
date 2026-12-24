// SPDX-License-Identifier: MIT
//! The filters, as data: eleven names, one routine.

use crate::gaussian::{Bell, DEEP, HALF_LENGTH, NYQUIST};
use crate::phase;
use dsp_api::{Fir, FirDesign, Phase};
use dsp_fir_tools::exact::ratio;
use std::f64::consts::PI;

/// Which rate pairs a filter offers.
// SOURCE: public | Signalyst, HQPlayer Desktop User Manual 6.3.0 (2026), section 4.6, column "Ratio"
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Rates {
    IntegerUp,
    AnyUp,
    Any,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Filter {
    pub name: &'static str,
    pub rates: Rates,
    /// Shape for sources below 50 kHz, and for all higher ones.
    pub base: Bell,
    pub hires: Bell,
    /// Share of the minimum phase: 0 linear, 1 minimum.
    pub minimum: f64,
}

// Distances from Nyquist in edge widths, by the level wanted at Nyquist.
// SOURCE: common | normal distribution: Phi(-1.6449) = 0.05, Phi(-4.7534) = 1e-6, Phi(-5.4106) = 10^-7.5, Phi(-7.0345) = 1e-12, Phi(-7.9413) = 1e-15
// Which filter gets which: SOURCE: public | Sautium, HQPlayer atlas v1 (2026), https://sautium.net/hqplayer/atlas/, CC BY 4.0, level at Nyquist (25.6, 118.5, 147.8 dB and "no more than can be seen"), rounded up
const LEAVES_5_PERCENT: f64 = 1.6449;
pub(crate) const DOWN_120_DB: f64 = 4.7534;
const DOWN_150_DB: f64 = 5.4106;
const DOWN_240_DB: f64 = 7.0345;
const DOWN_300_DB: f64 = 7.9413;

// Window widths in samples, a ladder of half octaves: each step rings 1.41 times as long and falls 1.41 times as fast.
// SOURCE: own | docs/dsp/gauss.md "How it works"; the steps lie within 2 % of the public roll-offs, design/01_atlas_fit.py
const S11: f64 = 11.313708498984761;
const S16: f64 = 16.0;
const S23: f64 = 22.627416997969522;
const S32: f64 = 32.0;
const S256: f64 = 256.0;
// SOURCE: public | HQPlayer atlas v1, half-band pages (28.14 and 19.07 by design/01_atlas_fit.py), made a trifle steeper
const HALF_LONG: f64 = 28.2;
const HALF_SHORT: f64 = 19.2;

/// Cut of the filters that are flat to 20 kHz and 240 dB down at 22.05 kHz.
// SOURCE: public | J. Laako, 2024-04-18 and 2023-02-19, https://community.roonlabs.com/t/261032/249 and /t/244185/79: flat to 20 kHz, full attenuation by Nyquist; 240 dB: 2020-05-12, /t/6061/629
const LONG: Bell = Bell::below_nyquist(DOWN_240_DB, S32);

/// The clean-up filters before they have heard anything.
// SOURCE: own | the base cut: design/04_converter_leak.py, docs/dsp/gauss-notes.md "What adaptive can mean"
// SOURCE: public | the hi-res cut 0.725: HQPlayer atlas v1, CC BY 4.0, by design/01_atlas_fit.py
pub(crate) const CLEAN_BASE_CUT: u32 = 880_000;
pub(crate) const CLEAN_HIRES_CUT: u32 = 725_000;
const CLEAN_BASE: Bell = Bell::with_cut(CLEAN_BASE_CUT, DOWN_120_DB);
pub(crate) const CLEAN_HIRES: Bell = Bell::with_cut(CLEAN_HIRES_CUT, DOWN_150_DB);

const fn fixed(name: &'static str, rates: Rates, bell: Bell, minimum: f64) -> Filter {
    Filter { name, rates, base: bell, hires: bell, minimum }
}

/// Share of the minimum phase in the blended version.
// SOURCE: own | design/02_phase_and_length.py (c), docs/dsp/gauss-notes.md "Phase"
const BLEND: f64 = 0.25;

pub(crate) const CLEAN: Filter = Filter { name: "bell-clean", rates: Rates::AnyUp, base: CLEAN_BASE, hires: CLEAN_HIRES, minimum: 0.0 };

pub const FILTERS: [Filter; 11] = [
    fixed("bell-short", Rates::IntegerUp, Bell::below_nyquist(LEAVES_5_PERCENT, S11), 0.0),
    fixed("bell-medium", Rates::Any, Bell { cut: LONG.cut, sigma: S23 }, 0.0),
    fixed("bell-long", Rates::Any, LONG, 0.0),
    fixed("bell-xlong-low", Rates::Any, Bell { cut: LONG.cut, sigma: S256 }, 0.0),
    fixed("bell-xlong-full", Rates::Any, Bell::below_nyquist(DOWN_240_DB, S256), 0.0),
    fixed("bell-gentle-linear", Rates::Any, Bell::below_nyquist(DOWN_300_DB, S16), 0.0),
    fixed("bell-gentle-blend", Rates::Any, Bell::below_nyquist(DOWN_300_DB, S16), BLEND),
    fixed("bell-gentle-minimum", Rates::Any, Bell::below_nyquist(DOWN_300_DB, S16), 1.0),
    fixed("bell-half", Rates::Any, Bell { cut: NYQUIST, sigma: HALF_LONG }, 0.0),
    fixed("bell-half-short", Rates::Any, Bell { cut: NYQUIST, sigma: HALF_SHORT }, 0.0),
    CLEAN,
];

pub fn find(name: &str) -> Option<Filter> {
    FILTERS.into_iter().find(|f| f.name == name)
}

/// Sources below this rate are "1x".
// SOURCE: public | HQPlayer Desktop User Manual 6.3.0, p. 27: "1x" covers source rates below 50 kHz
pub(crate) const BASE_BELOW: u32 = 50_000;

/// Designs above this many taps (256 MB) are refused; [`Filter::chain`] does the same job with far fewer.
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

    /// Whether [`FirDesign::design`] has an answer, without designing anything: it refuses filters of too many taps.
    pub fn designs(&self, source: u32, output: u32) -> bool {
        let Some((up, down)) = ratio(source, output).filter(|_| self.offers(source, output)) else { return false };
        let (bell, density) = (self.bell(source), up.max(down));
        if self.minimum == 0.0 { 2 * bell.half_taps(density) < MOST_TAPS } else { 2.0 * phase::AFTER * bell.sigma * density as f64 <= MOST_TAPS as f64 }
    }

    pub fn bell(&self, source: u32) -> Bell {
        if source < BASE_BELOW { self.base } else { self.hires }
    }

    /// The same conversion as [`FirDesign::design`] with the least arithmetic for an engine that sums in the time domain:
    /// one filter, or a sharp one at a lower rate and a short one for the rest. It also serves the rates of DSD, where one
    /// filter would be too large. The two forms differ by less than -285 dB (blended and minimum phase: -240 dB).
    pub fn chain(&self, source: u32, output: u32) -> Option<Vec<Fir>> {
        if !self.offers(source, output) {
            return None;
        }
        let bell = self.bell(source);
        Some(match split(&bell, 2.0 * HALF_LENGTH * bell.sigma, source.min(output), source.max(output)) {
            None => vec![self.build(source, output)?],
            Some((mid, tail)) if output > source => vec![self.build(source, mid)?, linear("bell-tail", &tail, mid, output)?],
            Some((mid, tail)) => vec![linear("bell-tail", &tail, source, mid)?, self.build(mid, output)?],
        })
    }

    fn build(&self, source: u32, output: u32) -> Option<Fir> {
        let bell = self.bell(source);
        if self.minimum == 0.0 {
            return linear(self.name, &bell, source, output);
        }
        let (up, down) = ratio(source, output)?;
        let density = up.max(down);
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
