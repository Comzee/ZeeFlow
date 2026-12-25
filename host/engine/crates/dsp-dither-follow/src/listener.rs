// SPDX-License-Identifier: MIT
//! From the music to the target: what it hides in each band of the ear, and the error filter for that.
//!
//! Every 128 samples (at 44.1 and 48 kHz, as long in time above) it looks at the last 1024 and at the last 256 of them and takes, band by
//! band, the lower of the two. The long look keeps single tones apart; the short one sees at once when a sound has stopped. A sound that
//! begins is believed late, which costs nothing: until then the noise lies on the curve for silence.
//!
//! Tones hide far less than noise of the same power, so the long look also counts how many of its lines share the power around each band.
//!
//! It sees the input only, never the words. So the filter is a fixed sequence for given music, and triangular dither does its whole job
//! (docs/dsp/dither-follow.md "Dither keeps doing its job").

use crate::hearing::{hz, scale, threshold, unmask, width};
use crate::solve::{self, ORDER};
use rustfft::{Fft, FftPlannerScalar, num_complex::Complex};
use std::f64::consts::TAU;
use std::sync::Arc;

/// A sine at 0 dBFS, dB SPL: a loud system. Only where music gives way to silence does the figure matter.
// SOURCE: own | docs/dsp/dither-follow.md "How loud is it?"
const FULL_SCALE_SPL: f64 = 105.0;
/// Noise this far under music that is noise itself counts as hidden, and `TONE_DB` further under a tone; `unmask` comes on top.
// SOURCE: public | noise hides noise 4 to 6 dB under it, a tone 14 to 20: R. P. Hellman, Perception & Psychophysics 11, 1972, as remembered. On the
//         careful side: design/bare.py; what the care costs: design/tune.py
const OFFSET_DB: f64 = 10.0;
const TONE_DB: f64 = 10.0;
/// Tone or noise is read off the lines this many widths to each side.
const AROUND: f64 = 2.5;
/// Hiding falls off by this much per band width, towards high and towards low notes. Steeper than in the ear, which costs next to nothing.
// SOURCE: own | the same
const UP_DB: f64 = 20.0;
const DOWN_DB: f64 = 40.0;
/// Bands half a width apart, from 80 Hz to 20 kHz.
const APART: f64 = 0.5;
const LOWEST_HZ: f64 = 80.0;
const HIGHEST_HZ: f64 = 20_000.0;
/// `AROUND` in bands.
const BESIDE: usize = (AROUND / APART) as usize;

const HOP: usize = 128;
const LOOKS: [usize; 2] = [1024, 256];

/// A place between two running sums.
#[derive(Clone, Copy)]
struct Place {
    index: usize,
    part: f64,
}

impl Place {
    fn new(at: f64, last: usize) -> Place {
        let index = (at as usize).min(last - 1);
        Place { index, part: (at - index as f64).min(1.0) }
    }
    #[inline(always)]
    fn of(self, x: &[f64]) -> f64 {
        x[self.index] + (x[self.index + 1] - x[self.index]) * self.part
    }
}

/// One length of look.
struct Look {
    len: usize,
    window: Vec<f64>,
    fft: Arc<dyn Fft<f64>>,
    turns: Vec<Complex<f64>>,
    /// Lines up to the highest band.
    lines: usize,
    bands: Vec<(Place, Place)>,
}

/// All that depends on the rate only. The channels share it.
pub struct Tables {
    pub rate_hz: u32,
    pub hop: usize,
    looks: [Look; 2],
    /// The first line of the long look in each stretch of half a width, from `AROUND` below the lowest band to as far above the highest.
    stretches: Vec<usize>,
    quiet: Vec<f64>,
    keep: Vec<f64>,
    tone: f64,
    up: f64,
    down: f64,
    /// For each band: its share in the correlations of the target, to be divided by the mask there.
    shares: Vec<[f64; ORDER + 1]>,
    most: f64,
    /// The filter in silence.
    pub rest: [f64; ORDER],
}

fn power(db: f64) -> f64 {
    10f64.powf(db / 10.0)
}

impl Tables {
    pub fn new(rate_hz: u32) -> Option<Tables> {
        if !crate::RATES.contains(&rate_hz) {
            return None;
        }
        let (rate, class) = (rate_hz as f64, (rate_hz / 44_100) as usize);
        let centres: Vec<f64> = (0..).map(|i| hz(scale(LOWEST_HZ) + APART * i as f64)).take_while(|f| scale(*f) < scale(HIGHEST_HZ) - APART).collect();
        let long = (LOOKS[0] * class) as f64;
        let stretches: Vec<usize> = (0..=centres.len() - 1 + BESIDE * 2)
            .map(|i| (hz(scale(LOWEST_HZ) + APART * (i as f64 - BESIDE as f64)).min(rate / 2.0) / rate * long) as usize + 1)
            .collect();
        let mut planner = FftPlannerScalar::new(); // the same digits on every processor
        let looks = LOOKS.map(|n| {
            let len = n * class;
            let window = (0..len).map(|i| 0.5 - 0.5 * (TAU * i as f64 / len as f64).cos()).collect::<Vec<_>>();
            // A sine of 1 gives 1. The square root goes into the window.
            let norm = (4.0 / (len as f64 * window.iter().map(|w| w * w).sum::<f64>())).sqrt();
            let at = |f: f64| (f.min(rate / 2.0) / rate * len as f64 + 0.5).min(len as f64 / 2.0 + 1.0);
            let bands = centres.iter().map(|c| [hz(scale(*c) - 0.5), hz(scale(*c) + 0.5)].map(|f| Place::new(at(f), len / 2 + 1)).into()).collect::<Vec<(Place, Place)>>();
            Look {
                len,
                window: window.into_iter().map(|w| w * norm).collect(),
                fft: planner.plan_fft_forward(len / 2),
                turns: (0..=len / 2).map(|k| Complex::from_polar(1.0, -TAU * k as f64 / len as f64)).collect(),
                lines: bands.iter().map(|b| b.1.index + 1).max()?.max(if len == long as usize { *stretches.last()? } else { 0 }),
                bands,
            }
            .into()
        });
        let [Some(long), Some(short)] = looks else { return None };

        // What each filter of the ear passes of the noise, over the mask there, is to be small: a sum over bands of an integral over frequency.
        // The integral is done here once and for all. Its points lie as dense as the bands below and evenly above, four to the finest wave that a
        // filter of this order can make.
        let even = rate / 2.0 / (4 * ORDER) as f64;
        let mut at = vec![0.0];
        while at[at.len() - 1] < rate / 2.0 {
            let last = at[at.len() - 1];
            at.push(last + even.min(0.5 * width(last)));
        }
        let (last, count) = (at[at.len() - 1], at.len());
        at.iter_mut().for_each(|f| *f *= rate / 2.0 / last);
        let shares = centres
            .iter()
            .map(|c| {
                // SOURCE: own | dividing by nothing keeps the sum over bands least, dividing by the whole width the worst band: the root serves both.
                //         design/tune.py
                let weight = (width(*c) / 1000.0).sqrt();
                let mut share = [0.0; ORDER + 1];
                for i in 0..count {
                    // SOURCE: public | the gammatone filter of the ear, fourth order, 1.019 widths: R. D. Patterson et al. 1987
                    let passes = (1.0 + ((at[i] - c) / (1.019 * width(*c))).powi(2)).powi(-4);
                    let step = at[(i + 1).min(count - 1)] - at[i.saturating_sub(1)];
                    share.iter_mut().enumerate().for_each(|(k, s)| *s += weight * passes * step * (TAU * k as f64 * at[i] / rate).cos());
                }
                share
            })
            .collect();
        let mut tables = Tables {
            rate_hz,
            hop: HOP * class,
            looks: [long, short],
            stretches,
            tone: power(-TONE_DB),
            quiet: centres.iter().map(|f| power(threshold(*f) - FULL_SCALE_SPL)).collect(),
            keep: centres.iter().map(|f| power(-OFFSET_DB - unmask(*f))).collect(),
            up: power(-UP_DB * APART),
            down: power(-DOWN_DB * APART),
            shares,
            most: solve::most(class),
            rest: [0.0; ORDER],
        };
        tables.rest = tables.filter(&vec![0.0; centres.len()])?;
        Some(tables)
    }

    /// The error filter for what is hidden in each band.
    fn filter(&self, hidden: &[f64]) -> Option<[f64; ORDER]> {
        let mut r = [0.0; ORDER + 1];
        for ((hidden, quiet), share) in hidden.iter().zip(&self.quiet).zip(&self.shares) {
            let weight = 1.0 / (hidden + quiet);
            r.iter_mut().zip(share).for_each(|(r, s)| *r += weight * s);
        }
        solve::filter(&r, self.most)
    }
}

/// One channel's memory of the music.
pub struct Listener {
    tables: Arc<Tables>,
    past: Vec<f64>,
    at: usize,
    lines: Vec<Complex<f64>>,
    scratch: Vec<Complex<f64>>,
    powers: Vec<f64>,
    sums: Vec<f64>,
    /// Sum of the powers in each stretch, and of their squares.
    shared: Vec<(f64, f64)>,
    /// How much of its power each band hides: 1 for noise, `Tables::tone` for a tone.
    hides: Vec<f64>,
    hidden: [Vec<f64>; 2],
}

impl Listener {
    pub fn new(tables: Arc<Tables>) -> Listener {
        let long = tables.looks[0].len;
        let scratch = tables.looks.iter().map(|l| l.fft.get_inplace_scratch_len()).max().unwrap_or(0);
        let bands = tables.quiet.len();
        Listener {
            past: vec![0.0; long],
            at: 0,
            lines: vec![Complex::default(); long / 2],
            scratch: vec![Complex::default(); scratch],
            powers: vec![0.0; long / 2 + 1],
            sums: vec![0.0; long / 2 + 2],
            shared: vec![(0.0, 0.0); tables.stretches.len() - 1],
            hides: vec![0.0; bands],
            hidden: [vec![0.0; bands], vec![0.0; bands]],
            tables,
        }
    }

    pub fn reset(&mut self) {
        self.past.fill(0.0);
        self.at = 0;
    }

    /// The next sample, a number from -1 to 1.
    #[inline(always)]
    pub fn hear(&mut self, x: f64) {
        // SOURCE: own | -240 dBFS: a tail that dies away reaches numbers so small that a processor needs a hundred times as long for each
        self.past[self.at] = if x.abs() < 1e-12 { 0.0 } else { x };
        self.at = (self.at + 1) & (self.past.len() - 1);
    }

    /// The error filter for the music up to the last sample heard.
    pub fn filter(&mut self) -> [f64; ORDER] {
        let tables = self.tables.clone();
        for (which, look) in tables.looks.iter().enumerate() {
            self.look(&tables, look, which);
        }
        let [long, short] = &mut self.hidden;
        for ((l, s), keep) in long.iter_mut().zip(short.iter()).zip(&tables.keep) {
            *l = l.min(*s) * keep;
        }
        tables.filter(long).unwrap_or(tables.rest)
    }

    /// What each band hides by this look, its neighbours' help included.
    fn look(&mut self, tables: &Tables, look: &Look, which: usize) {
        let (len, mask) = (look.len, self.past.len() - 1);
        let from = self.at + self.past.len() - len;
        let half = &mut self.lines[..len / 2];
        // SOURCE: common | a real signal as the two parts of a complex one of half the length
        for (i, z) in half.iter_mut().enumerate() {
            let x = |k: usize| self.past[(from + k) & mask] * look.window[k];
            *z = Complex::new(x(2 * i), x(2 * i + 1));
        }
        look.fft.process_with_scratch(half, &mut self.scratch[..look.fft.get_inplace_scratch_len()]);
        let mut sum = 0.0;
        self.sums[0] = 0.0;
        for k in 0..=look.lines.min(len / 2) {
            let (a, b) = (half[k % (len / 2)], half[(len / 2 - k) % (len / 2)].conj());
            let (even, odd) = ((a + b) * 0.5, (a - b) * Complex::new(0.0, -0.5));
            self.powers[k] = (even + odd * look.turns[k]).norm_sqr();
            sum += self.powers[k];
            self.sums[k + 1] = sum;
        }
        if which == 0 {
            self.tone_or_noise(tables);
        }
        let bands = &mut self.hidden[which];
        for ((b, (low, high)), hides) in bands.iter_mut().zip(&look.bands).zip(&self.hides) {
            *b = (high.of(&self.sums) - low.of(&self.sums)).max(0.0) * hides;
        }
        // SOURCE: common | hiding that falls by a fixed number of dB per band is one multiplication from band to band
        for i in 1..bands.len() {
            bands[i] = bands[i].max(bands[i - 1] * tables.up);
        }
        for i in (0..bands.len() - 1).rev() {
            bands[i] = bands[i].max(bands[i + 1] * tables.down);
        }
    }

    /// A tone hides far less than noise of the same power. How many lines share the power around a band tells them apart:
    /// (sum P)^2 / sum P^2 is 2 for a tone in this window, and half of all lines for noise.
    // SOURCE: own | the count of lines, and a square for the step between: close to even steps in dB, without a logarithm
    fn tone_or_noise(&mut self, tables: &Tables) {
        for (shared, ends) in self.shared.iter_mut().zip(tables.stretches.windows(2)) {
            let powers = &self.powers[ends[0]..ends[1]];
            *shared = (powers.iter().sum(), powers.iter().map(|p| p * p).sum());
        }
        for (i, hides) in self.hides.iter_mut().enumerate() {
            let (sum, squares) = self.shared[i..i + 2 * BESIDE].iter().fold((0.0, 0.0), |a, b| (a.0 + b.0, a.1 + b.1));
            let many = (tables.stretches[i + 2 * BESIDE] - tables.stretches[i]) as f64;
            let noisy = ((sum * sum / squares.max(1e-100) - 2.0) / (many / 2.0 - 2.0).max(0.5)).clamp(0.0, 1.0);
            *hides = tables.tone + (1.0 - tables.tone) * noisy * noisy;
        }
    }
}
