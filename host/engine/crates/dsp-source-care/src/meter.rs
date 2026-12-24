// SPDX-License-Identifier: MIT
//! Displays: level meters and spectrogram columns. Safe to run in the audio thread: no allocation, bounded work.

use crate::dsp::{db, db_power, family, kaiser, kaiser_beta, sane};
use num_complex::Complex;
use realfft::{RealFftPlanner, RealToComplex};
use std::sync::Arc;

/// One channel's meter: peak hold, peak-to-peak and RMS, each in dBFS.
/// SOURCE: public | the three readings: HQPlayer Desktop manual 6.3.0, p. 53
pub struct LevelMeter {
    frame: usize,
    fill: usize,
    low: f64,
    high: f64,
    square: f64,
    show: Levels,
    mean_square: f64,
    swing: f64,
    hold: f64,
    held: usize,
    keep: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Levels {
    /// Highest sample of the last 1.5 s, then falling.
    pub hold_db: f64,
    /// Half the distance between the highest and the lowest sample; equals the peak of a symmetrical wave.
    pub swing_db: f64,
    /// RMS over about 0.3 s; a full-scale sine reads -3.01.
    pub rms_db: f64,
}

const SILENT: Levels = Levels { hold_db: -400.0, swing_db: -400.0, rms_db: -400.0 };
/// Ballistics. SOURCE: common | programme meters: 300 ms integration, 20 dB fall in 1.7 s (IEC 60268-18, from memory); hold: own | docs/dsp/source-care-notes.md "Levels and displays"
const FRAME_S: f64 = 0.01;
const RMS_S: f64 = 0.3;
const FALL_DB_PER_S: f64 = 20.0 / 1.7;
const HOLD_S: f64 = 1.5;

impl LevelMeter {
    pub fn new(rate: u32) -> Self {
        let keep = 10f64.powf(-FALL_DB_PER_S * FRAME_S / 20.0);
        LevelMeter {
            frame: (rate as f64 * FRAME_S) as usize,
            fill: 0,
            low: f64::INFINITY,
            high: f64::NEG_INFINITY,
            square: 0.0,
            show: SILENT,
            mean_square: 0.0,
            swing: 0.0,
            hold: 0.0,
            held: 0,
            keep,
        }
    }

    pub fn push(&mut self, x: &[f64]) {
        for &v in x {
            let v = sane(v);
            self.low = self.low.min(v);
            self.high = self.high.max(v);
            self.square += v * v;
            self.fill += 1;
            if self.fill == self.frame {
                self.tick();
            }
        }
    }

    fn tick(&mut self) {
        let peak = self.high.max(-self.low);
        self.swing = ((self.high - self.low) / 2.0).max(self.swing * self.keep);
        let new = 1.0 - (-FRAME_S / RMS_S).exp();
        self.mean_square += new * (self.square / self.frame as f64 - self.mean_square);
        if peak >= self.hold {
            (self.hold, self.held) = (peak, 0);
        } else {
            self.held += 1;
            if self.held as f64 * FRAME_S > HOLD_S {
                self.hold = peak.max(self.hold * self.keep);
            }
        }
        self.show = Levels { hold_db: db(self.hold), swing_db: db(self.swing), rms_db: db_power(self.mean_square) };
        (self.fill, self.low, self.high, self.square) = (0, f64::INFINITY, f64::NEG_INFINITY, 0.0);
    }

    /// What to show now. Changes every 10 ms of music.
    pub fn levels(&self) -> Levels {
        self.show
    }

    pub fn reset(&mut self) {
        (self.fill, self.low, self.high, self.square) = (0, f64::INFINITY, f64::NEG_INFINITY, 0.0);
        (self.mean_square, self.swing, self.hold, self.held) = (0.0, 0.0, 0.0, 0);
        self.show = SILENT;
    }
}

/// A frequency worth a line in the display.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mark {
    /// Half the base rate: the most a 44.1 or 48 kHz file can hold.
    Base(f64),
    /// Half of 2, 4, 8 ... times the base rate.
    Multiple(f64),
}

/// The marks for a sample rate, up to half of it.
/// SOURCE: public | HQPlayer Desktop manual 6.3.0, p. 53 (base rate's Nyquist and "subsequent sub-band Nyquist frequencies")
pub fn marks(rate: u32) -> Vec<Mark> {
    let (base, times) = family(rate);
    let mut out = vec![Mark::Base(base as f64 / 2.0)];
    let mut m = 2;
    while m <= times {
        out.push(Mark::Multiple((base * m) as f64 / 2.0));
        m *= 2;
    }
    out
}

/// Word length of the source, for the colour scale.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Word {
    Int(u32),
    Float64,
}

/// One channel's spectrogram: a column of levels every quarter window.
pub struct Spectrogram {
    size: usize,
    hop: usize,
    fft: Arc<dyn RealToComplex<f64>>,
    window: Vec<f64>,
    ring: Vec<f64>,
    clock: usize,
    due: usize,
    time: Vec<f64>,
    spec: Vec<Complex<f64>>,
    scratch: Vec<Complex<f64>>,
    column: Vec<f32>,
    floor_db: f64,
}

/// Window length at the base rate: 93 ms, 10.8 Hz a bin. SOURCE: own | docs/dsp/source-care-notes.md "Levels and displays"
const WINDOW: usize = 4096;

impl Spectrogram {
    pub fn new(rate: u32, word: Word) -> Self {
        let size = WINDOW * (family(rate).1 as usize).next_power_of_two();
        // Black is what a noise-free file of this word length can still show: the level of its rounding noise in one
        // bin, 10 dB lower. For 64-bit floats -300 dB, as the public figure has it.
        // SOURCE: public | J. Laako, https://community.roonlabs.com/t/166213/1822 (-300 dB for a 64-bit source); rest: own | docs/dsp/source-care-notes.md "Levels and displays"
        let floor_db = match word {
            Word::Int(bits) => (-6.02 * bits as f64 - db_power(size as f64 / 2.0) - 10.0).max(-300.0),
            Word::Float64 => -300.0,
        };
        // side lobes just under black, so that the main lobe is no wider than the scale needs
        let beta = kaiser_beta(10.0 - floor_db);
        let mid = (size - 1) as f64 / 2.0;
        let mut window: Vec<f64> = (0..size).map(|i| kaiser((i as f64 - mid) / mid, beta)).collect();
        let sum: f64 = window.iter().sum();
        window.iter_mut().for_each(|w| *w *= 2.0 / sum); // a sine of peak 1 reads 0 dB
        let fft = RealFftPlanner::<f64>::new().plan_fft_forward(size);
        Spectrogram {
            size,
            hop: size / 4,
            window,
            ring: vec![0.0; 2 * size],
            clock: 0,
            due: size / 4,
            time: vec![0.0; size],
            spec: fft.make_output_vec(),
            scratch: fft.make_scratch_vec(),
            column: vec![0.0; size / 2 + 1],
            floor_db,
            fft,
        }
    }

    /// Calls `show` with each finished column: levels in dBFS from 0 Hz to half the sample rate.
    pub fn push(&mut self, mut x: &[f64], mut show: impl FnMut(&[f32])) {
        while !x.is_empty() {
            let n = self.due.min(x.len());
            for &v in &x[..n] {
                self.ring[self.clock] = sane(v);
                self.ring[self.clock + self.size] = sane(v);
                self.clock = (self.clock + 1) % self.size;
            }
            x = &x[n..];
            self.due -= n;
            if self.due == 0 {
                self.due = self.hop;
                let newest = &self.ring[self.clock..self.clock + self.size];
                for ((t, v), w) in self.time.iter_mut().zip(newest).zip(&self.window) {
                    *t = v * w;
                }
                self.fft.process_with_scratch(&mut self.time, &mut self.spec, &mut self.scratch).expect("lengths match");
                for (c, s) in self.column.iter_mut().zip(&self.spec) {
                    *c = db_power(s.norm_sqr()) as f32;
                }
                // SOURCE: common | one-sided real DFT. DC and Nyquist have no negative frequency partner.
                self.column[0] = db_power(self.spec[0].norm_sqr() * 0.25) as f32;
                self.column[self.size / 2] = db_power(self.spec[self.size / 2].norm_sqr() * 0.25) as f32;
                show(&self.column);
            }
        }
    }

    /// Hz between two entries of a column.
    pub fn bin_hz(&self, rate: u32) -> f64 {
        rate as f64 / self.size as f64
    }

    /// Samples between columns.
    pub fn hop(&self) -> usize {
        self.hop
    }

    /// The level to paint black.
    pub fn floor_db(&self) -> f64 {
        self.floor_db
    }

    /// Place on the colour scale: 0 black, 1 the brightest colour.
    pub fn shade(&self, level_db: f32) -> f32 {
        (1.0 - level_db / self.floor_db as f32).clamp(0.0, 1.0)
    }

    pub fn reset(&mut self) {
        self.ring.fill(0.0);
        (self.clock, self.due) = (0, self.hop);
    }
}
