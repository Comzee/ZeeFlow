// SPDX-License-Identifier: MIT
//! Power spectra. Levels are dB against a sine of 0 dBFS, which is 50 % modulation: a sine of 0.5 in bits of +-1.

use rustfft::{FftPlanner, num_complex::Complex64};
use std::f64::consts::PI;

pub fn db(power: f64) -> f64 {
    10.0 * (power + 1e-40).log10()
}

/// One windowed transform. The window is sin^12: its side lobes fall by 78 dB per octave, so that the strong noise near the end of a DSD
/// spectrum does not reach the audio band.
pub struct Transform {
    pub bin_hz: f64,
    pub bins: Vec<Complex64>,
}

/// Bins on each side of a tone that belong to it.
const LOBE: f64 = 8.0;

impl Transform {
    /// `x`: values at `rate_hz` in bits of +-1.
    pub fn new(x: &[f64], rate_hz: f64) -> Transform {
        let n = x.len();
        let window = |i: usize| (PI * i as f64 / n as f64).sin().powi(12);
        let energy: f64 = (0..n).map(|i| window(i).powi(2)).sum();
        // so that the squares of the positive bins add up to the power against that of a sine of 0.5
        let scale = (2.0 / (energy * n as f64) / 0.125).sqrt();
        let mut bins: Vec<Complex64> = x.iter().enumerate().map(|(i, v)| Complex64::new(v * window(i) * scale, 0.0)).collect();
        FftPlanner::new().plan_fft_forward(n).process(&mut bins);
        bins.truncate(n / 2);
        bins.shrink_to_fit();
        Transform { bin_hz: rate_hz / n as f64, bins }
    }
    pub fn powers(&self) -> Spectrum {
        Spectrum { bin_hz: self.bin_hz, power: self.bins.iter().map(|b| b.norm_sqr()).collect() }
    }
    /// The bin nearest to `hz`.
    pub fn at(&self, hz: f64) -> Complex64 {
        self.bins[(hz / self.bin_hz).round() as usize]
    }
}

#[derive(Clone)]
pub struct Spectrum {
    pub bin_hz: f64,
    pub power: Vec<f64>,
}

impl Spectrum {
    /// Power from `lo` to `hi`, without the tones named. dB.
    pub fn band(&self, lo: f64, hi: f64, without: &[f64]) -> f64 {
        db(self.weighted(lo, hi, without, |_| 1.0))
    }
    /// The audio band, 20 Hz to 20 kHz. dB.
    pub fn audio(&self, without: &[f64]) -> f64 {
        self.band(20.0, 20e3, without)
    }
    /// Power above 20 kHz behind an analogue low-pass (Butterworth of that order). dB.
    pub fn ultrasound_behind(&self, corner_hz: f64, order: i32) -> f64 {
        db(self.weighted(20e3, f64::MAX, &[], |f| 1.0 / (1.0 + (f / corner_hz).powi(2 * order))))
    }
    /// After the high-frequency noise rule of the SACD format (Scarlet Book part 2, annex D): 40 to 100 kHz between slopes of fifth order. dB; the format allows -20.
    pub fn sacd_noise(&self) -> f64 {
        db(self.weighted(1.0, f64::MAX, &[], |f| 1.0 / ((1.0 + (40e3 / f).powi(10)) * (1.0 + (f / 100e3).powi(10)))))
    }
    fn weighted(&self, lo: f64, hi: f64, without: &[f64], weight: impl Fn(f64) -> f64) -> f64 {
        let last = self.power.len().min(((hi / self.bin_hz).floor() as usize).saturating_add(1));
        (((lo / self.bin_hz).ceil() as usize).max(1)..last)
            .map(|i| (i, i as f64 * self.bin_hz))
            .filter(|(_, f)| without.iter().all(|t| (f - t).abs() > LOBE * self.bin_hz))
            .map(|(i, f)| self.power[i] * weight(f))
            .sum()
    }
    /// Mean density over 4 % around `hz`, dB per Hz.
    pub fn density(&self, hz: f64) -> f64 {
        let (a, b) = ((hz * 0.98 / self.bin_hz) as usize, (hz * 1.02 / self.bin_hz) as usize + 1);
        db(self.power[a..b].iter().sum::<f64>() / ((b - a) as f64 * self.bin_hz))
    }
    /// How far the highest line between `lo` and `hi` stands above the median of the 24 bins nearest to it: (dB, Hz).
    pub fn highest_line(&self, lo: f64, hi: f64) -> (f64, f64) {
        let (a, b) = (((lo / self.bin_hz) as usize).max(20), ((hi / self.bin_hz) as usize).min(self.power.len() - 20));
        let height = |i: usize| {
            // the window spreads a line over 3 bins on each side
            let mut around: Vec<f64> = (4..16).flat_map(|d| [self.power[i - d], self.power[i + d]]).collect();
            around.sort_by(f64::total_cmp);
            (db(self.power[i]) - db(around[12]), i as f64 * self.bin_hz)
        };
        (a..b).map(height).max_by(|a, b| a.0.total_cmp(&b.0)).unwrap_or((0.0, 0.0))
    }
}
