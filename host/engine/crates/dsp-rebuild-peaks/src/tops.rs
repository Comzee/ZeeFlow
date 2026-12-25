// SPDX-License-Identifier: MIT
//! Where was something cut off? Finds tops that are straight where a natural one would be round, the level they were cut at, and the
//! gentle filter that tilted them afterwards. SOURCE: own | docs/dsp/rebuild-peaks-notes.md "Finding"

use crate::dense::solve;

/// Lengths of a top that are tried, in samples less one.
const SPANS: [usize; 15] = [2, 3, 4, 6, 8, 12, 16, 24, 32, 48, 64, 96, 128, 192, 256];
/// A parabola that leaves its chord by d over a span falls by at most 3 d (4 d for two samples) over half a span more. A cut one falls much further.
const RATIO: f64 = 8.0;
/// Tops under this part of the loudest are not looked at; the fall must be this part of it at least.
const LEVEL: f64 = 0.4;
const LEAST: f64 = 0.01;
const STEPPY: f64 = 0.85;
/// One step of 16 bits.
pub const STEP: f64 = 1.0 / 32768.0;
/// Corners in Hz of the one-pole low-passes that undo what came after the clipping, and how much of each is expected. The slowest stands for the integral
/// that undoes a DC blocker with its corner at SLOW x 0.3 Hz or thereabouts, the others for a gentle equaliser.
const POLES: [f64; 7] = [0.3, 10.0, 60.0, 300.0, 1200.0, 4000.0, 10000.0];
const SLOW: f64 = 40.0;
const USUAL: [f64; 7] = [SLOW, 0.12, 0.12, 0.12, 0.12, 0.12, 0.12];
const N: usize = POLES.len();
/// Samples a block of the share rule has.
const BLOCK: usize = 2048;
const BINS: usize = 40_000;

/// A proven ceiling in the window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ceiling {
    /// Level, on the scale of the levelled signal, and half the width of the crowd around it.
    pub level: f64,
    pub width: f64,
    /// The same before it was widened to take in what a dither or a filter spread.
    pub core: f64,
    /// How many times more samples lie there than just below.
    pub crowd: f64,
    /// Excursions that reach it, and the part of them that is straight.
    pub tops: usize,
    pub straight: f64,
    /// What to add of each low-passed copy to level the tops.
    pub filter: [f64; N],
    /// 0: both signs, else the sign.
    pub side: i8,
    /// The one value that all tops above zero have in the file, and the same below zero; none where they are spread, by a dither for example.
    pub exact: [Option<f64>; 2],
}

impl Ceiling {
    /// Tops at the largest value of all, `top`, if there are any: three equal samples each. Under a curve they need no more proof.
    pub fn at_top(y: &[f64], top: f64) -> Option<Ceiling> {
        let width = 2.5 * STEP;
        let at = |v: f64| v.abs() >= top - width;
        let tops = y.windows(4).filter(|w| at(w[1]) && at(w[2]) && at(w[3]) && !at(w[0]) && w[1] * w[2] > 0.0 && w[2] * w[3] > 0.0).count();
        (tops >= 3).then_some(Ceiling { level: top, width, core: width, crowd: 0.0, tops, straight: 1.0, filter: [0.0; N], side: 0, exact: one_value(y, top, width) })
    }

    /// Cut in this very file: every top at one value, no shoulder below it.
    pub fn is_exact(&self) -> bool {
        self.width == self.core && self.width < 6.0 * STEP && self.is_plain()
    }

    /// The least magnitude a sample with the sign of `v` has if it was cut. Where the file says it exactly there is no tolerance: a sample one step
    /// below was kept.
    pub fn least(&self, v: f64) -> f64 {
        self.exact[(v < 0.0) as usize].unwrap_or(self.level - self.width)
    }

    /// Whether the tops were level as they came.
    pub fn is_plain(&self) -> bool {
        self.filter == [0.0; N]
    }
}

/// The value above and below zero at which the tops near a level are flat to the last bit, if they are. A clipper leaves one value from the first to the
/// last sample it cut; lower ones lie before and behind those and were kept, however near they are. A dither makes the values change along a top.
fn one_value(y: &[f64], level: f64, width: f64) -> [Option<f64>; 2] {
    [1.0, -1.0].map(|sign| {
        let at = |v: f64| (v * sign - level).abs() <= width;
        let most = y.iter().filter(|v| at(**v)).fold(0.0f64, |a, v| a.max(v * sign));
        // tops of three samples and more near the level, and those that reach the largest value; samples from the first to the last one with that value
        let (mut tops, mut reach, mut inside, mut same) = (0, 0, 0, 0);
        for top in y.chunk_by(|a, b| at(*a) && at(*b)).filter(|t| t.len() >= 3) {
            tops += 1;
            let is = |v: &f64| v * sign == most;
            let (Some(a), Some(b)) = (top.iter().position(is), top.iter().rposition(is)) else { continue };
            reach += 1;
            if b - a >= 2 {
                inside += b - a + 1;
                same += top[a..=b].iter().filter(|v| is(v)).count();
            }
        }
        if inside < 12 {
            // Too few to tell from chance, a dither may give the same value three times: then hardly anything may lie just below.
            let count = |from: f64| y.iter().filter(|v| at(**v) && **v * sign >= from).count();
            (same, inside) = (count(most), count(most - 3.5 * STEP).max(3));
        }
        (10 * same >= 9 * inside && 2 * reach >= tops).then_some(most)
    })
}

/// Calls one search is spread over.
pub const PARTS: usize = 5;

pub struct Finder {
    pub marks: Vec<bool>, // samples in straight tops
    steps: Vec<i32>,
    level: Vec<f64>, // the levelled signal
    low: Vec<[f64; N]>,
    bins: Vec<u32>,
    shares: Vec<f64>,
    /// Of the last candidate: median and relative spread of the time at the ceiling, and the part of a half wave that lies there.
    pub shape: (f64, f64, f64),
    /// The window has a ceiling, but the sound was made that way.
    pub made_so: bool,
    /// But only just: a long note may lie there so much of the time.
    pub barely: bool,
    pub found: Option<Ceiling>,
    /// The level where music that was cut, filtered and cut again was cut last; `found` is then the first.
    pub rail: Option<Ceiling>,
    top: f64,
    state: [f64; N], // of the low-passes where the next window begins
    open: bool, // whether tilted ceilings are worth a look
    steppy: bool, // nearly everything loud is a straight top
}

impl Finder {
    pub fn new(window: usize) -> Self {
        Finder { marks: vec![false; window], steps: vec![0; window + 1], level: vec![0.0; window], low: vec![[0.0; N]; window], bins: vec![0; BINS + 1], shares: Vec::with_capacity(window / 2), shape: (0.0, 0.0, 0.0), made_so: false, barely: false, found: None, rail: None, top: 0.0, state: [0.0; N], open: false, steppy: false }
    }

    /// Marks every sample of `y` that lies in a straight top. `top`: the largest magnitude.
    pub fn mark(&mut self, y: &[f64], top: f64) {
        self.steps.fill(0);
        let n = y.len();
        let (floor, least) = (LEVEL * top, LEAST * top);
        for span in SPANS {
            let out = span.div_ceil(2);
            for i in out..n.saturating_sub(span + out) {
                let a = y[i];
                if a.abs() <= floor { continue }
                let s = a.signum();
                let (l, r) = (a.abs(), s * y[i + span]);
                if r <= floor { continue }
                let slope = (r - l) / span as f64;
                let reach = slope * out as f64;
                let (dl, dr) = (l - reach - s * y[i - out], r + reach - s * y[i + span + out]);
                let d = 0.5 * (dl + dr);
                if !(dl > 0.0 && dr > 0.0 && d > least) || (r - l).abs() >= 0.5 * d { continue }
                let room = (d / RATIO).min(0.5 * dl.min(dr)) - STEP;
                if room <= 0.0 { continue }
                let (mut hi, mut lo) = (0.0f64, 0.0f64);
                let straight = (1..span).all(|k| {
                    let t = s * y[i + k] - l - slope * k as f64;
                    (hi, lo) = (hi.max(t), lo.min(t));
                    hi - lo <= room
                });
                if straight {
                    self.steps[i] += 1;
                    self.steps[i + span + 1] -= 1;
                }
            }
        }
        let mut open = 0;
        for (m, s) in self.marks.iter_mut().zip(&self.steps) {
            open += s;
            *m = open > 0;
        }
    }

    /// The ceiling of `y`, if there is one. `rate`: of the samples in `y`. The next window has to begin after the first third of this one.
    pub fn find(&mut self, y: &[f64], rate: f64) -> Option<Ceiling> {
        for part in 0..PARTS { self.work(part, y, rate) }
        self.found
    }

    /// Forgets the track.
    pub fn reset(&mut self) {
        self.state = [0.0; N];
        (self.found, self.rail, self.made_so, self.barely, self.open, self.steppy, self.top) = (None, None, false, false, false, false, 0.0);
    }

    /// One of the [`PARTS`] of [`find`](Finder::find), to be called in order; then the answer is in `found`.
    pub fn work(&mut self, part: usize, y: &[f64], rate: f64) {
        match part {
            0 => {
                (self.found, self.rail, self.made_so, self.barely, self.open, self.steppy) = (None, None, false, false, false, false);
                self.top = y.iter().fold(0.0f64, |a, v| a.max(v.abs()));
                // the low-passes run through the whole track
                let gain = POLES.map(|f| 1.0 - (-2.0 * std::f64::consts::PI * f / rate).exp());
                let mut state = self.state;
                for (v, low) in y.iter().zip(&mut self.low) {
                    for k in 0..N { state[k] += gain[k] * (v - state[k]) }
                    *low = state;
                }
                self.state = self.low[y.len() / 3 - 1];
                if self.top < 64.0 * STEP { return }
                self.mark(y, self.top);
                // a sound of nothing but steps: even a sine cut by 6 dB is only flat for three quarters of its loud samples
                let (loud, flat) = self.marks.iter().zip(y).filter(|(_, v)| v.abs() > LEVEL * self.top).fold((0, 0), |(l, f), (m, _)| (l + 1, f + *m as usize));
                self.steppy = loud > 256 && flat as f64 > STEPPY * loud as f64;
                self.made_so = self.steppy;
            }
            1 if self.top >= 64.0 * STEP && !self.steppy => {
                self.level[..y.len()].copy_from_slice(y);
                for side in [0i8, 1, -1] {
                    self.found = self.judge(y.len(), side, self.top, if side == 0 { 5.0 } else { 8.0 }, 4);
                    if self.found.is_some() || self.made_so { break }
                }
                // a crowd that is not sharp may be a tilted ceiling seen from the side, and one that few of the straight tops reach is not the only one
                let straight = self.marks.iter().filter(|m| **m).count();
                let last = self.found.filter(|c| c.core < 6.0 * STEP).map(|c| Ceiling { width: c.core, ..c });
                let outside = last.map_or(0, |c| straight - self.reach(y, &c));
                self.open = !self.made_so && straight >= 24 && self.found.is_none_or(|c| c.core > 6.0 * STEP && c.crowd < 30.0 || outside >= 24 && outside * 8 > straight);
                self.rail = last.filter(|_| self.open);
            }
            2.. if self.open => {
                // a sound that is flat behind a filter is so for every start
                let top = self.top;
                let Some(filter) = self.align(y, [0.97, 0.88, 0.78][part - 2] * top) else { return };
                let mut most = 0.0f64;
                for i in 0..y.len() {
                    self.level[i] = y[i] + (0..N).map(|k| filter[k] * self.low[i][k]).sum::<f64>();
                    most = most.max(self.level[i].abs());
                }
                if !(most < 2.0 * top) { return }
                if let Some(c) = self.judge(y.len(), 0, most, 5.0, 8) {
                    let better = |b: Ceiling| match self.rail {
                        _ if !b.is_plain() => c.crowd > b.crowd,
                        None => c.crowd > 2.0 * b.crowd,
                        // it has to explain a good part of the straight tops that the last ceiling does not, or many more than that one does
                        Some(r) => {
                            let outside = |i: &usize| self.marks[*i] && y[*i].abs() < r.level - r.width;
                            let (all, mine) = (0..y.len()).filter(outside).fold((0, 0), |(a, m), i| (a + 1, m + (self.level[i].abs() >= c.level - c.width) as usize));
                            3 * mine > all || mine > 2 * self.reach(y, &r)
                        }
                    };
                    if self.found.is_none_or(better) { self.found = Some(Ceiling { filter, ..c }) }
                }
            }
            _ => {}
        }
    }

    /// Samples of `y` in straight tops that lie at `c`.
    fn reach(&self, y: &[f64], c: &Ceiling) -> usize {
        self.marks.iter().zip(y).filter(|(m, v)| **m && v.abs() >= c.level - c.width).count()
    }

    /// The gentlest filter that brings the straight tops to one level: reweighted least squares, each top with the same say, the coefficients
    /// expected around 0 with a deviation of USUAL.
    fn align(&self, y: &[f64], start: f64) -> Option<[f64; N]> {
        const M: usize = N + 1;
        let (mut a, mut c) = ([0.0; N], start);
        for (round, spread) in [0.08, 0.07, 0.05, 0.03, 0.02, 0.015, 0.01, 0.01, 0.01].into_iter().enumerate() {
            let mut g = [[0.0; M]; M];
            let mut b = [0.0; M];
            let mut tops = 0.0;
            let mut i = 0;
            let last = self.rail.map_or(f64::INFINITY, |r| r.level - r.width); // what was cut again tells nothing of the first level
            while i < y.len() {
                if !self.marks[i] { i += 1; continue }
                let mut j = i;
                while j < y.len() && self.marks[j] { j += 1 }
                if y[i..j].iter().any(|v| v.abs() >= last) { i = j; continue }
                let share = 1.0 / (j - i) as f64;
                for q in i..j {
                    let (s, v) = (y[q].signum(), y[q].abs());
                    let mut x = [-1.0; M];
                    for k in 0..N { x[k] = s * self.low[q][k] }
                    let e = (v + (0..N).map(|k| a[k] * x[k]).sum::<f64>() - c) / (c * spread);
                    let w = share / (1.0 + e * e).powi(2);
                    tops += w;
                    for p in 0..M {
                        for r in 0..=p { g[p][r] += w * x[p] * x[r] }
                        b[p] -= w * x[p] * v;
                    }
                }
                i = j;
            }
            if tops < 2.0 { return None }
            for (k, row) in g.iter_mut().enumerate().take(N) { row[k] += (spread * c / USUAL[k]).powi(2) }
            if round < 2 { // the level holds still until the tilt is known
                g[N][N] += 1e3 * tops;
                b[N] += 1e3 * tops * c;
            }
            g[N][N] += 1e-9;
            let x = solve(&mut g, &b)?;
            a.copy_from_slice(&x[..N]);
            c = x[N];
            if !(c > 0.3 * start && c < 2.0 * start) { return None }
        }
        Some(a)
    }

    /// Looks for a level in `self.level` where samples crowd and most excursions are straight.
    fn judge(&mut self, n: usize, side: i8, top: f64, crowd: f64, least: usize) -> Option<Ceiling> {
        let scale = BINS as f64 / 1.02 / top;
        let mine = |v: f64| side == 0 || v * side as f64 > 0.0;
        self.bins.fill(0);
        for &v in &self.level[..n] {
            if mine(v) { self.bins[1 + (v.abs() * scale) as usize] += 1 }
        }
        for i in 0..BINS { self.bins[i + 1] += self.bins[i] } // bins[i]: samples under i / scale
        let all = self.bins[BINS];
        let count = |a: f64, b: f64| { let at = |x: f64| self.bins[(x * scale).clamp(0.0, BINS as f64) as usize]; at(b).saturating_sub(at(a)) as f64 };
        let mut best: Option<Ceiling> = None;
        for width in [2.5 * STEP, 0.001 * top, 0.003 * top, 0.01 * top] {
            let mut found: Option<(f64, f64)> = None;
            let one = 1.0 / scale;
            for i in (0.6 * top * scale) as usize..BINS {
                if self.bins[i + 1] == self.bins[i] { continue }
                let c = (i as f64 + 0.5) * one;
                let at = count(c - width, c + width + one);
                let above = (all - self.bins[((c + 2.0 * width) * scale + 1.0).min(BINS as f64) as usize]) as f64;
                let below = count(c - 6.0 * width, c - 2.0 * width);
                let r = at / (0.5 * below + 2.0);
                if above <= 0.1 * at && r >= crowd && found.is_none_or(|f| r > f.1) { found = Some((c, r)) }
            }
            let Some((c, r)) = found else { continue };
            let exact = width < 3.0 * STEP;
            let (tops, straight) = if exact { self.exact(n, side, c, width + one) } else { self.excursions(n, side, c - width - one) };
            if tops >= (if exact { 3 } else { least }) && straight >= 0.55 && best.is_none_or(|b| r > b.crowd) {
                best = Some(Ceiling { level: c, width: width + one, core: width + one, crowd: r, tops, straight, filter: [0.0; N], side, exact: [None; 2] });
            }
        }
        let mut c = best?;
        // the crowd may be wider than its core: widen while that takes in more samples than the music just below would give
        let usual = count(0.90 * c.level, 0.96 * c.level) / (0.06 * c.level);
        for wider in [0.001, 0.003, 0.01, 0.02] {
            let w = wider * c.level;
            if w <= c.width { continue }
            let now = count(c.level - c.width, c.level + c.width);
            let last = count(c.level - 0.03 * c.level, c.level + 0.03 * c.level);
            if last - now - usual * (0.03 * c.level - c.width) < 0.03 * now + 2.0 { break }
            c.width = w;
        }
        c.exact = one_value(&self.level[..n], c.level, c.width);
        self.made_so = self.is_a_flat_sound(n, &c);
        (!self.made_so).then_some(c)
    }

    /// Whether anything in the window last given to [`find`](Finder::find) was cut at `c`, a ceiling found before: one top will do, and hardly anything
    /// may lie above.
    pub fn is_still(&mut self, y: &[f64], c: &Ceiling) -> bool {
        let (mut at, mut above) = (0, 0);
        for i in 0..y.len() {
            let v = y[i] + if c.is_plain() { 0.0 } else { (0..N).map(|k| c.filter[k] * self.low[i][k]).sum() };
            self.level[i] = v;
            at += ((v.abs() - c.level).abs() <= c.width) as usize;
            above += (v.abs() > c.level + 2.0 * c.width) as usize;
        }
        if above * 10 > at { return false }
        let (tops, straight) = if c.core < 6.0 * STEP { self.exact(y.len(), c.side, c.level, c.core) } else { self.excursions(y.len(), c.side, c.level - c.core) };
        tops > 0 && straight >= 0.55
    }

    /// Excursions of three samples or more over `level`: how many, and the part that is straight.
    fn excursions(&self, n: usize, side: i8, level: f64) -> (usize, f64) {
        let (mut tops, mut straight, mut i) = (0, 0, 0);
        while i < n {
            let v = self.level[i];
            if v.abs() < level || (side != 0 && v * (side as f64) < 0.0) { i += 1; continue }
            let (from, s) = (i, v.signum());
            let mut marked = 0;
            while i < n && s * self.level[i] >= level { marked += self.marks[i] as usize; i += 1 }
            if i - from >= 3 {
                tops += 1;
                straight += (2 * marked > i - from) as usize;
            }
        }
        (tops, straight as f64 / tops.max(1) as f64)
    }

    /// The same for an untouched ceiling: tops of two equal samples count too when both neighbours lie far lower, but not twice the same top, as a loop has it.
    fn exact(&self, n: usize, side: i8, c: f64, width: f64) -> (usize, f64) {
        let at = |v: f64| (v.abs() - c).abs() <= width && (side == 0 || v * side as f64 > 0.0);
        let (mut tops, mut cut, mut i) = (0, 0, 1);
        let mut seen = [(f64::NAN, f64::NAN); 8];
        while i + 1 < n {
            if !at(self.level[i]) { i += 1; continue }
            let (from, s) = (i, self.level[i].signum());
            while i + 1 < n && at(self.level[i]) && s * self.level[i] > 0.0 { i += 1 }
            if i - from < 2 { continue }
            let (l, r) = (c - s * self.level[from - 1], c - s * self.level[i]);
            let long = (i - from) as f64;
            // a parabola with so many samples in 2 widths falls by 9 widths at most just outside (docs/dsp/source-care-notes.md "Declipping"), less if longer
            let sharp = if i - from == 2 { l.min(r) > 40.0 * STEP } else { l.min(r) > 2.0 * STEP && 0.5 * (l + r) > 24.0 * STEP * (1.0 + 4.0 / long) };
            if seen.iter().any(|p| (p.0 - l).abs() < 4.0 * STEP && (p.1 - r).abs() < 4.0 * STEP) { continue }
            seen[tops % 8] = (l, r);
            tops += 1;
            cut += sharp as usize;
        }
        (tops, cut as f64 / tops.max(1) as f64)
    }

    /// Square waves, clipped oscillators and fuzz lie at their ceiling most of the time, or always for the same part of it. Clipped music only now and then.
    fn is_a_flat_sound(&mut self, n: usize, c: &Ceiling) -> bool {
        self.shares.clear();
        for block in self.level[..n].chunks_exact(BLOCK) {
            let at = block.iter().filter(|v| v.abs() >= c.level - c.width).count();
            if at > 0 { self.shares.push(at as f64 / BLOCK as f64) }
        }
        let k = self.shares.len();
        if k == 0 { return false }
        self.shares.sort_unstable_by(f64::total_cmp);
        let middle = self.shares[k / 2];
        let mean = self.shares.iter().sum::<f64>() / k as f64;
        let spread = (self.shares.iter().map(|s| (s - mean).powi(2)).sum::<f64>() / k as f64).sqrt() / mean;
        // how much of the half waves that reach the ceiling lies at it
        self.shares.clear();
        let mut i = 0;
        while i < n {
            let (from, sign) = (i, self.level[i] >= 0.0);
            let mut at = 0;
            while i < n && (self.level[i] >= 0.0) == sign {
                at += (self.level[i].abs() >= c.level - c.width) as usize;
                i += 1;
            }
            if at > 0 && self.shares.len() < self.shares.capacity() { self.shares.push(at as f64 / (i - from) as f64) }
        }
        self.shares.sort_unstable_by(f64::total_cmp);
        self.shape = (middle, spread, self.shares[self.shares.len() / 2]);
        self.barely = middle < 0.65 && spread > 0.25 && self.shape.2 <= 0.6;
        middle > 0.5 || (middle > 0.22 && spread < 0.25 && k > 4) || self.shape.2 > 0.6
    }

    /// Whether value `v`, `part` of a sample after sample `i` of the window last given to [`find`](Finder::find), was cut at `c`.
    pub fn is_cut(&self, v: f64, i: usize, part: f64, c: &Ceiling) -> bool {
        let next = (i + 1).min(self.low.len() - 1);
        let low = |k: usize| self.low[i][k] + part * (self.low[next][k] - self.low[i][k]);
        let v = v + (0..N).map(|k| if c.filter[k] == 0.0 { 0.0 } else { c.filter[k] * low(k) }).sum::<f64>();
        v.abs() >= c.least(v) && (c.side == 0 || v * c.side as f64 > 0.0)
    }
}
