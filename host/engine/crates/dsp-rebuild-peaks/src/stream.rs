// SPDX-License-Identifier: MIT
//! The process: finds out what was done to the music, segment by segment with a look ahead, and rebuilds it.

use crate::choice::{Choice, Cut, FRAME};
use crate::curve::{arch, made_so, Curve, Fitter, Verdict, J};
use crate::frame::Knobs;
use crate::tops::{Ceiling, Finder, PARTS, STEP};
use dsp_api::Process;

/// All of this at the base rate, 44.1 or 48 kHz. Hop of the work, segment of one decision, window it is based on: the segment, one before, one after.
const HOP: usize = 1024;
const SEGMENT: usize = 24 * HOP;
const WINDOW: usize = 3 * SEGMENT;
/// The analysis is spread over so many hops: the search for a ceiling, then a curve fit on short frames and one on long ones, each with its start and
/// eight steps of work, then the decision.
const SHORT: usize = PARTS;
const LONG: usize = SHORT + 9;
const THINK: usize = LONG + 9;
/// From the arrival of a sample to its last frame.
const LATE: usize = SEGMENT + (THINK + 23) * HOP + FRAME;
const KEEP: usize = 6 * SEGMENT;
const PLANS: usize = 6;
/// Nothing is raised by more than 6 dB.
pub const MOST: f64 = 2.0;
/// Files hold samples up to 1; decoders of lossy ones and floating-point masters a few times that. What lies above is damage.
const LOUDEST: f64 = 16.0;
/// Most segments of doubt or trust that are carried on.
const DOUBT: i32 = 6;
/// Between two curves or a curve and none.
const FADE: usize = 2048;
/// Half the length of the interpolator between rebuilt samples.
const TAPS: usize = 24;
/// So many cut samples in a frame at twice the base rate are still solved together, exactly.
const FEW: usize = 150;

/// What one segment needs.
#[derive(Clone, Default)]
struct Plan {
    curve: Curve,
    ceiling: Option<Ceiling>,
    /// Where it was cut once more, after a filter.
    rail: Option<Ceiling>,
}

/// What was done so far.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tally {
    /// Samples of the file that were changed.
    pub changed: u64,
    /// Segments with a proven ceiling, with a curve, left alone although there was a sign of one, and all.
    pub cut: u64,
    pub bent: u64,
    pub doubted: u64,
    pub segments: u64,
    /// Largest rise so far, as a factor.
    pub rise: f64,
}

/// On what the newest decision is based.
#[derive(Clone, Copy, Debug, Default)]
pub struct Evidence {
    /// Largest sample of the window.
    pub top: f64,
    pub found: Option<Ceiling>,
    /// Verdict on the curve, the likelihood it wins, and what it adds at 0.5, 0.8, 0.95 of the top, as a part of the sample.
    pub verdict: Verdict,
    pub gain: f64,
    pub lift: [f64; 3],
    /// Median and spread of the time at the ceiling, part of a half wave there; whether that makes it part of the sound.
    pub shape: (f64, f64, f64),
    pub made_so: bool,
    /// What the windows so far say for a ceiling and for a curve.
    pub trust: (i32, i32),
    /// What is done, and how well it is supported, 0 to 1. Not a probability.
    pub cut: bool,
    pub bent: bool,
    pub confidence: f64,
}

/// One channel. SOURCE: own | docs/dsp/rebuild-peaks-notes.md "The stream"
pub struct RebuildPeaks {
    base: f64,    // rate the analysis works at
    times: usize, // samples of the file for each one there
    dense: usize, // rebuilt samples for each one there: 2 from 88.2 kHz on
    input: Vec<f64>,
    output: Vec<f64>,
    fill: usize,
    hops: usize,      // since the last reset
    full: Vec<f64>,   // ring of the samples of the file, when not all of them are rebuilt ones
    coarse: Vec<f64>, // samples at the base rate, the last KEEP
    raw: Vec<f64>,    // the same at the rate of the rebuilding, and so all that follow
    bent: Vec<f64>,   // with the curve undone
    cut: Vec<bool>,
    sum: Vec<f64>, // rebuilt values and their weights
    norm: Vec<f64>,
    arch: Vec<f64>,
    list: Vec<Cut>,
    kernel: Vec<f64>,
    plans: Vec<Plan>, // the last is the newest segment
    belief: Belief,
    finder: Finder,
    fitter: Fitter,
    choice: Choice,       // at the base rate
    closer: Option<Choice>, // at twice that, for frames with few cut samples
    patch: Vec<f64>,
    say: Vec<f64>, // weight of each value in it
    half: Vec<f64>, // interpolates half way
    top: f64,
    found: Option<Ceiling>,
    tally: Tally,
    evidence: Evidence,
}

/// What earlier segments proved, for one with little to go by.
#[derive(Default)]
struct Belief {
    curve: Curve,
    /// For and against ceilings and curves: windows that had one, less twice those where it was part of the sound.
    cut: i32,
    bent: i32,
    ceiling: Option<Ceiling>,
}

/// Index of the oldest sample of a frame, a segment and so on, counted from the end of the buffers right after a hop arrived.
fn back(from_end: usize) -> usize {
    KEEP - from_end
}

/// Windowed sinc over 2 TAPS samples for the value `part` of the way from the TAPS-th to the next.
fn interpolator(part: f64) -> impl Iterator<Item = f64> {
    use std::f64::consts::PI;
    (0..2 * TAPS).map(move |k| {
        let t = k as f64 - (TAPS as f64 - 1.0) - part;
        if t == 0.0 { 1.0 } else { (0.5 + 0.5 * (PI * t / TAPS as f64).cos()) * (PI * t).sin() / (PI * t) }
    })
}

impl RebuildPeaks {
    /// 44.1 and 48 kHz, their multiples by 2, 4, 8 and 16, and lower rates from 8 kHz on. At others the spacing of the rebuilt samples does not fit.
    pub fn supports(rate: u32) -> bool {
        (8_000..=48_000).contains(&rate) || [44_100, 48_000].iter().any(|base| [2, 4, 8, 16].contains(&(rate / base)) && rate % base == 0)
    }

    /// Panics at a rate it does not [support](RebuildPeaks::supports).
    pub fn new(rate: u32) -> Self {
        assert!(Self::supports(rate), "rebuild-peaks works at 8 to 48 kHz and at 2, 4, 8 and 16 times 44.1 and 48 kHz, not at {rate} Hz");
        let base = if rate % 44_100 == 0 { 44_100 } else { 48_000 };
        let times = (rate / base).max(1) as usize;
        let dense = times.min(2);
        let between = times / dense;
        let kernel = (0..between).flat_map(|q| interpolator(q as f64 / between as f64)).collect();
        let keep = KEEP * dense;
        let knobs = Knobs { rise: MOST, ..Knobs::default() };
        let smooth = Knobs { envelope: 0.95, ..knobs };
        RebuildPeaks {
            base: rate as f64 / times as f64, times, dense,
            input: vec![0.0; HOP * times], output: vec![0.0; HOP * times], fill: 0, hops: 0,
            full: vec![0.0; if between > 1 { LATE * times } else { 0 }], coarse: vec![0.0; KEEP],
            raw: vec![0.0; keep], bent: vec![0.0; keep], cut: vec![false; keep], sum: vec![0.0; keep], norm: vec![0.0; keep], arch: vec![0.0; keep],
            list: Vec::with_capacity(FRAME * dense), kernel,
            plans: vec![Plan::default(); PLANS], belief: Belief::default(),
            finder: Finder::new(WINDOW), fitter: Fitter::new(WINDOW), choice: Choice::new(knobs, smooth, 1), closer: (dense > 1).then(|| Choice::new(knobs, smooth, dense)), patch: vec![0.0; FRAME], say: vec![0.0; FRAME], half: interpolator(0.5).collect(),
            top: 0.0, found: None, tally: Tally { rise: 1.0, ..Tally::default() }, evidence: Evidence::default(),
        }
    }

    pub fn tally(&self) -> Tally {
        self.tally
    }

    /// What is known about the newest segment: the one that is heard 47 to 71 hops of 1024 samples (at 44.1 or 48 kHz) later.
    pub fn evidence(&self) -> Evidence {
        self.evidence
    }

    /// One hop is in `input`; afterwards one is in `output`.
    fn hop(&mut self) {
        let (n, keep) = (HOP * self.dense, KEEP * self.dense);
        for list in [&mut self.raw, &mut self.bent, &mut self.sum, &mut self.norm, &mut self.arch] {
            list.copy_within(n.., 0);
            list[keep - n..].fill(0.0);
        }
        self.cut.copy_within(n.., 0);
        self.cut[keep - n..].fill(false);
        self.coarse.copy_within(HOP.., 0);
        for (c, x) in self.coarse[KEEP - HOP..].iter_mut().zip(self.input.iter().step_by(self.times)) { *c = *x }
        for (r, x) in self.raw[keep - n..].iter_mut().zip(self.input.iter().step_by(self.times / self.dense)) { *r = *x }
        self.bent[keep - n..].copy_from_slice(&self.raw[keep - n..]);
        self.hops += 1;
        self.think(self.hops % 24);
        self.rebuild();
        self.deliver();
    }

    /// The analysis, a piece at a time. `phase`: hops since the last segment was complete.
    fn think(&mut self, phase: usize) {
        // the window ended when `phase` was 0; it is still there, further back
        let from = back(WINDOW + phase * HOP);
        let y = &self.coarse[from..from + WINDOW];
        match phase {
            0..PARTS => {
                if phase == 0 {
                    self.top = y.iter().fold(0.0f64, |a, v| a.max(v.abs()));
                    self.fitter.best.clear();
                }
                self.finder.work(phase, y, self.base);
                self.found = self.finder.found;
            }
            SHORT | LONG if self.needs_a_curve(phase == LONG) => {
                // what helped before is a good start, on the scale of this window
                let old = &self.belief.curve;
                let start = if old.is_some() && (old.top / self.top - 1.0).abs() < 0.02 { old.weights } else { [0.0; J] };
                self.fitter.begin((phase == LONG) as usize, y, self.top, start);
            }
            SHORT..THINK if self.needs_a_curve(phase > LONG) => {
                self.fitter.work();
            }
            THINK => self.decide(from),
            _ => {}
        }
    }

    /// Whether the fit with short frames, or (`second`) the one with long ones, can tell anything: not when there is a sharp ceiling and the music lies
    /// at it no longer than music does, then that says it all. Beside a good one the second fit only runs if the first found something, and none
    /// once the track has shown again and again that it was cut and not bent.
    fn needs_a_curve(&self, second: bool) -> bool {
        let Some(c) = self.found.filter(|_| self.finder.shape.0 < 0.3 && self.finder.shape.2 < 0.45) else { return self.top > 0.0 };
        let good = c.tops >= 20 && c.straight > 0.9 && c.crowd > 10.0 && c.core < 0.004 * c.level;
        if c.is_exact() || (good && !c.is_plain()) || (c.crowd > 20.0 && c.straight > 0.95 && c.width < 0.004 * c.level) { return false }
        let (b, best) = (&self.belief, &self.fitter.best);
        !(good && ((second && best.lift(0.95 * best.top) < 0.03 * best.top) || (b.cut > 3 && b.bent <= 0 && !b.curve.is_some())))
    }

    /// Settles the plan of the middle segment of the window that begins at `from`.
    fn decide(&mut self, from: usize) {
        let y = &self.coarse[from..from + WINDOW];
        let (top, made, barely) = (self.top, self.finder.made_so, self.finder.barely);
        let verdict = if top > 0.0 { self.fitter.verdict(y) } else { Verdict::Nothing };
        let b = &mut self.belief;
        // a sound that was made flat is so most of the time; when a note of it rings out it looks like clipped music
        let judge = |trust: &mut i32, made: bool, sure: bool, least: i32| {
            if made { *trust = (*trust - if barely { 1 } else { 2 }).max(-DOUBT) } else if sure { *trust = (*trust + 1).min(DOUBT) }
            *trust >= least + made as i32 // music trusted for long may lie at its ceiling for a while
        };
        // a few tops of a filtered cut may be chance; in a file cut before they are not
        let found = self.found.filter(|c| c.tops >= 8 || c.core < 6.0 * STEP || b.cut > 0);
        let cut_ok = judge(&mut b.cut, made || (found.is_some() && verdict == Verdict::MadeSo), found.is_some(), 1);
        let likely = verdict == Verdict::Likely;
        let goes_on = verdict == Verdict::Mild && (b.curve.is_some() || b.bent > 2);
        let bent_ok = judge(&mut b.bent, made || verdict == Verdict::MadeSo, goes_on || likely || verdict == Verdict::Sure, if likely { 3 } else { 1 })
            && (verdict != Verdict::Mild || goes_on);
        // whoever takes the curve for part of the sound takes a ceiling with worn edges for it too, unless it has long been proven
        let mut ceiling = found.filter(|c| cut_ok && (c.core < 6.0 * STEP || b.bent > -2 || (b.cut > 2 && c.crowd > 10.0 && !c.is_plain())));
        // a ceiling proven before needs one top only to be there still
        if ceiling.is_some_and(|c| c.is_plain() || c.crowd > 10.0) {
            b.ceiling = ceiling;
        } else if let Some(c) = b.ceiling {
            if !cut_ok || (c.is_plain() && top > c.level + 2.0 * c.width) { b.ceiling = None } else if found.is_none() && self.finder.is_still(y, &c) { ceiling = Some(c) }
        }
        let mut curve = false;
        if !bent_ok {
            b.curve.clear();
        } else if verdict != Verdict::Nothing {
            b.curve.copy_from(&self.fitter.best);
            curve = true;
        } else if top > 1.01 * b.curve.top {
            b.curve.clear();
        } else if b.curve.is_some() && top > 0.9 * b.curve.top && !made_so(y, &b.curve).0 {
            curve = self.fitter.test(y, &b.curve) > 2.0;
        }
        // a tilted ceiling looks like a weak curve
        if curve && self.fitter.best.gain < 1000.0 && b.cut > 0 && ceiling.is_none_or(|c| !c.is_plain()) { curve = false }
        if curve {
            // and a rounded top like a wide ceiling: under a curve only what is level to the last bit was cut
            if ceiling.is_some_and(|c| c.core > 0.001 * c.level) { b.cut -= 1 }
            ceiling = Ceiling::at_top(y, top);
        } else if ceiling.is_some_and(|c| c.is_plain() && c.core < 0.0005 * c.level && c.width > 0.008 * c.level) {
            // a flat top on rounded shoulders whose curve is not known: a repair of the flat part alone makes thorns of them
            (ceiling, b.ceiling) = (None, None);
        }
        let best = &self.fitter.best;
        let lift = |u: f64| if best.is_some() { best.lift(u * best.top) / (u * best.top) } else { 0.0 };
        let confidence = if curve { let each = best.gain / (made_so(y, &b.curve).2 + 1.0); each / (each + 0.05) } else { ceiling.map_or(0.0, |c| c.straight * c.crowd / (c.crowd + 5.0)) };
        self.evidence = Evidence {
            top, found: self.found, verdict, gain: best.gain, lift: [0.5, 0.8, 0.95].map(lift), shape: self.finder.shape, made_so: made, trust: (b.cut, b.bent),
            cut: ceiling.is_some(), bent: curve, confidence,
        };
        self.tally.segments += 1;
        self.tally.cut += ceiling.is_some() as u64;
        self.tally.bent += curve as u64;
        self.tally.doubted += (ceiling.is_none() && !curve && (self.found.is_some() || made || verdict != Verdict::Nothing)) as u64;
        self.plans.rotate_left(1);
        let plan = &mut self.plans[PLANS - 1];
        plan.ceiling = ceiling;
        plan.rail = self.finder.rail.filter(|_| ceiling.is_some_and(|c| !c.is_plain()));
        if curve { plan.curve.copy_from(&self.belief.curve) } else { plan.curve.clear() }
        self.carry_out(from + SEGMENT);
    }

    /// Undoes the curve in the segment that begins at `from`, at the base rate, and marks what was cut.
    fn carry_out(&mut self, from: usize) {
        let d = self.dense;
        let (at, n) = (from * d, SEGMENT * d);
        let (old, new) = (&self.plans[PLANS - 2], &self.plans[PLANS - 1]);
        for i in 0..n {
            let v = self.raw[at + i];
            let add = bend(old, new, i as f64 / d as f64, v);
            if add != 0.0 { self.bent[at + i] = v + add } // else the sample itself, down to the sign of a zero
        }
        let Some(c) = new.ceiling else { return };
        for i in 0..n { self.cut[at + i] = self.finder.is_cut(self.raw[at + i], SEGMENT + i / d, (i % d) as f64 / d as f64, &c) || new.rail.is_some_and(|r| self.raw[at + i].abs() >= r.least(self.raw[at + i])) }
        let (mut i, to) = (at, at + n);
        while i < to {
            if !self.cut[i] { i += 1; continue }
            let a = i;
            while i < to && self.cut[i] && self.raw[i] * self.raw[a] > 0.0 { i += 1 }
            let list = &mut self.arch;
            arch(&self.bent, a, i, |q, v| list[q] = v.abs());
        }
    }

    /// The frame whose first hop gets its last contribution now.
    fn rebuild(&mut self) {
        let (at, n) = (back(LATE) * self.dense, FRAME * self.dense);
        self.list.clear();
        for i in 0..n {
            if !self.cut[at + i] { continue }
            let v = self.bent[at + i];
            let guess = if self.norm[at + i] > 0.0 { (self.sum[at + i] / self.norm[at + i]).abs() } else { v.abs() + self.arch[at + i] };
            self.list.push(Cut { at: i, low: v, guess });
        }
        if self.dense == 1 {
            self.choice.solve(&self.bent[at..at + n], &self.list);
            self.take(at);
        } else if let Some(c) = self.closer.as_mut().filter(|_| self.list.len() <= FEW) {
            std::mem::swap(c, &mut self.choice);
            self.choice.solve(&self.bent[at..at + n], &self.list);
            self.take(at);
            if let Some(c) = &mut self.closer { std::mem::swap(c, &mut self.choice) }
        } else {
            self.rebuild_every_other(at);
        }
    }

    /// Adds what the solver found to the sums.
    fn take(&mut self, at: usize) {
        for (j, c) in self.list.iter().enumerate() {
            self.sum[at + c.at] += self.choice.weight[j] * self.choice.value[j].copysign(c.low);
            self.norm[at + c.at] += self.choice.weight[j];
        }
    }

    /// The same frame at the base rate, where so many cut samples can still be solved well; those between by interpolation.
    fn rebuild_every_other(&mut self, at: usize) {
        for (p, b) in self.patch.iter_mut().zip(self.bent[at..].iter().step_by(2)) { *p = *b }
        // the list keeps its order: first those at the base rate
        let mut k = 0;
        for i in 0..self.list.len() {
            if self.list[i].at % 2 == 0 {
                self.list[k] = Cut { at: self.list[i].at / 2, ..self.list[i] };
                k += 1;
            }
        }
        self.list.truncate(k);
        self.choice.solve(&self.patch, &self.list);
        self.say.fill(0.0);
        for (j, c) in self.list.iter().enumerate() {
            self.say[c.at] = self.choice.weight[j];
            if self.choice.weight[j] > 0.0 { self.patch[c.at] = self.choice.value[j].copysign(c.low) }
        }
        let half = &self.half;
        for i in TAPS..FRAME - TAPS {
            for odd in 0..2 {
                let p = at + 2 * i + odd;
                if !self.cut[p] { continue }
                let (v, w) = if odd == 0 {
                    (self.patch[i], self.say[i])
                } else {
                    // one alone between two that were not cut is worth a little too
                    (half.iter().zip(&self.patch[i + 1 - TAPS..]).map(|(h, v)| h * v).sum(), self.say[i].max(self.say[i + 1]).max(1e-6))
                };
                self.sum[p] += w * v;
                self.norm[p] += w;
            }
        }
    }

    /// Value of sample `i`, rebuilt if it was cut.
    fn value(&self, i: usize) -> f64 {
        if self.cut[i] && self.norm[i] > 0.0 { bounded(self.sum[i] / self.norm[i], self.bent[i], self.raw[i]) } else { self.bent[i] }
    }

    fn deliver(&mut self) {
        let k = self.times / self.dense;
        // samples between rebuilt ones need those on both sides: one hop later
        let at = back(LATE + if k > 1 { HOP } else { 0 }) * self.dense;
        for i in 0..HOP * self.dense {
            if k == 1 {
                self.output[i] = self.value(at + i);
                self.tally.note(self.raw[at + i], self.output[i]);
                continue;
            }
            let ring = (self.hops - 1) * HOP * self.times % self.full.len(); // what stands there came LATE before this hop
            for q in 0..k {
                let p = ring + i * k + q;
                let v = std::mem::replace(&mut self.full[p], self.input[i * k + q]);
                self.output[i * k + q] = if q == 0 { self.value(at + i) } else { self.between(at + i, q, v) };
                self.tally.note(v, self.output[i * k + q]);
            }
        }
    }

    /// The `q`-th sample of the file after rebuilt sample `b`, where it is `v`.
    fn between(&self, b: usize, q: usize, v: f64) -> f64 {
        let k = self.times / self.dense;
        // segments end where `hops` is a multiple of 24, and are planned THINK hops and one more segment later
        let since = (self.hops + 24 - THINK) % 24 + THINK;
        let behind = back(SEGMENT + since * HOP) * self.dense - 1 - b; // from the end of the newest planned segment
        let n = SEGMENT * self.dense;
        let (seg, place) = (behind / n, (n - 1 - behind % n) as f64 + q as f64 / k as f64);
        let add = if seg + 2 <= PLANS { bend(&self.plans[PLANS - 2 - seg], &self.plans[PLANS - 1 - seg], place / self.dense as f64, v) } else { 0.0 };
        let bent = if add != 0.0 { v + add } else { v };
        let (l, r) = (self.cut[b], self.cut[b + 1]);
        if !(l || r) { return bent }
        let edge = if l { self.raw[b] } else { self.raw[b + 1] };
        let was_cut = match self.plans.get((PLANS - 1).wrapping_sub(seg)).and_then(|p| p.ceiling) {
            Some(c) if c.is_plain() => v.abs() >= c.least(v),
            _ => l && r || v.abs() >= 0.9995 * edge.abs(),
        };
        if v * edge <= 0.0 || !was_cut { return bent }
        let h = &self.kernel[q * 2 * TAPS..(q + 1) * 2 * TAPS];
        bounded(h.iter().enumerate().map(|(i, h)| h * self.value(b + 1 + i - TAPS)).sum(), bent, v)
    }
}

/// `x`, but on the side of `bent`, no smaller, and no more than twice the sample `v` of the file. This is what keeps the process safe whatever the solver says.
fn bounded(x: f64, bent: f64, v: f64) -> f64 {
    let least = bent.abs();
    if x.is_finite() { (x * bent.signum()).clamp(least, (MOST * v.abs()).max(least)) * bent.signum() } else { bent }
}

/// What the curves of a segment and the one before it add to `v`, `i` samples at the base rate into the segment.
fn bend(old: &Plan, new: &Plan, i: f64, v: f64) -> f64 {
    let b = new.curve.lift(v);
    if i >= FADE as f64 { return b }
    let a = old.curve.lift(v);
    if a == b { b } else { a + (i + 0.5) / FADE as f64 * (b - a) }
}

impl Tally {
    fn note(&mut self, old: f64, new: f64) {
        if old == new { return }
        self.changed += 1;
        self.rise = self.rise.max(new / old);
    }
}

impl Process for RebuildPeaks {
    fn process(&mut self, mut block: &mut [f64]) {
        while !block.is_empty() {
            let n = block.len().min(self.input.len() - self.fill);
            let (now, rest) = block.split_at_mut(n);
            for (i, x) in now.iter_mut().enumerate() {
                // broken and absurd samples are silence, before they can reach any state
                self.input[self.fill + i] = if x.abs() <= LOUDEST { *x } else { 0.0 };
                *x = self.output[self.fill + i];
            }
            self.fill += n;
            if self.fill == self.input.len() {
                self.hop();
                self.fill = 0;
            }
            block = rest;
        }
    }

    fn reset(&mut self) {
        for list in [&mut self.output, &mut self.full, &mut self.coarse, &mut self.raw, &mut self.bent, &mut self.sum, &mut self.norm, &mut self.arch] { list.fill(0.0) }
        self.cut.fill(false);
        for p in &mut self.plans { p.curve.clear(); (p.ceiling, p.rail) = (None, None) }
        self.belief.curve.clear();
        (self.belief.ceiling, self.belief.cut, self.belief.bent) = (None, 0, 0);
        self.finder.reset();
        self.fitter.best.clear();
        self.choice.reset();
        if let Some(c) = &mut self.closer { c.reset() }
        (self.fill, self.hops, self.top, self.found) = (0, 0, 0.0, None);
        (self.tally, self.evidence) = (Tally { rise: 1.0, ..Tally::default() }, Evidence::default());
    }

    fn delay(&self) -> usize {
        (LATE + if self.times > self.dense { HOP } else { 0 }) * self.times
    }
}
