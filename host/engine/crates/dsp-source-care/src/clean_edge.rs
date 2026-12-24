// SPDX-License-Identifier: MIT
//! Two upsampling filters for recordings whose converter folded sound back at the edge of the band: they close before the
//! fault, over about 3 kHz. A third of the kind, with a Gaussian edge, is `bell-clean` in `dsp-gauss`.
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
pub struct CleanEdge {
    name: &'static str,
    beta: f64,
    edge_hz: Option<f64>,
}

impl CleanEdge {
    /// Untouched to 18.3 kHz with a CD, -48 dB at 20.6 kHz.
    pub const fn round() -> Self {
        CleanEdge { name: "clean-edge-round", beta: ROUND, edge_hz: None }
    }
    /// Untouched to 18.4 kHz, -64 dB at 20.6 kHz.
    pub const fn tight() -> Self {
        CleanEdge { name: "clean-edge-tight", beta: TIGHT, edge_hz: None }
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
        let side: Vec<f64> = (0..=half).map(|i| sinc(2.0 * cut * i as f64) * kaiser(i as f64 / half as f64, self.beta)).collect();
        let mut taps: Vec<f64> = side[1..].iter().rev().chain(&side).copied().collect();
        let sum = side[0] + 2.0 * side[1..].iter().rev().sum::<f64>();
        taps.iter_mut().for_each(|t| *t *= up as f64 / sum);
        Some(Fir { name: self.name, up, down, taps, centre: half as f64, phase: Phase::Linear })
    }
}
