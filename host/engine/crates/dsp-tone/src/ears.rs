// SPDX-License-Identifier: MIT
//! The way to a headphone, after the matrix: the stage, the correction of each side, and beside them the plain sound, equally late and
//! equally loud, for a fair comparison.
//!
//! Level: the peaks of the correction are taken off at the front. What the stage can add to sounds that are out of step between left and
//! right is not: music does not reach it. A limiter behind everything, [`guard`], sees to it that no signal at all passes full scale.

use crate::alike::louder_db;
use crate::delay::Delay;
use crate::headphone;
use crate::setup::Setup;
use crate::stage::{Stage, StageSpec};
use crate::{Result, clean, convolver_in_blocks, ease, err, from_db, to_db, trim_for};
use dsp_api::Process;
use dsp_level::limiter::{LimiterSettings, LinkedLimiter};
use num_complex::Complex64 as C;

pub struct Ears {
    pair: [usize; 2],
    stage: Option<Stage>,
    sides: [Side; 2],
    others: Vec<Delay>, // one per output; without length for the pair
    trim_db: f64,
    without_db: f64,
    trim: f64,
    without: f64,
    on: bool,     // as asked for
    rising: bool, // the way the fade goes that runs or ran last
    faded: usize, // `fade` = on, 0 = off, between = under way
    fade: usize,
    delay: usize,
    /// Samples of the longest filter.
    longest: usize,
}

struct Side {
    correct: Option<Box<dyn Process>>,
    align: Delay,
    plain: Delay,
    dry: Vec<f64>,
}

// SOURCE: own | size of the work buffers; no effect on the sound
const CHUNK: usize = 256;

impl Ears {
    /// `None` for a setup without `stage` and `headphone` lines.
    pub fn new(setup: &Setup, rate: u32, outputs: usize) -> Result<Option<Ears>> {
        let Some(pair) = setup.ears()? else { return Ok(None) };
        if let Some(ch) = pair.iter().find(|ch| **ch >= outputs) {
            return err(format!("the setup uses out{ch}, but there are only {outputs} outputs"));
        }
        let stage = setup.stage.map(|(_, _, spec)| Stage::new(spec, rate)).transpose()?;
        let corrections = pair.map(|ch| setup.headphone.iter().find(|h| h.outputs.contains(&ch)));
        // Both sides mostly share one correction, and it is worth making once only.
        let mut made = Vec::new();
        for h in &setup.headphone {
            let c = h.load()?;
            let fir = headphone::filter(&c, rate)?;
            made.push((h, c, fir));
        }
        let of = |side: usize| corrections[side].and_then(|h| made.iter().find(|m| std::ptr::eq(m.0, h)));
        // SOURCE: own | 0.1 s: half the time and a quarter of the delay of longer blocks, docs/dsp/stage-notes.md "Speed"
        let firs = [0, 1].map(|side| of(side).map(|m| convolver_in_blocks(&m.2, rate as usize / 10)).transpose());
        let [a, b] = firs;
        let firs = [a?, b?];
        let of_firs = firs.iter().flatten().map(|f| f.delay()).max().unwrap_or(0);
        let delay = of_firs + stage.as_ref().map_or(0, |s| s.delay());
        let sides = firs.map(|correct| Side {
            align: Delay::new(of_firs - correct.as_ref().map_or(0, |c| c.delay())),
            correct,
            plain: Delay::new(delay),
            dry: vec![0.0; CHUNK],
        });
        let mut ears = Ears {
            pair,
            stage,
            sides,
            others: (0..outputs).map(|ch| Delay::new(if pair.contains(&ch) { 0 } else { delay })).collect(),
            trim_db: 0.0,
            without_db: 0.0,
            trim: 1.0,
            without: 1.0,
            on: !setup.headphones_off,
            rising: true,
            faded: 0,
            // SOURCE: own | 10 ms, as for the filters of the matrix
            fade: (rate as usize / 100).max(1),
            delay,
            longest: made.iter().map(|m| m.2.taps.len()).max().unwrap_or(0),
        };
        let reach_db = if setup.trim_peaks { ears.bound_db(outputs) } else { made.iter().map(|m| m.2.gain().peak_db).fold(0.0, f64::max) };
        // By how much the plain sound has to be turned up or down to be as loud.
        let spec = setup.stage.map_or(StageSpec { strength: 0.0, room: false }, |s| s.2);
        let level = |side: usize, hz: f64| of(side).map_or(1.0, |m| from_db(m.1.db(hz)));
        let with = |hz: f64| {
            let [l, r] = spec.ears(hz);
            [l.map(|x| x * level(0, hz)), r.map(|x| x * level(1, hz))]
        };
        let none = C::new(0.0, 0.0);
        let louder = louder_db(&with, &|_| [[C::new(1.0, 0.0), none], [none, C::new(1.0, 0.0)]]);
        // Where the plain sound would need a boost past full scale, both are turned down instead.
        ears.trim_db = if setup.no_trim { 0.0 } else { trim_for(reach_db)?.min(-louder) };
        ears.without_db = ears.trim_db + louder;
        (ears.trim, ears.without) = (from_db(ears.trim_db), from_db(ears.without_db));
        ears.reset();
        Ok(Some(ears))
    }

    /// The most that any signal within full scale can reach, in dB.
    // SOURCE: common | a filter's largest output for inputs between -1 and 1 is the sum of the absolute values of its response
    fn bound_db(&mut self, outputs: usize) -> f64 {
        let mut sum = vec![0.0; outputs];
        let on = std::mem::replace(&mut self.on, true);
        // SOURCE: own | pieces of 0.1 s, ended as in `Matrix::bounds_db`
        let piece = 10 * self.fade;
        for input in self.pair {
            self.reset();
            let (mut all, mut at) = (0.0, 0);
            loop {
                let mut x = vec![vec![0.0; piece]; outputs];
                x[input][0] = (at == 0) as u8 as f64;
                self.process(&mut x.iter_mut().map(|x| &mut x[..]).collect::<Vec<_>>());
                let part: Vec<f64> = x.iter().map(|y| y.iter().map(|v| v.abs()).sum()).collect();
                sum.iter_mut().zip(&part).for_each(|(s, p)| *s += p);
                let part: f64 = part.iter().sum();
                (all, at) = (all + part, at + piece);
                if at > self.delay + self.longest && part <= 1e-6 * all {
                    break;
                }
            }
        }
        self.on = on;
        to_db(sum.into_iter().fold(1.0, f64::max))
    }

    /// What is taken off all outputs, 0 dB or less.
    pub fn trim_db(&self) -> f64 {
        self.trim_db
    }

    /// The level of the plain sound while stage and correction are off, so that it is as loud as they are.
    pub fn without_db(&self) -> f64 {
        self.without_db
    }

    pub fn delay(&self) -> usize {
        self.delay
    }

    /// Stage and correction on, or the plain sound, equally loud and equally late, by a fade of 10 ms. A fade that runs is finished first.
    pub fn set(&mut self, on: bool) {
        self.on = on;
    }

    /// Works in place, one slice per output, all of the same length.
    pub fn process(&mut self, audio: &mut [&mut [f64]]) {
        let len = audio.iter().map(|x| x.len()).min().unwrap_or(0);
        if audio.len() <= self.pair[0].max(self.pair[1]) {
            // Half a pair cannot be worked on, and nothing would hold its level.
            audio.iter_mut().for_each(|x| x.fill(0.0));
            return;
        }
        for (ch, (x, late)) in audio.iter_mut().zip(&mut self.others).enumerate() {
            if !self.pair.contains(&ch) {
                x.iter_mut().for_each(|x| *x = self.trim * clean(*x));
                late.process(x);
            }
        }
        let [l, r] = self.pair;
        let (low, high) = audio.split_at_mut(l.max(r));
        let (a, b) = (&mut *low[l.min(r)], &mut *high[0]);
        let (left, right) = if l < r { (a, b) } else { (b, a) };
        let mut at = 0;
        while at < len {
            if self.faded == 0 || self.faded == self.fade {
                self.rising = self.on;
            }
            let ahead = if self.rising { self.fade - self.faded } else { self.faded };
            let n = (len - at).min(if ahead == 0 { CHUNK } else { ahead.min(CHUNK) });
            self.chunk([&mut left[at..at + n], &mut right[at..at + n]], ahead > 0);
            at += n;
        }
    }

    fn chunk(&mut self, mut x: [&mut [f64]; 2], fading: bool) {
        let n = x[0].len();
        for (side, x) in self.sides.iter_mut().zip(&mut x) {
            for (d, x) in side.dry.iter_mut().zip(x.iter_mut()) {
                let v = clean(*x);
                (*d, *x) = (v * self.without, v * self.trim);
            }
            side.plain.process(&mut side.dry[..n]);
        }
        if let Some(stage) = &mut self.stage {
            let [l, r] = &mut x;
            stage.process(l, r);
        }
        for (side, x) in self.sides.iter_mut().zip(&mut x) {
            if let Some(c) = &mut side.correct {
                c.process(x);
            }
            side.align.process(x);
            if fading {
                for (i, (x, d)) in x.iter_mut().zip(&side.dry).enumerate() {
                    let along = if self.rising { self.faded + i + 1 } else { self.faded - i - 1 };
                    *x = d + (*x - d) * ease(along as f64 / self.fade as f64);
                }
            } else if !self.rising {
                x.copy_from_slice(&side.dry[..n]);
            }
        }
        if fading {
            self.faded = if self.rising { self.faded + n } else { self.faded - n };
        }
    }

    pub fn reset(&mut self) {
        if let Some(stage) = &mut self.stage {
            stage.reset();
        }
        for side in &mut self.sides {
            if let Some(c) = &mut side.correct {
                c.reset();
            }
            side.align.reset();
            side.plain.reset();
        }
        self.others.iter_mut().for_each(|d| d.reset());
        self.rising = self.on;
        self.faded = if self.on { self.fade } else { 0 };
    }
}

/// The last thing before the output. While nothing passes full scale it is a delay of 5 ms, bit for bit.
pub(crate) fn guard(rate: u32, outputs: usize) -> LinkedLimiter {
    LinkedLimiter::new(rate, outputs, LimiterSettings::PCM)
}
