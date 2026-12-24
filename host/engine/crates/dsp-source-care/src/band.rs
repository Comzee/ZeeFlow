// SPDX-License-Identifier: MIT
//! What the long-term spectrum of a file says about its last filter and its true rate. For library scans.
//! SOURCE: research | docs/research/dsp/12-decimation-adc-src-quality-mqa/spectral-forensics.md 5.1 and 6 (classes, notch test, cliff of 30 dB)

use crate::dsp::{db_power, family, kaiser, sane};
use num_complex::Complex;
use realfft::{RealFftPlanner, RealToComplex};
use std::sync::Arc;

/// The top of the band.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Top {
    /// Nothing up there to judge by: too quiet, or (in a scan) only steady noise such as that of 16 bits, which would
    /// fill any notch.
    Unknown,
    /// Nothing above this frequency. By a filter, a codec or the music itself; the file cannot say which.
    Empty { above_hz: f64 },
    /// Full to the edge, with the notch that only a filter that folds nothing leaves, and only if nothing was
    /// done afterwards.
    Clean,
    /// Full to the edge without the notch: a filter that folds, or clipping, limiting or mixing after a clean one.
    Open,
    /// A file at 2x or more whose content stops at the edge of a lower rate.
    Upsampled { from_hz: f64 },
    /// A file at 2x or more with content above the base rate's edge.
    Extended,
}

/// Spectrum window at the base rate: 0.67 Hz a bin at 44.1 kHz, needed to see the notch.
/// SOURCE: research | docs/research/dsp/12-decimation-adc-src-quality-mqa/spectral-forensics.md 5.1
const WINDOW: usize = 65_536;

/// Averages the power spectrum of any number of channels.
pub struct LongSpectrum {
    rate: u32,
    size: usize,
    fft: Arc<dyn RealToComplex<f64>>,
    window: Vec<f64>,
    time: Vec<f64>,
    spec: Vec<Complex<f64>>,
    scratch: Vec<Complex<f64>>,
    pending: Vec<Vec<f64>>,
    power: Vec<f64>,
    frames: u64,
}

impl LongSpectrum {
    pub fn new(rate: u32, channels: usize) -> Self {
        // SOURCE: own | docs/dsp/source-care-notes.md "Spectrum memory". Only base rates use the 12 Hz notch.
        let size = WINDOW;
        let mid = (size - 1) as f64 / 2.0;
        // beta 20: side lobes 150 dB down, under the noise of 24 bits. SOURCE: common | Kaiser window
        let window: Vec<f64> = (0..size).map(|i| kaiser((i as f64 - mid) / mid, 20.0)).collect();
        let scale = (2.0 / window.iter().map(|w| w * w).sum::<f64>() / rate as f64).sqrt(); // one-sided density per Hz
        let fft = RealFftPlanner::<f64>::new().plan_fft_forward(size);
        LongSpectrum {
            rate,
            size,
            window: window.iter().map(|w| w * scale).collect(),
            time: vec![0.0; size],
            spec: fft.make_output_vec(),
            scratch: fft.make_scratch_vec(),
            pending: (0..channels).map(|_| Vec::with_capacity(size)).collect(),
            power: vec![0.0; size / 2 + 1],
            frames: 0,
            fft,
        }
    }

    pub fn push(&mut self, channels: &[&[f64]]) {
        // SOURCE: own | docs/dsp/source-care-notes.md "Spectrum memory". Always add frames in time, channel order.
        let n = channels.iter().map(|c| c.len()).min().unwrap_or(0);
        let mut from = 0;
        while from < n {
            let Some(first) = self.pending.first() else { return };
            let take = (self.size - first.len()).min(n - from);
            for (i, pending) in self.pending.iter_mut().enumerate() {
                if let Some(x) = channels.get(i) {
                    pending.extend(x[from..from + take].iter().map(|&v| sane(v)));
                } else {
                    pending.resize(pending.len() + take, 0.0);
                }
                if pending.len() == self.size {
                    for ((t, v), w) in self.time.iter_mut().zip(pending.iter()).zip(&self.window) {
                        *t = v * w;
                    }
                    if self.fft.process_with_scratch(&mut self.time, &mut self.spec, &mut self.scratch).is_ok() {
                        for (p, s) in self.power.iter_mut().zip(&self.spec) { *p += s.norm_sqr(); }
                        self.frames += 1;
                    }
                    pending.drain(..self.size / 2);
                }
            }
            from += take;
        }
    }

    /// Mean density in dBFS per Hz.
    pub fn level(&self, from_hz: f64, to_hz: f64) -> f64 {
        let hz = self.rate as f64 / self.size as f64;
        let a = ((from_hz / hz).ceil() as usize).min(self.power.len() - 1);
        let b = ((to_hz / hz).floor() as usize).clamp(a, self.power.len() - 1);
        db_power(self.power[a..=b].iter().sum::<f64>() / (b - a + 1) as f64 / self.frames.max(1) as f64)
    }

    /// Whether noise rises above the audio band: shaped converter or DSD noise.
    pub fn rising_noise(&self) -> bool {
        let own = self.rate as f64 / 2.0;
        // 10 dB. SOURCE: own | docs/dsp/source-care-notes.md "Levels and displays"
        own > 80_000.0 && self.level(60_000.0, own.min(90_000.0)) > self.level(28_000.0, 40_000.0) + 10.0
    }

    pub fn top(&self) -> Top {
        if self.frames == 0 {
            return Top::Unknown;
        }
        let (base, times) = family(self.rate);
        let own = self.rate as f64 / 2.0;
        if times >= 2 {
            // the step across the edges of lower rates, highest first
            let mut m = times;
            while m >= 1 {
                for b in [48_000.0, 44_100.0] {
                    let edge = b * m as f64 / 2.0;
                    let here = self.level(edge * 0.90, edge * 0.95);
                    // A gentle upsampler leaves images of a 44.1 kHz file up to 24 kHz. Only a band still full just
                    // under 24 kHz speaks for 48 kHz. SOURCE: own | docs/dsp/source-care-notes.md "The counter"
                    let full = b < 48_000.0 || self.level(edge * 0.967, edge * 0.983) > self.level(edge * 0.83, edge * 0.87) - 25.0;
                    if edge < own * 0.95 && full && here > -170.0 && here - self.level(edge * 1.03, (edge * 1.12).min(own * 0.99)) > 30.0 {
                        return Top::Upsampled { from_hz: 2.0 * edge };
                    }
                }
                m /= 2;
            }
            return Top::Extended;
        }
        let k = base as f64 / 44_100.0;
        let trend = self.level(12_000.0 * k, 15_000.0 * k);
        let near = self.level(21_000.0 * k, 21_800.0 * k);
        if trend < -160.0 {
            return Top::Unknown;
        }
        // Highest 200 Hz band within 40 dB of the middle treble. This and the 20 and 35 dB below: SOURCE: own | docs/dsp/source-care-notes.md "Levels and displays"
        let edge = (0..100).map(|i| own - 100.0 - i as f64 * 200.0).find(|f| self.level(f - 100.0, f + 100.0) > trend - 40.0);
        if let Some(edge) = edge {
            let drop = self.level(edge - 700.0, edge - 300.0) - self.level(edge + 300.0, (edge + 700.0).min(own - 50.0));
            if edge < 21_300.0 * k && drop > 20.0 {
                return Top::Empty { above_hz: edge };
            }
        }
        if self.level(21_450.0 * k, 21_550.0 * k) < trend - 35.0 {
            return Top::Empty { above_hz: edge.unwrap_or(0.0) };
        }
        // The notch: 21 to 21.8 kHz, continued along its own slope, against the last 12 Hz.
        let slope = self.level(21_500.0 * k, 21_800.0 * k) - self.level(21_000.0 * k, 21_300.0 * k);
        let expected = near + slope.clamp(-20.0, 0.0) * 650.0 / 500.0;
        if expected - self.level(own - 12.0, own) > 20.0 { Top::Clean } else { Top::Open }
    }
}
