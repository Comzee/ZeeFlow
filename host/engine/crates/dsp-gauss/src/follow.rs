// SPDX-License-Identifier: MIT
//! `bell-clean-follow`: a Gaussian upsampler whose cut follows, while the music plays, what the recording's converter left
//! behind.
//!
//! It listens to the long-term spectrum near the top of the source's band and asks one question there.
//! * Sources below 50 kHz: how much of what lies above Nyquist did the converter fold back? The filter rests where even
//!   a leaky converter's folded tones are 40 dB below the music. It opens when the spectrum shows that less was folded, and
//!   stays at rest when noise rises towards the top of the band.
//! * Higher rates: where does the spectrum, which falls in music, start to rise? That is the converter's shaped noise.
//!   The cut moves down to it, but 20 kHz always stays untouched.
//!
//! At every moment it is a linear-phase filter with one fixed delay. The cut moves slowly and never jumps.
//! The argument is in docs/dsp/gauss-notes.md, "What adaptive can mean".

use crate::family::{BASE_BELOW, CLEAN, linear, split};
use crate::gaussian::{Bell, HALF_LENGTH, NYQUIST};
use crate::polyphase::{BLOCK, Clock, Polyphase, Table, dot, finite};
use dsp_api::Resampler;
use dsp_fir_tools::exact::ratio;
use realfft::{RealFftPlanner, RealToComplex, num_complex::Complex};
use std::f64::consts::PI;
use std::sync::Arc;

/// Distance between neighbouring filters, in millionths of Nyquist: less than one edge width, so that a blend of two is again a
/// smooth edge.
// SOURCE: own | design/06_adaptive.py, "Between two filters"
const BASE_STEP: u32 = 10_000;
const HIRES_STEP: u32 = 25_000; // at most
/// Highest cut below 50 kHz. 118 dB down at Nyquist, it keeps 44.1 kHz sources flat to 19.8 kHz.
// SOURCE: own | the cut of bell-long, rounded
const BASE_TOP: u32 = 930_000;

/// One filter per place the cut can take, from low to high.
fn shapes(source: u32, output: u32) -> Vec<Bell> {
    let rest = CLEAN.bell(source, output);
    if source < BASE_BELOW {
        // All of them are down at Nyquist as far as `bell-clean`, the first of them.
        // SOURCE: own | docs/dsp/gauss.md "How it works": the level at Nyquist depends on (1 - cut) * sigma alone
        let steeper = |cut| (NYQUIST - rest.cut) as f64 / (NYQUIST - cut) as f64;
        return (rest.cut..=BASE_TOP).step_by(BASE_STEP as usize).map(|cut| Bell { cut, sigma: rest.sigma * steeper(cut) }).collect();
    }
    // From the lowest cut that leaves 20 kHz within 0.1 dB up to rest, in even steps.
    // SOURCE: common | normal distribution: Phi(2.276) is -0.1 dB
    let lowest = ((40_000.0 / source as f64 + 2.276 * rest.width()) * NYQUIST as f64) as u32;
    let room = rest.cut.saturating_sub(lowest);
    let steps = room.div_ceil(HIRES_STEP);
    (0..=steps).map(|i| Bell { cut: rest.cut - room * (steps - i) / steps.max(1), ..rest }).collect()
}

/// What the tables will be, before any is made.
struct Plan {
    shapes: Vec<Bell>,
    /// The rate behind the moving filter, and the short filter from there to the output rate.
    mid: u32,
    tail: Option<Bell>,
    up: u32,
    down: u32,
    half: usize,
}

fn plan(source: u32, output: u32) -> Option<Plan> {
    if !CLEAN.offers(source, output) {
        return None;
    }
    let shapes = shapes(source, output);
    let widest = shapes.iter().copied().max_by(|a, b| a.sigma.total_cmp(&b.sigma))?;
    let top = shapes.last()?;
    let (mid, tail) = match split(top, 2.0 * HALF_LENGTH * widest.sigma, source, output) {
        Some((mid, tail)) => (mid, Some(tail)),
        None => (output, None),
    };
    let (up, down) = ratio(source, mid)?;
    let half = widest.half_taps(up);
    // SOURCE: own | a limit on memory (512 MB); the usual rates need 53 MB at most, docs/dsp/gauss-notes.md "Speed"
    ((2 * half + 1) * shapes.len() <= 1 << 26).then_some(Plan { shapes, mid, tail, up, down, half })
}

struct Lane {
    clock: Clock,
    tail: Option<Polyphase>,
    between: Vec<f64>,
}

/// All channels of a recording together, so that they always share one filter and the stereo image stays put.
pub struct Follow {
    shapes: Vec<Bell>,
    tables: Vec<Table>,
    lanes: Vec<Lane>,
    listener: Listener,
    /// The cut's place: `glide` ticks from one filter to the next. It moves one tick per source sample.
    place: usize,
    goal: usize,
    rest: usize,
    glide: usize,
    delay: f64,
}

impl Follow {
    /// Whether [`Follow::new`] has an answer, without making any table.
    pub fn offers(source: u32, output: u32) -> bool {
        plan(source, output).is_some()
    }

    /// None if the output rate is below the source rate or the tables would be out of proportion.
    pub fn new(source: u32, output: u32, channels: usize) -> Option<Follow> {
        let Plan { shapes, mid, tail, up, down, half } = plan(source, output)?;
        let tables = shapes.iter().map(|s| Table::new(&s.taps(up, half, up as f64), up as usize)).collect();
        let tail = match tail {
            Some(bell) => Some(linear("bell-tail", &bell, mid, output)?),
            None => None,
        };
        let lanes = (0..channels)
            .map(|_| {
                let clock = Clock::new(up as usize, down as usize, 2 * half + 1);
                let between = Vec::with_capacity(clock.max_output(BLOCK).max(clock.most_owed()));
                Lane { clock, tail: tail.as_ref().map(Polyphase::new), between }
            })
            .collect();
        // Half a second from one filter to the next.
        // SOURCE: own | design/06_adaptive.py, "The glide"
        let glide = (source / 2).max(1) as usize;
        let rest = if source < BASE_BELOW { 0 } else { shapes.len() - 1 };
        let delay = half as f64 / down as f64;
        Some(Follow {
            listener: Listener::new(source, channels),
            place: rest * glide,
            goal: rest,
            rest,
            glide,
            delay: tail.map_or(delay, |t| delay * (output as f64 / mid as f64) + t.centre / t.down as f64),
            shapes,
            tables,
            lanes,
        })
    }

    /// Where the filter cuts now (-6 dB), in Nyquists of the source.
    pub fn cut(&self) -> f64 {
        let (k, share) = (self.place / self.glide, (self.place % self.glide) as f64 / self.glide as f64);
        let next = self.shapes[(k + 1).min(self.shapes.len() - 1)].cut_nyquists();
        self.shapes[k].cut_nyquists() * (1.0 - share) + next * share
    }

    /// One slice and one output per channel. All slices should have the same length; the shortest counts.
    pub fn process(&mut self, input: &[&[f64]], output: &mut [Vec<f64>]) {
        let length = input.iter().map(|c| c.len()).min().unwrap_or(0);
        let mut at = 0;
        while at < length {
            let count = (length - at).min(BLOCK).min(self.listener.room());
            for ((lane, x), y) in self.lanes.iter_mut().zip(input).zip(output.iter_mut()) {
                let (place, goal, glide, tables) = (self.place, self.goal * self.glide, self.glide, &self.tables);
                let sum = |phase: usize, window: &[f64], index: usize| {
                    let now = step(place, goal, index + 1);
                    let (k, share) = (now / glide, (now % glide) as f64 / glide as f64);
                    let low = dot(tables[k].row(phase), window);
                    if share == 0.0 { low } else { low + share * (dot(tables[k + 1].row(phase), window) - low) }
                };
                let x = &x[at..at + count];
                match &mut lane.tail {
                    None => lane.clock.run(x, y, sum),
                    Some(tail) => {
                        lane.between.clear();
                        lane.clock.run(x, &mut lane.between, sum);
                        tail.process(&lane.between, y);
                    }
                }
            }
            self.place = step(self.place, self.goal * self.glide, count);
            if let Some(cut) = self.listener.hear(input, at, count) {
                self.aim(cut);
            }
            at += count;
        }
    }

    /// Turns the wanted cut into the nearest filter, with some reluctance to change.
    // SOURCE: own | design/09_listener.py (d): the wanted cut wanders by less than this 3/4 step
    fn aim(&mut self, cut: f64) {
        let first = self.shapes[0].cut_nyquists();
        let step = self.shapes.get(1).map_or(1.0, |s| s.cut_nyquists() - first);
        let wanted = ((cut - first) / step).clamp(0.0, (self.shapes.len() - 1) as f64);
        if (wanted - self.goal as f64).abs() > 0.75 {
            self.goal = wanted.round() as usize;
        }
    }

    pub fn flush(&mut self, output: &mut [Vec<f64>]) {
        // The cut stays where it is while the tail runs out.
        let (k, share) = (self.place / self.glide, (self.place % self.glide) as f64 / self.glide as f64);
        for (lane, y) in self.lanes.iter_mut().zip(output) {
            let tables = &self.tables;
            let sum = |phase: usize, window: &[f64], _: usize| {
                let low = dot(tables[k].row(phase), window);
                if share == 0.0 { low } else { low + share * (dot(tables[k + 1].row(phase), window) - low) }
            };
            match &mut lane.tail {
                None => lane.clock.finish(y, sum),
                Some(tail) => {
                    lane.between.clear();
                    lane.clock.finish(&mut lane.between, sum);
                    tail.process(&lane.between, y);
                    tail.flush(y);
                }
            }
        }
        self.reset();
    }

    pub fn reset(&mut self) {
        for lane in &mut self.lanes {
            lane.clock.reset();
            lane.tail.iter_mut().for_each(|t| t.reset());
        }
        self.listener.reset();
        self.goal = self.rest;
        self.place = self.rest * self.glide;
    }

    /// The most a call with `input` samples per channel can add to each output.
    pub fn max_output(&self, input: usize) -> usize {
        self.lanes.first().map_or(0, |lane| {
            let first = lane.clock.max_output(input);
            lane.tail.as_ref().map_or(first, |tail| tail.max_output(first))
        })
    }

    /// In output samples; the same wherever the cut is.
    pub fn delay(&self) -> f64 {
        self.delay
    }
}

fn step(place: usize, goal: usize, by: usize) -> usize {
    if place < goal { (place + by).min(goal) } else { place.saturating_sub(by).max(goal) }
}

/// One channel alone, for places that ask for a [`Resampler`].
pub struct FollowMono(pub Follow);

impl Resampler for FollowMono {
    fn process(&mut self, input: &[f64], output: &mut Vec<f64>) {
        self.0.process(&[input], std::slice::from_mut(output));
    }
    fn flush(&mut self, output: &mut Vec<f64>) {
        self.0.flush(std::slice::from_mut(output));
    }
    fn reset(&mut self) {
        self.0.reset();
    }
    fn max_output(&self, input_len: usize) -> usize {
        self.0.max_output(input_len)
    }
    fn delay(&self) -> f64 {
        self.0.delay()
    }
}

/// Samples per spectrum. At 44.1 kHz a line is 2.7 Hz wide, fine enough to see a notch of 9 Hz at Nyquist.
// SOURCE: own | design/09_listener.py (b)
const SIZE: usize = 16384;
/// How long the spectrum remembers.
// SOURCE: own | design/09_listener.py (d): 1 to 30 s are equally steady there; ten, so that no single passage decides
const MEMORY_SECONDS: f64 = 10.0;
/// No decision before this many spectra.
// SOURCE: own | design/09_listener.py (c)
const FIRST: u32 = 8;
/// Louder input than this counts as this much, so that one broken sample cannot rule the average.
// SOURCE: own | design/09_listener.py (e)
const CEILING: f64 = 2.0;

/// How strongly a tone just above Nyquist lands below it, for a leaky but common kind of converter: dB at distances of
/// 0, 0.02, ... 0.16 Nyquists.
// SOURCE: own | design/04_converter_leak.py, an equiripple model of the datasheet numbers of AKM AK5552-AK5578 (sharp roll-off): 0.46 fs, 0.5813 fs, 85 dB, docs/research/dsp/12-decimation-adc-src-quality-mqa/adc-and-decimation-chains.md section 3
const LEAK: [f64; 9] = [-3.8, -6.3, -9.8, -14.4, -20.3, -27.9, -38.0, -52.2, -79.4];
/// Folded tones may be this strong against the music.
// SOURCE: own | one per cent, a choice; docs/dsp/gauss-notes.md "What adaptive can mean"
const FOLD_LIMIT: f64 = -40.0;
/// A converter that folds nothing leaves its last few hertz below Nyquist empty: at least this far under the trend.
// SOURCE: research | the notch as evidence: docs/research/dsp/12-decimation-adc-src-quality-mqa/spectral-forensics.md section 5.1
// SOURCE: own | the limit: design/09_listener.py (b); where few notes sound, gaps of 20 dB occur without a notch
const NOTCH: f64 = 30.0;
/// The spectrum rises when it stands this far (6 dB) above its lowest level so far.
// SOURCE: own | design/09_listener.py (f): music alone never rose, noise humps rose by 37 dB and more
const RISE: f64 = 4.0;

struct Listener {
    source: u32,
    base: bool,
    /// 20 kHz in Nyquists.
    audible: f64,
    fft: Arc<dyn RealToComplex<f64>>,
    window: Vec<f64>,
    heard: Vec<Vec<f64>>,
    filled: usize,
    work: Vec<f64>,
    lines: Vec<Complex<f64>>,
    scratch: Vec<Complex<f64>>,
    frame: Vec<f64>,
    power: Vec<f64>,
    frames: u32,
    slowest: f64,
}

impl Listener {
    fn new(source: u32, channels: usize) -> Listener {
        let fft = RealFftPlanner::new().plan_fft_forward(SIZE);
        // SOURCE: common | four-term Blackman-Harris window, side lobes -92 dB (Harris 1978)
        let window = (0..SIZE)
            .map(|n| {
                let a = 2.0 * PI * n as f64 / SIZE as f64;
                0.35875 - 0.48829 * a.cos() + 0.14128 * (2.0 * a).cos() - 0.01168 * (3.0 * a).cos()
            })
            .collect();
        Listener {
            source,
            base: source < BASE_BELOW,
            audible: 40_000.0 / source as f64,
            window,
            heard: vec![vec![0.0; SIZE]; channels],
            filled: 0,
            work: vec![0.0; SIZE],
            lines: fft.make_output_vec(),
            scratch: fft.make_scratch_vec(),
            frame: vec![0.0; SIZE / 2 + 1],
            power: vec![0.0; SIZE / 2 + 1],
            frames: 0,
            slowest: (SIZE / 2) as f64 / (MEMORY_SECONDS * source as f64),
            fft,
        }
    }

    fn reset(&mut self) {
        (self.filled, self.frames) = (0, 0);
        self.power.fill(0.0);
    }

    /// Samples until the next spectrum is due.
    fn room(&self) -> usize {
        SIZE - self.filled
    }

    /// Stores `count` samples of every channel from `at` on. When a spectrum is due, returns the cut it asks for.
    fn hear(&mut self, input: &[&[f64]], at: usize, count: usize) -> Option<f64> {
        for (store, x) in self.heard.iter_mut().zip(input) {
            for (slot, &x) in store[self.filled..].iter_mut().zip(&x[at..at + count]) {
                *slot = finite(x).clamp(-CEILING, CEILING);
            }
        }
        self.filled += count;
        if self.filled < SIZE {
            return None;
        }
        self.filled = SIZE / 2;
        self.frame.fill(0.0);
        for store in &mut self.heard {
            for ((w, x), g) in self.work.iter_mut().zip(store.iter()).zip(&self.window) {
                *w = x * g;
            }
            store.copy_within(SIZE / 2.., 0);
            // The lengths are right by construction, the only thing that can fail here.
            let _ = self.fft.process_with_scratch(&mut self.work, &mut self.lines, &mut self.scratch);
            for (p, c) in self.frame.iter_mut().zip(&self.lines) {
                *p += c.norm_sqr();
            }
        }
        // SOURCE: common | Welch's averaged spectrum, plain mean at first and then with a fixed memory
        self.frames = self.frames.saturating_add(1);
        let share = self.slowest.max(1.0 / self.frames as f64);
        for (p, f) in self.power.iter_mut().zip(&self.frame) {
            *p += share * (f - *p);
        }
        if self.frames < FIRST || self.mean(0.5, 1.0) < 1e-24 {
            return None; // too early, or silence (below 24 bits by far): stay
        }
        // SOURCE: own | the start for CDs, 16.5 kHz: design/09_listener.py (g)
        let noise = self.rise(if self.base { 0.75 } else { self.audible });
        Some(match noise {
            Some(cut) if !self.base => cut,
            None if self.base => self.fold_cut(),
            _ => CLEAN.bell(self.source, self.source).cut_nyquists(),
        })
    }

    /// Mean power between two frequencies in Nyquists.
    fn mean(&self, from: f64, to: f64) -> f64 {
        let last = SIZE / 2;
        let (a, b) = ((from * last as f64) as usize, ((to * last as f64) as usize).min(last + 1));
        self.power[a..b.max(a + 1)].iter().sum::<f64>() / (b.max(a + 1) - a) as f64
    }

    /// Median power between two frequencies in Nyquists: the level of noise, whatever tones stand in it.
    fn median(&mut self, from: f64, to: f64) -> f64 {
        let last = (SIZE / 2) as f64;
        let lines = &self.power[(from * last) as usize..(to * last) as usize];
        let sorted = &mut self.work[..lines.len()];
        sorted.copy_from_slice(lines);
        *sorted.select_nth_unstable_by(lines.len() / 2, f64::total_cmp).1
    }

    /// Where folded tones are `FOLD_LIMIT` below the music, given the slope of the music.
    fn fold_cut(&mut self) -> f64 {
        // The slope, in dB per Nyquist, from 0.55 to 0.85 Nyquist, where no converter has begun to fall.
        // SOURCE: common | straight line by least squares
        const BANDS: usize = 12;
        let (mut top, mut bottom) = (0.0, 0.0);
        for i in 0..BANDS {
            let from = 0.55 + 0.025 * i as f64;
            let x = (i as f64 - (BANDS - 1) as f64 / 2.0) * 0.025;
            top += x * decibels(self.mean(from, from + 0.025));
            bottom += x * x;
        }
        let slope = (top / bottom).min(0.0);
        // The level just before the notch, 21.0 to 21.8 kHz at 44.1, continued to Nyquist. The median, because the mean
        // follows single notes.
        // SOURCE: research | the band: spectral-forensics.md section 5.1. SOURCE: own | the median: design/09_listener.py (b)
        let trend = decibels(self.median(0.952, 0.989)) + slope * (1.0 - 0.9705);
        if trend - decibels(self.power[SIZE / 2 - 2..].iter().sum::<f64>() / 3.0) > NOTCH {
            return BASE_TOP as f64 / NYQUIST as f64; // nothing was folded
        }
        // A tone at 1 + d lands at 1 - d. Music there differs by 2 d times the slope.
        let mut d = 0.0;
        while d < 0.159 {
            let i = (d / 0.02) as usize;
            let leak = LEAK[i] + (d / 0.02 - i as f64) * (LEAK[i + 1] - LEAK[i]);
            if leak + 2.0 * d * slope <= FOLD_LIMIT {
                break;
            }
            d += 0.001;
        }
        1.0 - d
    }

    /// Where the spectrum above `from` stops falling, if it rises again.
    fn rise(&mut self, mut from: f64) -> Option<f64> {
        // SOURCE: own | bands of 0.6 kHz at 48, 1.2 kHz at 96: hundreds of lines each, so the average hardly ripples; design/09_listener.py (f)
        const WIDTH: f64 = 0.025;
        let (mut lowest, mut place) = (f64::MAX, from);
        while from + WIDTH <= 1.0 {
            let level = self.median(from, from + WIDTH);
            if level < lowest {
                (lowest, place) = (level, from + WIDTH / 2.0);
            } else if level > RISE * lowest {
                return Some(place);
            }
            from += WIDTH;
        }
        None
    }
}

fn decibels(power: f64) -> f64 {
    10.0 * power.max(1e-300).log10()
}
