// SPDX-License-Identifier: MIT
//! What runs at the output rate, after the upsampler: level and distance of each loudspeaker, the test tone that helps to
//! set them, and the correction of the converter's own response.

use dsp_api::Process;
use crate::delay::{split, Delay, DsdDelay, SPEED_OF_SOUND};
use crate::ir::Ir;
use crate::setup::Setup;
use crate::testtone::Source;
use crate::{Result, clean, convolver, err, from_db, trim_for};

struct Channel {
    tone: Option<Source>,
    gain: f64,
    convolver: Option<Box<dyn Process>>,
    delay: Delay,
}

pub struct OutputStage {
    channels: Vec<Channel>,
    delay: usize,
    holds: usize,
    trim_db: f64,
}

/// Extra delay of each output, in seconds: the nearest loudspeaker waits for the farthest.
// SOURCE: common | time = distance / speed of sound
pub fn alignment(setup: &Setup, outputs: usize) -> Vec<f64> {
    let metres = |ch: usize| setup.levels.iter().rev().find_map(|(o, l)| if *o == ch { l.metres } else { None });
    let farthest = (0..outputs).filter_map(metres).fold(0.0, f64::max);
    (0..outputs).map(|ch| metres(ch).map_or(0.0, |m| (farthest - m) / SPEED_OF_SOUND)).collect()
}

/// The same alignment for native DSD: whole bits, the stream itself untouched.
pub fn dsd_alignment(setup: &Setup, outputs: usize, dsd_rate: u32) -> Vec<DsdDelay> {
    alignment(setup, outputs).into_iter().map(|t| DsdDelay::new((t * dsd_rate as f64).round() as usize)).collect()
}

impl OutputStage {
    pub fn new(setup: &Setup, rate: u32, outputs: usize) -> Result<OutputStage> {
        let used = setup.levels.iter().map(|(o, _)| o).chain(setup.correct.iter().flat_map(|c| &c.outputs));
        if let Some(ch) = used.max().filter(|ch| **ch >= outputs) {
            return err(format!("the setup uses out{ch}, but there are only {outputs} outputs"));
        }
        let mut filters: Vec<Option<Ir>> = vec![None; outputs];
        // An output with corrections for certain rates never plays uncorrected at another.
        // SOURCE: own | docs/dsp/tone-notes.md "Measured phase at the band edge"
        for ch in 0..outputs {
            let mut rates = setup.correct.iter().filter(|c| c.outputs.contains(&ch)).filter_map(|c| c.rate).peekable();
            if rates.peek().is_some() && !rates.any(|r| r == rate) {
                return err(format!("out{ch} has no correction for {rate} Hz"));
            }
        }
        for c in setup.correct.iter().filter(|c| c.rate.is_none_or(|r| r == rate)) {
            let fir = c.load()?.fir(&c.spec, rate)?;
            for ch in &c.outputs {
                filters[*ch] = Some(filters[*ch].take().map_or(fir.clone(), |old| old.join(&fir)));
            }
        }
        let mut whole = Vec::new();
        for (filter, t) in filters.iter_mut().zip(alignment(setup, outputs)) {
            let (n, part) = split(t * rate as f64, rate);
            whole.push(n);
            if let Some(part) = part {
                *filter = Some(filter.take().map_or(part.clone(), |f| f.join(&part)));
            }
        }
        let level_db = |ch: usize| setup.levels.iter().filter(|(o, _)| *o == ch).map(|(_, l)| l.gain_db).sum::<f64>();
        // Looked at even with `trim=off`.
        // SOURCE: own | docs/dsp/tone-notes.md "Finite levels"
        if (0..outputs).any(|ch| !(level_db(ch).is_finite() && level_db(ch) <= 120.0)) {
            return err("the level of an output is not finite or exceeds +120 dB");
        }
        filters.iter().flatten().try_for_each(Ir::check)?;
        // The loudest output decides for all, so that the balance stays.
        let most = |h: &Ir| { let g = h.gain(); if setup.trim_peaks { g.bound_db } else { g.peak_db } };
        let reach_db = filters.iter().enumerate().map(|(ch, f)| level_db(ch) + f.as_ref().map_or(0.0, most)).fold(f64::MIN, f64::max);
        let trim_db = if setup.no_trim || outputs == 0 { 0.0 } else { trim_for(reach_db)? };
        let convolvers = filters.iter().map(|f| f.as_ref().map(convolver).transpose()).collect::<Result<Vec<_>>>()?;
        let delay = convolvers.iter().flatten().map(|c| c.delay()).max().unwrap_or(0);
        let holds = delay + filters.iter().zip(&whole).map(|(f, n)| n + f.as_ref().map_or(0, |f| f.taps.len())).max().unwrap_or(0);
        let channels = convolvers
            .into_iter()
            .zip(whole)
            .enumerate()
            .map(|(ch, (c, n))| {
                let tone = setup.testtone.map(|t| Source::new(&t, rate, ch, outputs)).transpose()?;
                Ok(Channel { tone, gain: from_db(level_db(ch) + trim_db), delay: Delay::new(delay - c.as_ref().map_or(0, |c| c.delay()) + n), convolver: c })
            })
            .collect::<Result<_>>()?;
        Ok(OutputStage { channels, delay, holds, trim_db })
    }

    /// What is taken off all outputs so that no steady tone goes over full scale, 0 dB or less.
    pub fn trim_db(&self) -> f64 {
        self.trim_db
    }

    /// One stage per channel, for a host that works on each channel by itself.
    pub fn split(self) -> Vec<OutputStage> {
        self.channels.into_iter().map(|c| OutputStage { channels: vec![c], delay: self.delay, holds: self.holds, trim_db: self.trim_db }).collect()
    }

    /// Delay in samples that all outputs share, apart from the alignment of the loudspeakers.
    pub fn delay(&self) -> usize {
        self.delay
    }

    /// Samples after which a sample has left every output, with the alignment of the loudspeakers and the length of the corrections.
    pub fn holds(&self) -> usize {
        self.holds
    }

    /// Works in place, one slice per output.
    pub fn process(&mut self, audio: &mut [&mut [f64]]) {
        for (c, x) in self.channels.iter_mut().zip(audio) {
            if let Some(t) = &mut c.tone {
                t.fill(x);
            }
            x.iter_mut().for_each(|x| *x = c.gain * clean(*x));
            if let Some(f) = &mut c.convolver {
                f.process(x);
            }
            c.delay.process(x);
        }
    }

    pub fn reset(&mut self) {
        for c in &mut self.channels {
            if let Some(t) = &mut c.tone {
                t.reset();
            }
            if let Some(f) = &mut c.convolver {
                f.reset();
            }
            c.delay.reset();
        }
    }
}
