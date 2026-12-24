// SPDX-License-Identifier: MIT
//! Five upsampling filters for recordings whose converter folded sound back at the edge of the band: they close before the
//! fault, over about 3 kHz.
//!
//! A file that was upsampled before has its fault at the old edge. [`CleanEdge::for_edge`] moves the filter there; the scan
//! tells where ([`crate::scan::Report::incident_edge_hz`]).

use crate::dsp::{kaiser, sinc};
use dsp_api::{Fir, FirDesign, Phase};

/// The middle of the edge (-6 dB) and the samples on each side, at 44.1 and at 88.2 kHz.
/// SOURCE: public | the -6 dB points that the Sautium atlas measured for three filters of this purpose, near 19.4 and 31.9 kHz
/// (CC BY 4.0), https://sautium.net/hqplayer/concepts/aclean-filters/
/// SOURCE: own | docs/dsp/source-care-notes.md "Clean edges" (lengths)
const LOW: (f64, f64, f64) = (44_100.0, 19_350.0, 80.0);
const HIGH: (f64, f64, f64) = (88_200.0, 31_900.0, 40.0);
/// Kaiser windows. A larger beta closes more gently and rings a little less.
/// SOURCE: own | docs/dsp/source-care-notes.md "Clean edges"
const ROUND: f64 = 30.0;
const TIGHT: f64 = 22.0;
/// The most taps a design may have.
const MOST: usize = 4_000_000;

#[derive(Clone, Copy, Debug)]
enum Window {
    Kaiser(f64),
    Bell,
    Wide,
    Steep,
}

impl Window {
    // SOURCE: own | docs/dsp/source-care-notes.md "Three measured falls". Symmetric edges, in units of the original rate.
    fn centre(high: bool) -> f64 {
        if high { 0.3625 } else { 0.44 }
    }

    // SOURCE: public | Sautium, HQPlayer atlas v1, 2026, https://sautium.net/hqplayer/concepts/aclean-filters/ (CC BY 4.0)
    // SOURCE: own | docs/dsp/source-care-notes.md "Three measured falls". Gaussian quantile fit and polynomial Kaiser fits.
    fn value(self, t: f64, high: bool) -> f64 {
        if matches!(self, Self::Bell) {
            let sigma = if high { 2.26123 / 88.2 } else { 0.56082 / 44.1 };
            return (-0.5 * (std::f64::consts::TAU * t * sigma).powi(2)).exp();
        }
        let radius = if high { LOW.2 * 2.0 / 4.024 } else { LOW.2 };
        let u = t / radius;
        if u > 1.0 { return 0.0; }
        let x = 10.0 * u * u;
        if matches!(self, Self::Wide) {
            kaiser(u, 28.0) * (1.0 - x * (0.95333162 + x * (0.01696604 + x * 0.00141390)))
        } else {
            kaiser(u, 23.625) * (1.0 + x * (0.02649632 + x * 0.00199420))
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct CleanEdge {
    name: &'static str,
    window: Window,
    edge_hz: Option<f64>,
}

impl CleanEdge {
    /// Untouched to 18.3 kHz with a CD, -48 dB at 20.6 kHz.
    pub const fn round() -> Self {
        CleanEdge { name: "clean-edge-round", window: Window::Kaiser(ROUND), edge_hz: None }
    }
    /// Untouched to 18.4 kHz, -64 dB at 20.6 kHz.
    pub const fn tight() -> Self {
        CleanEdge { name: "clean-edge-tight", window: Window::Kaiser(TIGHT), edge_hz: None }
    }
    /// Smoothest tail, 0.1 dB down near 18.13 kHz at CD rate.
    pub const fn bell() -> Self {
        CleanEdge { name: "clean-edge-bell", window: Window::Bell, edge_hz: None }
    }
    /// Shortest ringing above -60 dB, a longer quiet tail.
    pub const fn wide() -> Self {
        CleanEdge { name: "clean-edge-wide", window: Window::Wide, edge_hz: None }
    }
    /// Keeps the most treble of the three measured falls.
    pub const fn steep() -> Self {
        CleanEdge { name: "clean-edge-steep", window: Window::Steep, edge_hz: None }
    }

    /// For an upsampled file: `edge_hz` is half the rate it came from.
    pub fn for_edge(self, edge_hz: f64) -> Self {
        CleanEdge { edge_hz: Some(edge_hz), ..self }
    }
    /// Taps on each side of the middle, for a file whose old rate was `old`.
    fn half(source_hz: u32, output_hz: u32, old: f64) -> usize {
        let up = (output_hz / gcd(source_hz, output_hz)) as f64;
        (if old >= HIGH.0 { HIGH.2 } else { LOW.2 } * source_hz as f64 * up / old).ceil() as usize
    }
    /// Any rate from 44.1 kHz to the same or a higher one, unless the ratio is so odd that the table grows out of hand.
    pub fn offers(source_hz: u32, output_hz: u32) -> bool {
        source_hz >= 44_100 && output_hz >= source_hz && 2 * Self::half(source_hz, output_hz, source_hz as f64) < MOST
    }
}

fn gcd(a: u32, b: u32) -> u32 {
    if b == 0 { a } else { gcd(b, a % b) }
}

impl FirDesign for CleanEdge {
    fn name(&self) -> &'static str {
        self.name
    }

    fn design(&self, source_hz: u32, output_hz: u32) -> Option<Fir> {
        if !Self::offers(source_hz, output_hz) {
            return None;
        }
        let common = gcd(source_hz, output_hz);
        let (up, down) = (output_hz / common, source_hz / common);
        let old = 2.0 * self.edge_hz.unwrap_or(source_hz as f64 / 2.0);
        if !(old >= 44_099.0 && old <= source_hz as f64) {
            return None;
        }
        let (unit, middle, _) = if old >= HIGH.0 { HIGH } else { LOW };
        let grid = source_hz as f64 * up as f64; // the rate the taps run at
        let half = Self::half(source_hz, output_hz, old);
        if 2 * half >= MOST {
            return None;
        }
        let cut = middle * old / unit / grid;
        // The Bessel function costs time and the taps are symmetrical: half of them are computed.
        // SOURCE: common | windowed sinc, with t in samples at the original rate
        let high = old >= HIGH.0;
        let side: Vec<f64> = (0..=half).map(|i| match self.window {
            Window::Kaiser(beta) => sinc(2.0 * cut * i as f64) * kaiser(i as f64 / half as f64, beta),
            window => {
                let t = i as f64 * old / grid;
                sinc(2.0 * Window::centre(high) * t) * window.value(t, high)
            }
        }).collect();
        let mut taps: Vec<f64> = side[1..].iter().rev().chain(&side).copied().collect();
        let sum = side[0] + 2.0 * side[1..].iter().rev().sum::<f64>();
        taps.iter_mut().for_each(|t| *t *= up as f64 / sum);
        Some(Fir { name: self.name, up, down, taps, centre: half as f64, phase: Phase::Linear })
    }
}
