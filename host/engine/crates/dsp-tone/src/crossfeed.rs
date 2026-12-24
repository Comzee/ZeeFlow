// SPDX-License-Identifier: MIT
//! Cross-feed for headphones after Bauer: each ear also gets the other channel, softer and without its treble, and
//! its own channel gives up as much bass as arrives from the other side, so that the balance stays. Two kinds:
//!
//! * [`Kind::Bauer`]: the known one, as in libbs2b. What is in the middle of the stage gets up to 1.8 dB less treble.
//! * [`Kind::MiddleKept`]: only the difference of the channels is crossed. What is in the middle passes bit for bit.
//!
//! Presets and relations are adapted from libbs2b, under this notice:
//!
//! Copyright (c) 2005 Boris Mikhaylov
//!
//! Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated
//! documentation files (the "Software"), to deal in the Software without restriction, including without limitation the
//! rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit
//! persons to whom the Software is furnished to do so, subject to the following conditions:
//!
//! The above copyright notice and this permission notice shall be included in all copies or substantial portions of the
//! Software.
//!
//! THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE
//! WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR
//! COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR
//! OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.

use dsp_api::Process;
use crate::biquad::Cascade;
use crate::section::{Curve, Section, Shape};
use crate::{Result, err, from_db, to_db};
use num_complex::Complex64 as C;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Kind {
    #[default]
    Bauer,
    MiddleKept,
}

/// Corner frequency of the crossed path and level difference between the paths at low frequencies.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CrossfeedSpec {
    pub hz: f64,
    pub level_db: f64,
    pub kind: Kind,
}

const fn preset(hz: f64, level_db: f64) -> CrossfeedSpec {
    CrossfeedSpec { hz, level_db, kind: Kind::Bauer }
}
// SOURCE: public | the three presets of B. Mikhaylov, libbs2b, bs2b.h (BS2B_DEFAULT, CMOY and JMEIER levels), 2005-2009, MIT,
// https://github.com/alexmarsev/libbs2b
pub const PRESETS: [CrossfeedSpec; 3] =
    [preset(700.0, 4.5), preset(700.0, 6.0), preset(650.0, 9.5)];

impl CrossfeedSpec {
    // SOURCE: public | the ranges are those of bs2b.h (300 to 2000 Hz, 1 to 15 dB)
    fn check(&self) -> Result<()> {
        if !((300.0..=2000.0).contains(&self.hz) && (1.0..=15.0).contains(&self.level_db)) {
            return err("cross-feed takes a frequency of 300 to 2000 Hz and a level of 1 to 15 dB");
        }
        Ok(())
    }

    /// The analog curves of the direct and the crossed path of [`Kind::Bauer`].
    // SOURCE: public | relations between level, gains and corner frequencies adapted from libbs2b, bs2b.c, function init()
    // (Copyright (c) 2005 Boris Mikhaylov, MIT licence; notice above). Used here as analog corners and mapped by
    // `Section::design`, so it holds at any rate; the library itself stops at 384 kHz.
    pub fn sections(&self) -> Result<(Section, Section)> {
        self.check()?;
        let low_db = -5.0 / 6.0 * self.level_db - 3.0;
        let low = from_db(low_db);
        let cut = 1.0 - from_db(self.level_db / 6.0 - 3.0);
        let cut_hz = self.hz * 2f64.powf((low_db - to_db(cut)) / 12.0);
        let all = 1.0 / (1.0 - cut + low); // mono bass keeps its level
        Ok((first_order([0.0, all, all * (1.0 - cut)], cut_hz), first_order([0.0, 0.0, all * low], self.hz)))
    }

    /// The curve of the crossed path of [`Kind::MiddleKept`]; the direct one is 1 minus it.
    // SOURCE: own | for a level ratio r in the bass the crossed part is r / (1 + r), and what one ear gets the other gives:
    // docs/dsp/tone-notes.md "Cross-feed"
    fn difference(&self) -> Result<Section> {
        self.check()?;
        let r = from_db(-self.level_db);
        Ok(first_order([0.0, 0.0, r / (1.0 + r)], self.hz))
    }

    /// The most a tone can gain, in dB, whatever the phase between the channels.
    // SOURCE: common | triangle inequality at each frequency
    pub fn peak_gain_db(&self) -> Result<f64> {
        let paths: Box<dyn Fn(f64) -> (C, C)> = match self.kind {
            Kind::Bauer => {
                let (d, c) = self.sections()?;
                Box::new(move |f| (d.analog(f), c.analog(f)))
            }
            Kind::MiddleKept => {
                let c = self.difference()?;
                Box::new(move |f| (1.0 - c.analog(f), c.analog(f)))
            }
        };
        let most = (0..400).map(|i| paths(10.0 * 2400f64.powf(i as f64 / 399.0))).map(|(d, c)| d.norm() + c.norm()).fold(0.0, f64::max);
        Ok(to_db(most))
    }
}

fn first_order(num: [f64; 3], hz: f64) -> Section {
    Section { shape: Shape::Analog { num, den: [0.0, 1.0, 1.0], hz }, keep_phase: false }
}

enum Paths {
    Bauer { direct: [Cascade; 2], crossed: [Cascade; 2] },
    MiddleKept(Cascade),
}

/// Runs on a pair of channels.
pub struct Crossfeed(Paths);

// SOURCE: own | size of the work buffers on the stack; no effect on the sound
const CHUNK: usize = 64;

impl Crossfeed {
    pub fn new(spec: CrossfeedSpec, rate: u32) -> Result<Crossfeed> {
        let run = |s: Section| Ok(Cascade::new(s.design(rate as f64, Curve::Analog)?));
        Ok(Crossfeed(match spec.kind {
            Kind::Bauer => {
                let (direct, crossed) = spec.sections()?;
                let (d, c) = (run(direct)?, run(crossed)?);
                Paths::Bauer { direct: [d.clone(), d], crossed: [c.clone(), c] }
            }
            Kind::MiddleKept => Paths::MiddleKept(run(spec.difference()?)?),
        }))
    }
    pub fn process(&mut self, left: &mut [f64], right: &mut [f64]) {
        for (l, r) in left.chunks_mut(CHUNK).zip(right.chunks_mut(CHUNK)) {
            let (mut a, mut b) = ([0.0; CHUNK], [0.0; CHUNK]);
            let (a, b) = (&mut a[..l.len()], &mut b[..r.len()]);
            match &mut self.0 {
                Paths::Bauer { direct, crossed } => {
                    a.copy_from_slice(r);
                    b.copy_from_slice(l);
                    crossed[0].process(a);
                    crossed[1].process(b);
                    direct[0].process(l);
                    direct[1].process(r);
                    l.iter_mut().zip(a).for_each(|(x, y)| *x += *y);
                    r.iter_mut().zip(b).for_each(|(x, y)| *x += *y);
                }
                Paths::MiddleKept(low) => {
                    a.iter_mut().zip(l.iter().zip(r.iter())).for_each(|(a, (l, r))| *a = l - r);
                    low.process(a);
                    l.iter_mut().zip(a.iter()).for_each(|(x, y)| *x -= *y);
                    r.iter_mut().zip(a.iter()).for_each(|(x, y)| *x += *y);
                }
            }
        }
    }
    pub fn reset(&mut self) {
        match &mut self.0 {
            Paths::Bauer { direct, crossed } => direct.iter_mut().chain(crossed).for_each(|c| c.reset()),
            Paths::MiddleKept(low) => low.reset(),
        }
    }
}
