// SPDX-License-Identifier: MIT
//! The engine that runs a [`Setup`] at the source rate: pipes from any inputs to any outputs, then cross-feed and
//! loudness on the outputs.

use dsp_api::Process;
use crate::biquad::{Biquad, Cascade, Point};
use crate::crossfeed::Crossfeed;
use crate::delay::{split, Delay};
use crate::fft::{bin, forward};
use crate::ir::Ir;
use crate::loudness::Loudness;
use crate::phase::{Band, convert};
use crate::section::{Curve, Kind, Section, Shape, remainder};
use crate::setup::{Mix, Setup, Stage};
use crate::{Result, clean, convolver, ease, err, from_db, to_db, trim_for};
use num_complex::Complex64 as C;
use std::collections::BTreeMap;
use std::rc::Rc;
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
        let point = Point::new(w);
        let fir = self.fir.as_ref().map_or(C::new(1.0, 0.0), |h| h.response(f));
        self.sections.iter().map(|s| s.at(&point)).product::<C>() * fir * C::from_polar(self.gain, -w * self.delay as f64)
    }
}

/// Designs all pipes. Files are read here, unless [`Setup::with_files`] has done it.
pub fn design(setup: &Setup, rate: u32) -> Result<Vec<PipeDesign>> {
    if !(1000..=100_000_000).contains(&rate) {
        return err(format!("{rate} Hz is not a rate this engine runs at"));
    }
    let mut designs: Vec<PipeDesign> = Vec::with_capacity(setup.pipes.len());
    for (i, p) in setup.pipes.iter().enumerate() {
        // Left and right mostly have the same stages; a long FIR filter is worth designing once only.
        let made = match setup.pipes[..i].iter().position(|other| other.stages == p.stages) {
            Some(same) => PipeDesign { from: p.from.clone(), to: p.to.clone(), ..designs[same].clone() },
            None => pipe(setup, p, rate).or_else(|e| err(format!("pipe {}: {e}", i + 1)))?,
        };
        designs.push(made);
    }
    Ok(designs)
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
    // SOURCE: own | the ceiling of +120 dB that samples have too: docs/dsp/tone-notes.md "Finite levels"
    let usable = |mix: &Mix| !mix.is_empty() && mix.iter().all(|(_, g)| g.abs() <= crate::SAMPLE_LIMIT);
    if !(gain.abs() <= crate::SAMPLE_LIMIT && usable(&pipe.from) && usable(&pipe.to)) {
        return err("a route is empty or a gain exceeds +120 dB");
    }
    let is_all_pass = |s: &Section| matches!(s.shape, Shape::Standard { kind: Kind::AllPass, .. });
    let mut sections = Vec::new();
    let mut bands = Vec::new();
    for (s, keep) in &eq {
        // RIAA has no single frequency to be exact at; it always follows its analog curve.
        let plain = setup.curve == Curve::Bilinear && matches!(s.shape, Shape::Analog { .. });
        let curve = if plain { Curve::Analog } else { setup.curve };
        let pair = s.design(rate as f64, curve)?;
        // SOURCE: own | docs/dsp/tone-notes.md "Finite levels"
        if pair.iter().any(|b| !b.is_stable() || ![b.b0, b.b1, b.b2].iter().all(|v| v.is_finite())) {
            return err("a frequency or width is outside the numerical range");
        }
        if setup.fir.is_some() {
            bands.push(Band { pair, exact: (curve == Curve::Exact && !is_all_pass(s)).then_some(*s), keep: *keep });
        } else {
            sections.extend(pair.into_iter().filter(|b| *b != Biquad::IDENTITY));
        }
    }
    if let Some(phase) = setup.fir && bands.iter().any(|b| b.exact.is_some() || b.pair != [Biquad::IDENTITY; 2]) {
        filters.push(convert(&bands, phase, rate)?);
    }
    if setup.curve == Curve::Exact {
        // With FIR filters all but the all-passes have what they lack already.
        let rest: Vec<Section> = eq.iter().map(|(s, _)| *s).filter(|s| setup.fir.is_none() || is_all_pass(s)).collect();
        filters.extend(remainder(&rest, rate));
    }
    // SOURCE: own | docs/dsp/tone-notes.md "Finite levels": looked at before it becomes a count of samples
    if !(delay >= 0.0 && delay <= usize::MAX as f64 / 4.0) {
        return err("the delays of a pipe add up to nothing usable");
    }
    let (whole, part) = split(delay, rate);
    filters.extend(part);
    // Everything that is a FIR filter becomes one.
    let fir = filters.into_iter().reduce(|a, b| a.join(&b));
    if let Some(h) = &fir {
        h.check()?;
    }
    Ok(PipeDesign { from: pipe.from.clone(), to: pipe.to.clone(), gain, sections, fir, delay: whole })
}

/// Gain from each input to one output at `f` Hz, before cross-feed and loudness.
pub fn response(designs: &[PipeDesign], rate: u32, input: usize, output: usize, f: f64) -> C {
    let factor = |mix: &Mix, ch: usize| mix.iter().filter(|(c, _)| *c == ch).map(|(_, g)| g).sum::<f64>();
    designs.iter().map(|d| d.response(f, rate) * factor(&d.from, input) * factor(&d.to, output)).sum()
}

/// Most frequencies looked at for the teeth of combs, times the number of pipes.
// SOURCE: own | 0.02 dB at most is missed with the cases of docs/dsp/tone-notes.md "The matrix and its headroom"
const MOST_COMB_POINTS: usize = 1 << 18;

/// The highest level each output can reach with steady tones at full scale in all inputs, in dB, over all frequencies.
/// Cross-feed counts, loudness does not (it stays below what the volume takes away).
// SOURCE: common | search on a grid, then ternary search around the maxima
// SOURCE: own | where to look: docs/dsp/tone-notes.md "The matrix and its headroom"
pub fn peak_gain_db(designs: &[PipeDesign], rate: u32, inputs: usize, outputs: usize) -> Vec<f64> {
    // For every output the inputs that reach it, each with its pipes and their factors. Most of a large matrix is empty.
    let mut paths: Vec<BTreeMap<usize, Vec<(usize, f64)>>> = vec![BTreeMap::new(); outputs];
    for (p, d) in designs.iter().enumerate() {
        for (o, b) in d.to.iter().filter(|(o, _)| *o < outputs) {
            for (i, a) in d.from.iter().filter(|(i, _)| *i < inputs) {
                paths[*o].entry(*i).or_default().push((p, a * b));
            }
        }
    }
    let mut peak = vec![1e-15f64; outputs];
    // The level of one output, given each pipe's own response.
    let level = |pipes: &[C], out: usize| -> f64 {
        let sum: f64 = paths[out].values().map(|parts| parts.iter().map(|(p, g)| pipes[*p] * g).sum::<C>().norm()).sum();
        // The largest of several values passes over one that is not a number; infinity stands out.
        // SOURCE: own | docs/dsp/tone-notes.md "Finite levels"
        if sum.is_finite() { sum } else { f64::INFINITY }
    };
    let half = 0.5 * rate as f64;
    let at = |f: f64| -> Vec<C> { designs.iter().map(|d| d.response(f, rate)).collect() };

    // 1. Where sections resonate, however narrow they are, and the two ends of the band.
    let resonances = designs.iter().flat_map(|d| &d.sections).filter_map(|s| s.resonance()).map(|w| w / TAU * rate as f64);
    for f in resonances.chain([0.0, half]) {
        let h = at(f);
        peak.iter_mut().enumerate().for_each(|(o, p)| *p = p.max(level(&h, o)));
    }
    let longest = designs.iter().filter_map(|d| d.fir.as_ref()).map(|h| h.taps.len()).max().unwrap_or(0);
    let delays = || designs.iter().map(|d| d.delay);
    let spread = delays().max().unwrap_or(0) - delays().min().unwrap_or(0);
    if longest > 4096 {
        // 2a. Long responses have fine structure at all frequencies: look at every bin of four times their length, and at the top of
        // a parabola through the three bins round a maximum.
        // SOURCE: own | twice the length missed 0.9 dB of a file that ends while it still rings: docs/dsp/tone-notes.md "The matrix and its headroom"
        let n = (4 * longest).max(2 * spread.min(MOST_COMB_POINTS)).next_power_of_two().max(1 << 16);
        let mut spectra: Vec<Option<Rc<Vec<C>>>> = Vec::with_capacity(designs.len());
        for (i, d) in designs.iter().enumerate() {
            let same = designs[..i].iter().position(|other| other.fir == d.fir);
            spectra.push(same.map_or_else(|| d.fir.as_ref().map(|h| Rc::new(forward(&h.taps, n))), |j| spectra[j].clone()));
        }
        let mut h = vec![C::new(0.0, 0.0); designs.len()];
        let mut last = vec![[0.0; 2]; outputs];
        for k in 0..=n / 2 {
            let point = Point::new(bin(k, n));
            for ((h, d), s) in h.iter_mut().zip(designs).zip(&spectra) {
                let own = s.as_ref().zip(d.fir.as_ref()).map_or(C::new(1.0, 0.0), |(s, f)| s[k] * C::from_polar(1.0, bin(k * f.lead % n, n)));
                *h = d.sections.iter().map(|s| s.at(&point)).product::<C>() * own * C::from_polar(d.gain, -bin(k * d.delay % n, n));
            }
            for (o, p) in peak.iter_mut().enumerate() {
                let ([before, middle], after) = (last[o], level(&h, o));
                let bend = 2.0 * middle - before - after;
                // The first bin has no neighbour below it; it counts as it is.
                // On a level stretch the bend is lost in rounding, and there is no top to look for.
                let top = if k > 1 && bend > 0.0 && middle > before && middle >= after { middle + (after - before).powi(2) / (8.0 * bend) } else { after };
                *p = p.max(top);
                last[o] = [middle, after];
            }
        }
    } else {
        // 2b. Otherwise a grid of 1/48 octave from 0.5 Hz up and, where pipes differ in delay, one of eight points for each
        // tooth of their comb, narrowed in around every maximum within 3 dB of the highest.
        let steps = ((half / 0.5).log2() * 48.0) as usize;
        let teeth = (4 * spread).min(MOST_COMB_POINTS / designs.len().max(4));
        let mut hz: Vec<f64> = (0..=steps).map(|i| 0.5 * (i as f64 / 48.0).exp2()).chain((1..=teeth).map(|i| half * i as f64 / teeth as f64)).collect();
        hz.sort_by(f64::total_cmp);
        let all: Vec<Vec<C>> = hz.iter().map(|f| at(*f)).collect();
        for (o, p) in peak.iter_mut().enumerate() {
            let grid: Vec<f64> = all.iter().map(|h| level(h, o)).collect();
            *p = grid.iter().copied().fold(*p, f64::max);
            let near = 0.7 * *p;
            for i in 1..grid.len() - 1 {
                // A level part of the curve has no maximum to look for.
                let above = grid[i] - grid[i - 1].min(grid[i + 1]) > 1e-7 * grid[i];
                if grid[i] > near && above && grid[i] >= grid[i - 1] && grid[i] >= grid[i + 1] {
                    let (mut a, mut b) = (hz[i - 1], hz[i + 1]);
                    for _ in 0..12 {
                        let (c, d) = (a + (b - a) / 3.0, b - (b - a) / 3.0);
                        let (at_c, at_d) = (level(&at(c), o), level(&at(d), o));
                        *p = p.max(at_c).max(at_d);
                        if at_c < at_d { a = c } else { b = d }
                    }
                }
            }
        }
    }
    peak.into_iter().map(to_db).collect()
}

/// What a setup does to the level, for the user to see.
#[derive(Clone, Debug, PartialEq)]
pub struct Headroom {
    /// The highest level each output would reach, dB re full scale, if nothing were taken off: with steady tones, or with any
    /// signal if the setup says so ([`Setup::trim_peaks`]).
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
        let reach_db = if setup.trim_peaks {
            let plain = Setup { trim_peaks: false, no_trim: true, loudness: Vec::new(), ..setup.clone() };
            Matrix::new(&plain, rate, inputs, outputs, 0.0)?.bounds_db(longest(designs))
        } else {
            reach(designs)
        };
        if reach_db.iter().any(|r| !r.is_finite()) {
            return err("the filters have no finite level");
        }
        let bare: Vec<PipeDesign> = designs.iter().map(|d| PipeDesign { sections: Vec::new(), fir: None, ..d.clone() }).collect();
        let (trim_db, bypass_trim_db) = if setup.no_trim {
            (0.0, 0.0)
        } else {
            let trim = trim_for(most(&reach_db))?;
            // All that is still over full scale without the filters, however much; under a thousandth of a dB a copy stays a copy.
            // SOURCE: own | docs/dsp/tone-notes.md "Finite levels"
            let over = most(&reach(&bare)) + trim;
            (trim, if over < 1e-3 { 0.0 } else { -over })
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
    holds: usize,
    headroom: Headroom,
    bypass_gain: f64,
    filters_on: bool, // as asked for
    rising: bool,     // the way the fade goes that runs or ran last
    faded: usize,     // `fade` = filters on, 0 = off, between = under way
    fade: usize,
    work: Vec<f64>,
    dry: Vec<f64>,
    out: Vec<Vec<f64>>,
}

// SOURCE: own | size of the work buffers; no effect on the sound, docs/dsp/tone-notes.md "Speed"
const CHUNK: usize = 256;

/// The latest pipe: its own delay and the length of its filter.
fn longest(designs: &[PipeDesign]) -> usize {
    designs.iter().map(|d| d.delay + d.fir.as_ref().map_or(0, |h| h.taps.len())).max().unwrap_or(0)
}

impl Matrix {
    pub fn new(setup: &Setup, rate: u32, inputs: usize, outputs: usize, volume_db: f64) -> Result<Matrix> {
        if setup.stage.is_some() || !setup.headphone.is_empty() {
            return err("`stage` and `headphone` run behind the matrix: build the whole with `all_channels`");
        }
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
        let holds = delay + longest(&designs);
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
        setup.one_loudness_each()?;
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
            holds,
            bypass_gain: from_db(headroom.bypass_trim_db),
            headroom,
            filters_on: true,
            rising: true,
            faded: fade,
            fade,
            work: vec![0.0; CHUNK],
            dry: vec![0.0; CHUNK],
            out: vec![vec![0.0; CHUNK]; outputs],
        })
    }

    /// For each output the most that any signal within full scale can reach, in dB: every input's response is run to its end,
    /// which is not before `longest` samples behind the common delay.
    // SOURCE: common | a filter's largest output for inputs between -1 and 1 is the sum of the absolute values of its response
    fn bounds_db(mut self, longest: usize) -> Vec<f64> {
        let mut sum = vec![0.0; self.outputs];
        // SOURCE: own | pieces of 0.1 s; what follows a piece that adds less than a millionth is left out
        let piece = 10 * self.fade;
        for i in 0..self.inputs {
            self.reset();
            let (mut all, mut at) = (0.0, 0);
            loop {
                let mut x = vec![vec![0.0; piece]; self.inputs.max(self.outputs)];
                x[i][0] = (at == 0) as u8 as f64;
                self.process_in_place(&mut x.iter_mut().map(|x| &mut x[..]).collect::<Vec<_>>());
                let part: Vec<f64> = x[..self.outputs].iter().map(|y| y.iter().map(|v| v.abs()).sum()).collect();
                sum.iter_mut().zip(&part).for_each(|(s, p)| *s += p);
                let part: f64 = part.iter().sum();
                if !part.is_finite() {
                    return vec![f64::INFINITY; self.outputs];
                }
                (all, at) = (all + part, at + piece);
                if at > self.delay + longest && part <= 1e-6 * all {
                    break;
                }
            }
        }
        sum.into_iter().map(|s| to_db(s.max(1e-15))).collect()
    }

    /// Delay in samples that every pipe has in common.
    pub fn delay(&self) -> usize {
        self.delay
    }

    /// Samples after which a sample has left every pipe, with the pipes' own delays and the length of their filters.
    pub fn holds(&self) -> usize {
        self.holds
    }

    /// What was taken off, and why. **Show it to the user.**
    pub fn headroom(&self) -> &Headroom {
        &self.headroom
    }

    /// Switches all filters of the pipes on or off for comparison, by a fade of 10 ms. Routing, gains and delays stay, so
    /// the two are in step; no louder than full scale either way. A fade that runs is finished first: turned around half-way,
    /// it would have a corner that clicks.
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
        let mut at = 0;
        while at < len {
            let n = self.next_chunk(len - at);
            self.chunk(audio, at, n);
            for (x, y) in audio.iter_mut().zip(&self.out) {
                x[at..at + n].copy_from_slice(&y[..n]);
            }
            at += n;
        }
    }

    /// One slice per channel; all of the same length. Missing inputs count as silence.
    pub fn process(&mut self, input: &[&[f64]], output: &mut [&mut [f64]]) {
        let len = output.iter().map(|o| o.len()).chain(input.iter().map(|i| i.len())).min().unwrap_or(0);
        let mut at = 0;
        while at < len {
            let n = self.next_chunk(len - at);
            self.chunk(input, at, n);
            for (o, x) in output.iter_mut().zip(&self.out) {
                o[at..at + n].copy_from_slice(&x[..n]);
            }
            at += n;
        }
    }

    /// How many of `left` samples come next: no more than the fade that runs has left, because only at its end the other
    /// direction may begin.
    fn next_chunk(&mut self, left: usize) -> usize {
        if self.faded == 0 || self.faded == self.fade {
            self.rising = self.filters_on;
        }
        let ahead = if self.rising { self.fade - self.faded } else { self.faded };
        left.min(if ahead == 0 { CHUNK } else { ahead.min(CHUNK) })
    }

    fn chunk<T: std::ops::Deref<Target = [f64]>>(&mut self, input: &[T], at: usize, n: usize) {
        self.out.iter_mut().for_each(|o| o[..n].fill(0.0));
        let (on, start, fade, bypass) = (self.rising, self.faded, self.fade, self.bypass_gain);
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
        self.rising = self.filters_on;
        self.faded = if self.rising { self.fade } else { 0 };
    }

    pub fn channels(&self) -> (usize, usize) {
        (self.inputs, self.outputs)
    }
}
