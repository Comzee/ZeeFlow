// SPDX-License-Identifier: MIT
//! The engine that runs a [`Setup`] at the source rate: pipes from any inputs to any outputs, then cross-feed and
//! loudness on the outputs.

use dsp_api::Process;
use crate::biquad::{Biquad, Cascade};
use crate::crossfeed::Crossfeed;
use crate::delay::{split, Delay};
use crate::fft::{bin, forward};
use crate::ir::Ir;
use crate::loudness::Loudness;
use crate::phase::to_fir;
use crate::section::{Curve, Section, Shape, remainder};
use crate::setup::{Mix, Setup, Stage};
use crate::{Result, clean, convolver, ease, err, from_db, to_db, trim_for};
use num_complex::Complex64 as C;
use std::f64::consts::TAU;

/// One pipe, designed for a rate: everything that happens between its mixes.
#[derive(Clone, Debug)]
pub struct PipeDesign {
    pub from: Mix,
    pub to: Mix,
    pub gain: f64,
    pub sections: Vec<Biquad>,
    pub fir: Option<Ir>,
    /// The delay asked for, whole samples.
    pub delay: usize,
}

impl PipeDesign {
    /// Complex gain at `f` Hz, without the delay that all pipes share.
    pub fn response(&self, f: f64, rate: u32) -> C {
        let w = TAU * f / rate as f64;
        let fir = self.fir.as_ref().map_or(C::new(1.0, 0.0), |h| h.response(f));
        self.sections.iter().map(|s| s.response(w)).product::<C>() * fir * C::from_polar(self.gain, -w * self.delay as f64)
    }
}

/// Designs all pipes. Files are read here, unless [`Setup::with_files`] has done it.
pub fn design(setup: &Setup, rate: u32) -> Result<Vec<PipeDesign>> {
    if !(1000..=100_000_000).contains(&rate) {
        return err(format!("{rate} Hz is not a rate this engine runs at"));
    }
    setup.pipes.iter().enumerate().map(|(i, p)| pipe(setup, p, rate).or_else(|e| err(format!("pipe {}: {e}", i + 1)))).collect()
}

fn pipe(setup: &Setup, pipe: &crate::setup::Pipe, rate: u32) -> Result<PipeDesign> {
    let (mut gain, mut delay) = (1.0, 0.0);
    let mut eq: Vec<(Section, bool)> = Vec::new();
    let mut filters: Vec<Ir> = Vec::new();
    let stages = pipe.stages.iter().map(Stage::read).collect::<Result<Vec<_>>>()?;
    for stage in stages.iter().flatten() {
        match stage {
            Stage::Gain(g) => gain *= g,
            Stage::Eq(s) => eq.push((*s, s.keep_phase)),
            Stage::Riaa(subsonic) => eq.extend(Section::riaa(*subsonic).into_iter().map(|s| (s, s.keep_phase))),
            Stage::Response(h) => filters.push(if setup.sharp { h.at_rate_sharp(rate, setup.expand)? } else { h.at_rate(rate, setup.expand)? }),
            Stage::EqFile(path, _) | Stage::Wav(path, _) => return err(format!("{} has not been read", path.display())),
            Stage::Samples(n) => delay += n,
            Stage::Seconds(t) => delay += t * rate as f64,
        }
    }
    let mut sections = Vec::new();
    for (s, keep) in &eq {
        // RIAA has no single frequency to be exact at; it always follows its analog curve.
        let plain = setup.curve == Curve::Bilinear && matches!(s.shape, Shape::Analog { .. });
        let curve = if plain { Curve::Analog } else { setup.curve };
        sections.extend(s.design(rate as f64, curve)?.map(|b| (b, *keep)));
    }
    if setup.curve == Curve::Exact {
        filters.extend(remainder(&eq.iter().map(|(s, _)| *s).collect::<Vec<_>>(), rate));
    }
    sections.retain(|(b, _)| *b != Biquad::IDENTITY);
    if let (Some(phase), false) = (setup.fir, sections.is_empty()) {
        filters.push(to_fir(&sections, phase, rate)?);
        sections.clear();
    }
    let (whole, part) = split(delay, rate);
    filters.extend(part);
    // Everything that is a FIR filter becomes one.
    let fir = filters.into_iter().reduce(|a, b| a.join(&b));
    Ok(PipeDesign { from: pipe.from.clone(), to: pipe.to.clone(), gain, sections: sections.into_iter().map(|(b, _)| b).collect(), fir, delay: whole })
}

/// Gain from each input to one output at `f` Hz, before cross-feed and loudness.
pub fn response(designs: &[PipeDesign], rate: u32, input: usize, output: usize, f: f64) -> C {
    let factor = |mix: &Mix, ch: usize| mix.iter().filter(|(c, _)| *c == ch).map(|(_, g)| g).sum::<f64>();
    designs.iter().map(|d| d.response(f, rate) * factor(&d.from, input) * factor(&d.to, output)).sum()
}

/// The highest level each output can reach with steady tones at full scale in all inputs, in dB, over all frequencies.
/// Cross-feed counts, loudness does not (it stays below what the volume takes away).
// SOURCE: common | search on a grid, then ternary search around the maxima
// SOURCE: own | where to look: docs/dsp/tone-notes.md "The matrix and its headroom"
pub fn peak_gain_db(designs: &[PipeDesign], rate: u32, inputs: usize, outputs: usize) -> Vec<f64> {
    let factor = |mix: &Mix, ch: usize| mix.iter().filter(|(c, _)| *c == ch).map(|(_, g)| g).sum::<f64>();
    let from: Vec<Vec<f64>> = designs.iter().map(|d| (0..inputs).map(|c| factor(&d.from, c)).collect()).collect();
    let to: Vec<Vec<f64>> = designs.iter().map(|d| (0..outputs).map(|c| factor(&d.to, c)).collect()).collect();
    let mut peak = vec![1e-15f64; outputs];
    // The level of all outputs, given each pipe's own response.
    let levels = |pipes: &[C], out: usize| -> f64 {
        (0..inputs).map(|i| pipes.iter().enumerate().map(|(p, h)| h * from[p][i] * to[p][out]).sum::<C>().norm()).sum()
    };
    let half = 0.5 * rate as f64;
    let at = |f: f64| -> Vec<C> { designs.iter().map(|d| d.response(f, rate)).collect() };

    // 1. Where sections resonate, however narrow they are.
    for w in designs.iter().flat_map(|d| &d.sections).filter_map(|s| s.resonance()) {
        let h = at(w / TAU * rate as f64);
        peak.iter_mut().enumerate().for_each(|(o, p)| *p = p.max(levels(&h, o)));
    }
    let longest = designs.iter().filter_map(|d| d.fir.as_ref()).map(|h| h.taps.len()).max().unwrap_or(0);
    if longest > 4096 {
        // 2a. Long responses have fine structure at all frequencies: look at every bin of twice their length.
        let n = (2 * longest).next_power_of_two().max(1 << 16);
        let spectra: Vec<Option<Vec<C>>> = designs.iter().map(|d| d.fir.as_ref().map(|h| forward(&h.taps, n))).collect();
        let mut h = vec![C::new(0.0, 0.0); designs.len()];
        for k in 0..=n / 2 {
            let w = bin(k, n);
            for ((h, d), s) in h.iter_mut().zip(designs).zip(&spectra) {
                let own = s.as_ref().zip(d.fir.as_ref()).map_or(C::new(1.0, 0.0), |(s, f)| s[k] * C::from_polar(1.0, w * f.lead as f64));
                *h = d.sections.iter().map(|s| s.response(w)).product::<C>() * own * C::from_polar(d.gain, -w * d.delay as f64);
            }
            peak.iter_mut().enumerate().for_each(|(o, p)| *p = p.max(levels(&h, o)));
        }
    } else {
        // 2b. Otherwise a grid of 1/48 octave from 0.5 Hz up, narrowed in around every maximum within 3 dB of the highest.
        let steps = ((half / 0.5).log2() * 48.0) as usize;
        let hz = |i: f64| (0.5 * (i / 48.0).exp2()).min(half);
        let all: Vec<Vec<C>> = (0..=steps).map(|i| at(hz(i as f64))).collect();
        for (o, p) in peak.iter_mut().enumerate() {
            let grid: Vec<f64> = all.iter().map(|h| levels(h, o)).collect();
            *p = grid.iter().copied().fold(*p, f64::max);
            let near = 0.7 * *p;
            for i in 1..steps {
                if grid[i] > near && grid[i] >= grid[i - 1] && grid[i] >= grid[i + 1] {
                    let (mut a, mut b) = (i as f64 - 1.0, i as f64 + 1.0);
                    for _ in 0..12 {
                        let (c, d) = (a + (b - a) / 3.0, b - (b - a) / 3.0);
                        let (at_c, at_d) = (levels(&at(hz(c)), o), levels(&at(hz(d)), o));
                        *p = p.max(at_c).max(at_d);
                        if at_c < at_d { a = c } else { b = d }
                    }
                }
            }
        }
    }
    // 3. The two ends of the band.
    for f in [0.0, half] {
        let h = at(f);
        peak.iter_mut().enumerate().for_each(|(o, p)| *p = p.max(levels(&h, o)));
    }
    peak.into_iter().map(to_db).collect()
}

/// What a setup does to the level, for the user to see.
#[derive(Clone, Debug, PartialEq)]
pub struct Headroom {
    /// The highest level each output would reach with steady tones, dB re full scale, if nothing were taken off.
    pub reach_db: Vec<f64>,
    /// What is taken off all outputs, 0 dB or less.
    pub trim_db: f64,
    /// What is taken off in addition while the filters are switched off for a comparison: 0 unless a gain makes up for a
    /// filter that lowers the level.
    pub bypass_trim_db: f64,
}

impl Headroom {
    fn new(setup: &Setup, designs: &[PipeDesign], rate: u32, inputs: usize, outputs: usize) -> Result<Headroom> {
        let mut crossed = vec![0.0; outputs];
        for (l, r, spec) in &setup.crossfeed {
            crossed[*l] = spec.peak_gain_db()?.max(0.0);
            crossed[*r] = crossed[*l];
        }
        let reach = |d: &[PipeDesign]| -> Vec<f64> {
            let own = peak_gain_db(d, rate, inputs, outputs);
            let mut all: Vec<f64> = own.iter().zip(&crossed).map(|(a, b)| a + b).collect();
            for (l, r, _) in &setup.crossfeed {
                all[*l] = own[*l].max(own[*r]) + crossed[*l];
                all[*r] = all[*l];
            }
            all
        };
        let most = |v: &[f64]| v.iter().copied().fold(f64::MIN, f64::max);
        let reach_db = reach(designs);
        if reach_db.iter().any(|r| !r.is_finite()) {
            return err("the filters have no finite level");
        }
        let bare: Vec<PipeDesign> = designs.iter().map(|d| PipeDesign { sections: Vec::new(), fir: None, ..d.clone() }).collect();
        let (trim_db, bypass_trim_db) = if setup.no_trim {
            (0.0, 0.0)
        } else {
            let trim = trim_for(most(&reach_db))?;
            (trim, trim_for((most(&reach(&bare)) + trim).min(crate::MOST_TRIM_DB))?)
        };
        Ok(Headroom { reach_db, trim_db, bypass_trim_db })
    }
}

struct Runner {
    from: Mix,
    to: Mix,
    sections: Cascade,
    convolver: Option<Box<dyn Process>>,
    align: Delay,
    plain: Delay, // the same delay without the filters, for comparison
}

/// All channels of a setup at one rate.
pub struct Matrix {
    pipes: Vec<Runner>,
    crossfeed: Vec<(usize, usize, Crossfeed)>,
    loudness: Vec<(usize, Loudness)>,
    inputs: usize,
    outputs: usize,
    delay: usize,
    headroom: Headroom,
    bypass_gain: f64,
    filters_on: bool,
    faded: usize, // `fade` = filters on, 0 = off, between = under way
    fade: usize,
    work: Vec<f64>,
    dry: Vec<f64>,
    out: Vec<Vec<f64>>,
}

// SOURCE: own | size of the work buffers; no effect on the sound, docs/dsp/tone-notes.md "Speed"
const CHUNK: usize = 256;

impl Matrix {
    pub fn new(setup: &Setup, rate: u32, inputs: usize, outputs: usize, volume_db: f64) -> Result<Matrix> {
        let designs = design(setup, rate)?;
        for d in &designs {
            if let Some((ch, _)) = d.from.iter().find(|(ch, _)| *ch >= inputs) {
                return err(format!("the setup uses in{ch}, but there are only {inputs} inputs"));
            }
            if let Some((ch, _)) = d.to.iter().find(|(ch, _)| *ch >= outputs) {
                return err(format!("the setup uses out{ch}, but there are only {outputs} outputs"));
            }
        }
        let convolvers = designs.iter().map(|d| d.fir.as_ref().map(convolver).transpose()).collect::<Result<Vec<_>>>()?;
        let delay = convolvers.iter().flatten().map(|c| c.delay()).max().unwrap_or(0);
        let present = |ch: usize| if ch < outputs { Ok(ch) } else { err(format!("the setup uses out{ch}, but there are only {outputs} outputs")) };
        let mut crossfeed = Vec::new();
        for (l, r, spec) in &setup.crossfeed {
            if l == r {
                return err("cross-feed needs two different outputs");
            }
            crossfeed.push((present(*l)?, present(*r)?, Crossfeed::new(*spec, rate)?));
        }
        let headroom = Headroom::new(setup, &designs, rate, inputs, outputs)?;
        let trim = from_db(headroom.trim_db);
        let pipes = designs
            .into_iter()
            .zip(convolvers)
            .map(|(d, c)| Runner {
                align: Delay::new(delay - c.as_ref().map_or(0, |c| c.delay()) + d.delay),
                plain: Delay::new(delay + d.delay),
                from: d.from.iter().map(|(ch, g)| (*ch, g * d.gain * trim)).collect(),
                to: d.to,
                sections: Cascade::new(d.sections),
                convolver: c,
            })
            .collect();
        let mut loudness = Vec::new();
        for (outs, spec) in &setup.loudness {
            for ch in outs {
                loudness.push((present(*ch)?, Loudness::new(spec.clone(), rate, volume_db)?));
            }
        }
        // SOURCE: own | 10 ms: too slow to click, too fast to be heard as a fade; docs/dsp/tone-notes.md "Safety while running"
        let fade = (rate as usize / 100).max(1);
        Ok(Matrix {
            pipes,
            crossfeed,
            loudness,
            inputs,
            outputs,
            delay,
            bypass_gain: from_db(headroom.bypass_trim_db),
            headroom,
            filters_on: true,
            faded: fade,
            fade,
            work: vec![0.0; CHUNK],
            dry: vec![0.0; CHUNK],
            out: vec![vec![0.0; CHUNK]; outputs],
        })
    }

    /// Delay in samples that every pipe has in common.
    pub fn delay(&self) -> usize {
        self.delay
    }

    /// What was taken off, and why. **Show it to the user.**
    pub fn headroom(&self) -> &Headroom {
        &self.headroom
    }

    /// Switches all filters of the pipes on or off for comparison, by a fade of 10 ms. Routing, gains and delays stay, so
    /// the two are in step; no louder than full scale either way.
    pub fn set_filters(&mut self, on: bool) {
        self.filters_on = on;
    }

    /// The volume setting that the loudness control follows.
    pub fn set_volume(&mut self, volume_db: f64) {
        self.loudness.iter_mut().for_each(|(_, l)| l.set_volume(volume_db));
    }

    /// The highest volume that is safe at this moment: see [`Loudness::safe_volume_db`]. Infinite without a loudness control.
    pub fn safe_volume_db(&self) -> f64 {
        self.loudness.iter().map(|(_, l)| l.safe_volume_db()).fold(f64::INFINITY, f64::min)
    }

    /// Takes the matrix apart into one of its own per channel, for a host that works on each channel by itself. All keep
    /// the common delay and trim. Refused when anything joins two channels, or follows the volume.
    pub fn split(self) -> Result<Vec<Matrix>> {
        let alone = |p: &Runner| p.from.iter().chain(&p.to).all(|(ch, _)| *ch == p.from[0].0);
        if self.inputs != self.outputs || !self.crossfeed.is_empty() || !self.pipes.iter().all(alone) {
            return err("this setup mixes channels, and here each channel is worked on by itself");
        }
        if !self.loudness.is_empty() {
            return err("this setup follows the volume, which is not known here");
        }
        let mut parts: Vec<Matrix> = (0..self.outputs)
            .map(|_| Matrix {
                pipes: Vec::new(),
                crossfeed: Vec::new(),
                loudness: Vec::new(),
                inputs: 1,
                outputs: 1,
                headroom: self.headroom.clone(),
                work: vec![0.0; CHUNK],
                dry: vec![0.0; CHUNK],
                out: vec![vec![0.0; CHUNK]],
                ..self
            })
            .collect();
        for mut p in self.pipes {
            let ch = p.from[0].0;
            p.from.iter_mut().chain(&mut p.to).for_each(|(c, _)| *c = 0);
            parts[ch].pipes.push(p);
        }
        Ok(parts)
    }

    /// Works in place: the first channels are the inputs, and all outputs are written over them.
    pub fn process_in_place(&mut self, audio: &mut [&mut [f64]]) {
        let len = audio.iter().map(|x| x.len()).min().unwrap_or(0);
        for at in (0..len).step_by(CHUNK) {
            let n = CHUNK.min(len - at);
            self.chunk(audio, at, n);
            for (x, y) in audio.iter_mut().zip(&self.out) {
                x[at..at + n].copy_from_slice(&y[..n]);
            }
        }
    }

    /// One slice per channel; all of the same length. Missing inputs count as silence.
    pub fn process(&mut self, input: &[&[f64]], output: &mut [&mut [f64]]) {
        let len = output.iter().map(|o| o.len()).chain(input.iter().map(|i| i.len())).min().unwrap_or(0);
        let mut at = 0;
        while at < len {
            let n = CHUNK.min(len - at);
            self.chunk(input, at, n);
            for (o, x) in output.iter_mut().zip(&self.out) {
                o[at..at + n].copy_from_slice(&x[..n]);
            }
            at += n;
        }
    }

    fn chunk<T: std::ops::Deref<Target = [f64]>>(&mut self, input: &[T], at: usize, n: usize) {
        self.out.iter_mut().for_each(|o| o[..n].fill(0.0));
        let (on, start, fade, bypass) = (self.filters_on, self.faded, self.fade, self.bypass_gain);
        let faded = |i: usize| if on { (start + i + 1).min(fade) } else { start.saturating_sub(i + 1) };
        for p in &mut self.pipes {
            let (work, dry) = (&mut self.work[..n], &mut self.dry[..n]);
            work.fill(0.0);
            for (ch, gain) in &p.from {
                if let Some(x) = input.get(*ch) {
                    work.iter_mut().zip(&x[at..at + n]).for_each(|(w, x)| *w += gain * clean(*x));
                }
            }
            dry.copy_from_slice(work);
            p.plain.process(dry);
            p.sections.process(work);
            if let Some(c) = &mut p.convolver {
                c.process(work);
            }
            p.align.process(work);
            if start != fade || !on {
                for (i, (w, d)) in work.iter_mut().zip(dry.iter()).enumerate() {
                    let d = d * bypass;
                    *w = d + (*w - d) * ease(faded(i) as f64 / fade as f64);
                }
            }
            for (ch, gain) in &p.to {
                self.out[*ch][..n].iter_mut().zip(work.iter()).for_each(|(o, w)| *o += gain * w);
            }
        }
        self.faded = faded(n - 1);
        for (l, r, c) in &mut self.crossfeed {
            let (low, high) = self.out.split_at_mut((*l).max(*r));
            let (a, b) = (&mut low[(*l).min(*r)][..n], &mut high[0][..n]);
            if l < r { c.process(a, b) } else { c.process(b, a) }
        }
        for (ch, l) in &mut self.loudness {
            l.process(&mut self.out[*ch][..n]);
        }
    }

    pub fn reset(&mut self) {
        for p in &mut self.pipes {
            p.sections.reset();
            if let Some(c) = &mut p.convolver {
                c.reset();
            }
            p.align.reset();
            p.plain.reset();
        }
        self.crossfeed.iter_mut().for_each(|(_, _, c)| c.reset());
        self.loudness.iter_mut().for_each(|(_, l)| l.reset());
        self.faded = if self.filters_on { self.fade } else { 0 };
    }

    pub fn channels(&self) -> (usize, usize) {
        (self.inputs, self.outputs)
    }
}
