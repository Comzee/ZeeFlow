// SPDX-License-Identifier: MIT
//! Noise shape -> the numbers a word loop runs on. Runs once, at start.

use num_complex::Complex64 as C;
use std::f64::consts::PI;

/// Most modes a loop can have. One mode is a zero at 0 Hz, or a pair of zeros at plus and minus one frequency.
pub const MODES: usize = 4;
/// One number per mode.
pub type Bank = [f64; MODES];

/// The noise shape wanted: where the noise transfer function has its zeros and poles.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    /// Frequencies without noise, Hz, beside 0 Hz, which always is one. Each stands for a pair of zeros.
    pub quiet_hz: &'static [f64],
    /// Poles: the frequency in Hz where the slope of each bends, and its angle to the real axis in radians.
    /// An angle stands for a pair of poles, angle 0 for a single one. There must be as many poles as zeros.
    pub bends: &'static [(f64, f64)],
    /// Factor on all frequencies ...
    pub scale: f64,
    /// ... and one more on those of the poles: below 1 the loop is calmer and its band less quiet.
    pub calm: f64,
}

/// A finished loop for words of a given length.
#[derive(Clone, Debug)]
pub struct Loop {
    /// Turn of each mode over one word: cosine and sine.
    pub turn: (Bank, Bank),
    /// What each bit of a word adds to each mode, first bit first.
    pub enter: Vec<(Bank, Bank)>,
    /// Weights that read the wanted level of the next word from the modes.
    pub read: (Bank, Bank),
    /// Share of the input that goes to the quantiser directly.
    pub direct: f64,
    /// Zeros and poles of the noise transfer function, at the word rate.
    pub zeros: Vec<C>,
    pub poles: Vec<C>,
}

impl Shape {
    /// The loop with this shape for a bit rate in Hz and words of `word` bits.
    pub fn design(&self, bit_rate: f64, word: usize) -> Loop {
        // Angle of each zero per bit.
        let angles: Vec<f64> = [0.0].iter().chain(self.quiet_hz).map(|hz| 2.0 * PI * hz * self.scale / bit_rate).collect();
        let mut zeros = vec![C::new(1.0, 0.0)];
        for a in &angles[1..] {
            zeros.extend([1.0, -1.0].map(|side| C::from_polar(1.0, side * a * word as f64)));
        }
        // SOURCE: common | bilinear transform with prewarping of a high-pass with the poles hz * exp(+-i angle), mirrored to the left half-plane
        let mut poles = vec![];
        for (hz, angle) in self.bends {
            let w = (PI * (hz * self.scale * self.calm * word as f64 / bit_rate).min(0.45)).tan();
            let sides = if *angle == 0.0 { &[0.0][..] } else { &[1.0, -1.0] };
            poles.extend(sides.iter().map(|side| C::from_polar(w, side * angle)).map(|s| (1.0 - s) / (1.0 + s)));
        }
        assert_eq!(zeros.len(), poles.len());

        let mut out = Loop {
            turn: Default::default(),
            enter: vec![Default::default(); word],
            read: Default::default(),
            direct: 1.0,
            zeros,
            poles,
        };
        for (m, &a) in angles.iter().enumerate() {
            let turn = C::from_polar(1.0, a * word as f64);
            (out.turn.0[m], out.turn.1[m]) = (turn.re, turn.im);
            // A bit that is followed by k more bits of its word has turned k times when the word ends.
            let mut flat = C::new(0.0, 0.0);
            for (n, enter) in out.enter.iter_mut().enumerate() {
                let w = C::from_polar(1.0 / word as f64, a * (word - 1 - n) as f64);
                (enter.0[m], enter.1[m]) = (w.re, w.im);
                flat += w;
            }
            // SOURCE: own | docs/dsp/dsd-words-notes.md "From sums to a level": pole placement by residues; "The direct share"
            let numerator: C = out.poles.iter().map(|p| turn - p).product();
            let denominator: C = out.zeros.iter().filter(|z| (turn - **z).norm() > 1e-12).map(|z| turn - z).product();
            let pair = if a > 0.0 { 2.0 } else { 1.0 };
            let read = pair * numerator / (denominator * turn * flat);
            // Stored with the sign turned, so that the level is a plain sum of products.
            (out.read.0[m], out.read.1[m]) = (read.re, -read.im);
            out.direct -= (read * flat).re;
        }
        out
    }
}

impl Loop {
    /// The noise transfer function at `f` turns per word (0 to 0.5).
    pub fn noise_transfer(&self, f: f64) -> C {
        let z = C::from_polar(1.0, 2.0 * PI * f);
        self.zeros.iter().map(|q| z - q).product::<C>() / self.poles.iter().map(|p| z - p).product::<C>()
    }

    /// How much more noise power leaves the loop than its quantiser makes. The first thing to look at for stability.
    // SOURCE: public | L. Risbo, "Sigma-Delta Modulators: Stability Analysis and Optimization", PhD thesis, DTU, 1994, chapter 6 (the noise amplification A), https://orbit.dtu.dk/files/5274022/Binder1.pdf
    pub fn power_gain(&self) -> f64 {
        let n = 1 << 14;
        (0..n).map(|k| self.noise_transfer((k as f64 + 0.5) / (2 * n) as f64).norm_sqr()).sum::<f64>() / n as f64
    }
}
