// SPDX-License-Identifier: MIT
//! Clean-up filters: thirteen same-rate low-passes against noise, distortion and false high-resolution content.

use dsp_api::{Fir, FirDesign, Phase};
use crate::dsp::{family, kaiser, kaiser_len, lowpass, minimum_phase, sinc, unit_sum};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CleanupFilter {
    /// Brick wall at 18 kHz: for a distorted or noisy top.
    Wall18Linear,
    Wall18Minimum,
    /// Sharp cut above 20 kHz: for false high-resolution files.
    Edge20Linear,
    Edge20Minimum,
    /// Gentle Gaussian edges that hardly ring: for tape bias, ultrasonic noise, shaped converter noise.
    Soft30,
    Soft40,
    Soft50,
    /// The same three places with an edge that stays flat longer and closes completely: 26, 34 and 37 kHz untouched,
    /// for a little more ringing.
    Slope30,
    Slope40,
    Slope50,
    /// Sharp cut at the top of what a file at 2, 4 or 8 times the base rate can hold.
    Band2x,
    Band4x,
    Band8x,
}

use CleanupFilter::*;

/// Design figure for the stop band of the sharp filters, dB. Kaiser's formula is a few dB optimistic; the filters
/// reach 150 dB at every rate, under the noise of 24 bits (-144.5 dBFS). SOURCE: own | docs/dsp/source-care-notes.md "Clean-up filters"
const ATTEN: f64 = 160.0;
/// Pass and stop edge of the wall. 18 kHz is the public figure; 18.4 kHz lies under every fold of the converters
/// with a stop band at 0.58 to 0.5827 of 44.1 kHz (18.403 kHz and up) and under a 19 kHz pilot tone.
/// SOURCE: public | HQPlayer Desktop manual 6.3.0, p. 54 (18 kHz); converter edges: docs/research/dsp/12-decimation-adc-src-quality-mqa/adc-and-decimation-chains.md, 3
/// SOURCE: own | docs/dsp/source-care-notes.md "Clean-up filters", design/cleanup_design.py edges (18.4 kHz)
const WALL: (f64, f64) = (18_000.0, 18_400.0);
/// Pass and stop edge of the 20 kHz cut: flat to 20 kHz, gone before 22.05 kHz.
/// SOURCE: public | HQPlayer Desktop manual 6.3.0, p. 54 (20 kHz)
/// SOURCE: own | docs/dsp/source-care-notes.md "Clean-up filters" (22 kHz)
const EDGE: (f64, f64) = (20_000.0, 22_000.0);
/// A soft filter is as gentle as it can be while losing 0.1 dB at 20 kHz: its Gaussian edge has a width (standard
/// deviation) of (centre - 20 kHz) / 2.273. SOURCE: own | docs/dsp/source-care-notes.md "Clean-up filters", design/cleanup_design.py
const SOFT_REACH: f64 = 2.273;

impl CleanupFilter {
    pub const ALL: [CleanupFilter; 13] =
        [Wall18Linear, Wall18Minimum, Edge20Linear, Edge20Minimum, Soft30, Soft40, Soft50, Slope30, Slope40, Slope50, Band2x, Band4x, Band8x];

    pub fn name(self) -> &'static str {
        match self {
            Wall18Linear => "wall18-linear",
            Wall18Minimum => "wall18-minimum",
            Edge20Linear => "edge20-linear",
            Edge20Minimum => "edge20-minimum",
            Soft30 => "soft30",
            Soft40 => "soft40",
            Soft50 => "soft50",
            Slope30 => "slope30",
            Slope40 => "slope40",
            Slope50 => "slope50",
            Band2x => "band2x",
            Band4x => "band4x",
            Band8x => "band8x",
        }
    }

    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|f| f.name() == name)
    }

    /// What it is called in a list, and what one gains and pays.
    pub fn text(self) -> (&'static str, &'static str) {
        match self {
            Wall18Linear => ("Wall at 18 kHz", "Takes away everything above 18.4 kHz: false treble, folded sound, pilot tones. Rings 4 ms on each side."),
            Wall18Minimum => ("Wall at 18 kHz, minimum phase", "The same without ringing before a sound; 12 ms after it."),
            Edge20Linear => ("Cut above 20 kHz", "Untouched to 20.4 kHz, closed from 21.9. Rings 1.2 ms on each side. For high-rate files that hold no more than a CD does."),
            Edge20Minimum => ("Cut above 20 kHz, minimum phase", "The same without ringing before a sound, longer after it."),
            Soft30 => ("Soft, from 20 to 49 kHz", "Rings 0.09 ms. 0.1 dB less at 20 kHz. For tape hiss and ultrasonic noise."),
            Soft40 => ("Softer, from 20 to 78 kHz", "Rings 0.05 ms, lets more noise through."),
            Soft50 => ("Softest, from 20 to 106 kHz", "Rings 0.04 ms, takes only the far ultrasound."),
            Slope30 => ("Slope, 26 to 37 kHz", "Untouched to 26 kHz, then closed. Rings twice as long as the soft one, 0.2 ms."),
            Slope40 => ("Slope, 34 to 50 kHz", "Untouched to 34 kHz, then closed."),
            Slope50 => ("Slope, 37 to 73 kHz", "Untouched to 37 kHz, then closed. Rings 0.07 ms."),
            Band2x => ("Cut at 44.1 or 48 kHz", "For a file at 4x and more that holds no more than one at 2x."),
            Band4x => ("Cut at 88.2 or 96 kHz", "For a file at 8x and more that holds no more than one at 4x."),
            Band8x => ("Cut at 176.4 or 192 kHz", "For a file at 16x that holds no more than one at 8x."),
        }
    }

    /// Measured with `examples/bench.rs` at 705.6 kHz, the most it takes; per sample and channel.
    pub fn ns_at_705_600_hz(self) -> f32 {
        match self {
            Wall18Linear | Wall18Minimum => 24.0,
            Edge20Linear | Edge20Minimum => 10.5,
            _ => 8.0,
        }
    }

    /// Whether there is anything above its edge to remove. Cheap: designs nothing.
    pub fn offers(self, rate: u32) -> bool {
        let (base, times) = family(rate);
        let half = rate as f64 / 2.0;
        match self {
            Wall18Linear | Wall18Minimum => WALL.1 <= half,
            Edge20Linear | Edge20Minimum => EDGE.1 <= half,
            Soft30 => half > 30_000.0,
            Soft40 => half > 40_000.0,
            Soft50 => half > 50_000.0,
            Slope30 => half >= 38_000.0,
            Slope40 => half >= 44_000.0,
            Slope50 => half >= 78_000.0,
            Band2x => times > 2 && rate > 2 * base,
            Band4x => times > 4,
            Band8x => times > 8,
        }
    }

    /// The filter at one sample rate; None where there is nothing above its edge to remove.
    pub fn fir(self, rate: u32) -> Option<Fir> {
        let (base, _) = family(rate);
        let (taps, phase) = match self {
            Wall18Linear => (sharp(rate, WALL)?, Phase::Linear),
            Wall18Minimum => (sharp_minimum(rate, WALL)?, Phase::Minimum),
            Edge20Linear => (sharp(rate, EDGE)?, Phase::Linear),
            Edge20Minimum => (sharp_minimum(rate, EDGE)?, Phase::Minimum),
            Soft30 => (soft(rate, 30_000.0)?, Phase::Linear),
            Soft40 => (soft(rate, 40_000.0)?, Phase::Linear),
            Soft50 => (soft(rate, 50_000.0)?, Phase::Linear),
            Slope30 => (slope(rate, 30_000.0, 16_000.0)?, Phase::Linear),
            // where the file ends early the slope is steeper, down to 8 kHz wide
            Slope40 => (slope(rate, 40_000.0, (rate as f64 - 80_000.0).clamp(8_000.0, 24_000.0))?, Phase::Linear),
            Slope50 => (slope(rate, 50_000.0, 56_000.0)?, Phase::Linear),
            Band2x | Band4x | Band8x => {
                let times = match self { Band2x => 2, Band4x => 4, _ => 8 };
                if rate <= base * times {
                    return None;
                }
                // "at 2x" read as: what a file at twice the base rate can hold. SOURCE: own | docs/dsp/source-care-notes.md "Clean-up filters"
                let top = (base * times) as f64 / 2.0;
                (sharp(rate, (top * 20.0 / 22.05, top))?, Phase::Linear)
            }
        };
        let centre = match phase {
            Phase::Linear => (taps.len() - 1) as f64 / 2.0,
            // delay of the lowest frequencies. SOURCE: common | group delay at 0 Hz is the centroid of the taps
            _ => taps.iter().enumerate().map(|(i, t)| i as f64 * t).sum(),
        };
        Some(Fir { name: self.name(), up: 1, down: 1, taps, centre, phase })
    }
}

impl FirDesign for CleanupFilter {
    fn name(&self) -> &'static str {
        CleanupFilter::name(*self)
    }
    fn design(&self, source_hz: u32, output_hz: u32) -> Option<Fir> {
        if source_hz == output_hz { self.fir(source_hz) } else { None }
    }
}

fn sharp(rate: u32, (pass, stop): (f64, f64)) -> Option<Vec<f64>> {
    let fs = rate as f64;
    (stop <= fs / 2.0).then(|| lowpass(kaiser_len(ATTEN, (stop - pass) / fs), (pass + stop) / 2.0 / fs, ATTEN))
}

/// Up to 768 kHz the minimum-phase filter comes straight from the cepstrum. At DSD rates that transform would need
/// gigabytes, so the filter is made at 352.8 or 384 kHz, spread out with zeros, and a second, short minimum-phase
/// low-pass takes away the images. The product of two minimum-phase filters is minimum phase.
/// SOURCE: common | interpolated FIR filters (Neuvo, Dong & Mitra 1984)
fn sharp_minimum(rate: u32, edges: (f64, f64)) -> Option<Vec<f64>> {
    let (base, _) = family(rate);
    let times = (rate / (8 * base)).max(1) as usize;
    if rate <= 768_000 || times == 1 {
        return sharp(rate, edges).map(|t| minimum_phase(&t));
    }
    let slow = minimum_phase(&sharp(rate / times as u32, edges)?);
    let image = (rate / times as u32) as f64 - edges.1;
    let smooth = minimum_phase(&sharp(rate, (edges.1, image))?);
    let mut taps = vec![0.0; (slow.len() - 1) * times + smooth.len()];
    for (i, a) in slow.iter().enumerate() {
        for (t, b) in taps[i * times..].iter_mut().zip(&smooth) {
            *t += a * b;
        }
    }
    Some(unit_sum(taps))
}

/// Flat, then closed over `width` Hz around `centre`. SOURCE: common | window method with a fixed Kaiser window; radius 6.5
/// rates per width and beta 20: own | docs/dsp/source-care-notes.md "Clean-up filters" (-189 dB; 4 and 12 gave -118, 5 and 16 -133)
fn slope(rate: u32, centre: f64, width: f64) -> Option<Vec<f64>> {
    let fs = rate as f64;
    if 2.0 * centre + width > fs {
        return None;
    }
    let half = (6.5 * fs / width).ceil() as i64;
    let taps = (-half..=half).map(|i| sinc(2.0 * centre / fs * i as f64) * kaiser(i as f64 / half as f64, 20.0));
    Some(unit_sum(taps.collect()))
}

/// Ideal low-pass at `centre` whose edge is blurred by a Gaussian: in time, a sinc under a Gaussian.
/// SOURCE: common | convolution theorem; choice: own | docs/dsp/source-care-notes.md "Clean-up filters"
fn soft(rate: u32, centre: f64) -> Option<Vec<f64>> {
    let fs = rate as f64;
    if centre >= fs / 2.0 {
        return None;
    }
    let sigma = SOFT_REACH / (2.0 * std::f64::consts::PI * (centre - 20_000.0)); // seconds
    let half = (6.4 * sigma * fs).ceil() as i64; // where the Gaussian is 1e-9
    let taps = (-half..=half).map(|i| {
        let t = i as f64 / fs;
        sinc(2.0 * centre * t) * (-0.5 * (t / sigma).powi(2)).exp()
    });
    Some(unit_sum(taps.collect()))
}
