// SPDX-License-Identifier: MIT
//! One filter that doubles (or halves) the rate, used again and again. Its length sets the steepness.

use dsp_api::{Fir, Phase};
use dsp_fir_tools::exact::{bessel_i0, sinc, sum};
use dsp_fir_tools::stages::bridge;

/// The -6 dB point of every doubling, as a share of its lower rate's Nyquist frequency, whatever the length.
// SOURCE: own | docs/dsp/cascade-notes.md "The cascade": length, cut and window give the decay published by the Sautium HQPlayer atlas v1
// (2026), https://sautium.net/hqplayer/atlas/ , CC BY 4.0, for a length of 256
const CUT: (u64, u64) = (94_527, 100_000);
/// Shape of the Kaiser window for 200 dB, and for each tap of a filter too short for that.
// SOURCE: own | 20.795 from the same place; 0.112: docs/dsp/cascade-notes.md "Short lengths"
const BETA: f64 = 20.795;
const BETA_PER_TAP: f64 = 0.112;
/// Doublings of the full length; one short filter does the rest.
// SOURCE: own | as in dsp_fir_tools::stages
const MOST_DOUBLINGS: u32 = 4;

/// `length` is that of the filter of each doubling, counted in samples of its higher rate. Any even number from 32 to
/// 1,048,576.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cascade {
    pub length: u32,
}

impl Default for Cascade {
    // SOURCE: public | the setting and its default, 512 "per each 2x cascade filter": Signalyst, HQPlayer Desktop User Manual 6.3.0 (2026), section 4.7
    fn default() -> Cascade {
        Cascade { length: 512 }
    }
}

impl Cascade {
    /// The filters in the order they run. A doubling (or halving) up to four times, then, for any other ratio, a short one.
    pub fn stages(&self, source_hz: u32, output_hz: u32) -> Option<Vec<Fir>> {
        let (low, high) = (source_hz.min(output_hz), source_hz.max(output_hz));
        if low == 0 || low == high {
            return None;
        }
        let mut doublings = 0;
        while doublings < MOST_DOUBLINGS && u64::from(low) << doublings < u64::from(high) {
            doublings += 1;
        }
        let middle = low.checked_mul(1 << doublings)?;
        let rising = output_hz > source_hz;
        let mut stages = vec![self.doubling(rising)?; doublings as usize];
        if middle != high {
            if rising {
                stages.push(bridge(middle, output_hz, low)?);
            } else {
                stages.insert(0, bridge(source_hz, middle, low)?);
            }
        }
        Some(stages)
    }

    /// The filter of one doubling, or halving. It has `length - 1` taps, so that its centre falls on one.
    pub fn doubling(&self, rising: bool) -> Option<Fir> {
        if !(32..=1 << 20).contains(&self.length) || !self.length.is_multiple_of(2) {
            return None;
        }
        let half = self.length as u64 / 2 - 1;
        let beta = (BETA_PER_TAP * self.length as f64).min(BETA);
        // SOURCE: common | windowed-sinc design with a Kaiser window
        let tap = |n: u64| {
            let inside = ((half - n) as f64 / half as f64) * ((half + n) as f64 / half as f64);
            sinc(CUT.0 * n, 2 * CUT.1) * bessel_i0(beta * inside.sqrt())
        };
        let right: Vec<f64> = (0..=half).map(tap).collect();
        let (up, down) = if rising { (2, 1) } else { (1, 2) };
        let gain = up as f64 / (2.0 * sum(right.iter().copied()) - right[0]);
        let taps = right.iter().skip(1).rev().chain(&right).map(|h| h * gain).collect();
        Some(Fir { name: "cascade", up, down, taps, centre: half as f64, phase: Phase::Linear })
    }
}
