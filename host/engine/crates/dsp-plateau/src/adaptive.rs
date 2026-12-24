// SPDX-License-Identifier: MIT
//! A filter that hears whether the top of the band needs cleaning.
//!
//! Two linear-phase filters of equal length run on the same samples. `clean` falls early and is silent by the source's
//! Nyquist frequency: it removes what the recording's converter folded into the top of the band, and the ringing it left
//! there. `open` is flat to 19.9 kHz from 44.1 kHz sources. A listener on the source compares the top tenth of the band with
//! the band below it. A spectrum that runs level into Nyquist must have gone on above it, and that part was folded: clean.
//! One that has died away before Nyquist has nothing folded worth removing, and there the clean filter would only take
//! treble away: open, if there is sound lower down too. Treble on its own says nothing about the slope of a recording: clean. The output is `clean + g (open - clean)`; the two never differ in delay, and nothing below the clean
//! filter's fall changes. The channels of a recording always share one opening, the lowest that any of them asks for.
// SOURCE: own | docs/dsp/plateau.md, "The filters that listen"; the figures behind the constants: design/adaptive.py
// SOURCE: own | fading between two filters of equal phase disturbs only the band where they differ:
// docs/research/dsp/13-frontier-optimal-reconstruction/adaptive-and-time-varying-reconstruction.md sections 2 and 3

use crate::Shape;
use dsp_api::{Fir, Resampler};
use dsp_fir_tools::exact::exp_neg;
use dsp_fir_tools::wide::{sin_pi, sinc};
use dsp_fir_tools::window::Window;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering::{Acquire, Relaxed, Release}};
use std::sync::{Arc, OnceLock};

/// The open filter reaches its full depth at this share of the source's Nyquist frequency, so that content up to 0.92 of it
/// leaves no image.
const OPEN_STOP: f64 = 1.08;

/// The open partner of a clean shape.
pub fn open(clean: Shape) -> Shape {
    let reach = clean.window().reach();
    Shape { cut: OPEN_STOP - reach / clean.length as f64, ..clean }
}

/// Length of the two band-pass probes in source samples, and their bands as shares of the source's Nyquist frequency.
const PROBE: usize = 65;
const REFERENCE_BAND: (f64, f64) = (0.74, 0.86);
const TOP_BAND: (f64, f64) = (0.90, 1.0);
/// Beta 12 keeps loud bass 118 dB out of the probes.
const PROBE_BETA: f64 = 12.0;
/// Power per hertz in the top band against the reference band: fully open at or below the first, fully clean at or above the
/// second.
const OPEN_BELOW: f64 = 0.01;
const CLEAN_ABOVE: f64 = 0.1;
/// Below this power in the reference band (-140 dBFS, under the hiss of a 20-bit file) there is no treble to save: clean.
const QUIET: f64 = 1e-14;
/// Time in which a level that has stopped is forgotten, by a factor e in power. It bridges the gaps between the pulses of a
/// low note.
const HOLD_SECONDS: f64 = 0.02;
/// A sample beyond this (240 dB over full scale), or one that is no number, counts as silence.
const ABSURD: f64 = 1e12;

/// Decides from the source, sample by sample, how far to open: 0 clean, 1 open.
struct Listener {
    reference: [f64; PROBE],
    top: [f64; PROBE],
    /// The last samples, twice, so that they can be read in one piece.
    recent: [f64; 2 * PROBE],
    next: usize,
    keep: f64,
    levels: (f64, f64),
    body: (f64, f64),
    raw: Vec<f64>,
    lowest: Vec<f64>,
    ramp: Vec<f64>,
    at: usize,
}

impl Listener {
    fn new(source_hz: u32, length: usize) -> Self {
        let window = Window::kaiser(PROBE_BETA);
        let probe = |(low, high): (f64, f64)| -> [f64; PROBE] {
            let taps: [f64; PROBE] = std::array::from_fn(|k| {
                let t = k as f64 - (PROBE / 2) as f64;
                (high * sinc(high * t) - low * sinc(low * t)) * window.at(2.0 * t / (PROBE + 1) as f64)
            });
            let size = taps.iter().map(|h| h * h).sum::<f64>().sqrt();
            taps.map(|h| h / size)
        };
        // A fade lasts an eighth of the filter's length: with half a probe before it, it ends before the filter's middle
        // reaches the event.
        let fade = length / 8;
        let ramp: Vec<f64> = (0..fade).map(|k| sin_pi((k as f64 + 0.5) / fade as f64).powi(2)).collect();
        let total: f64 = ramp.iter().sum();
        Listener {
            reference: probe(REFERENCE_BAND),
            top: probe(TOP_BAND),
            recent: [0.0; 2 * PROBE],
            next: 0,
            keep: exp_neg(1.0 / (HOLD_SECONDS * source_hz as f64)),
            levels: (0.0, 0.0),
            body: (0.0, 0.0),
            raw: vec![0.0; fade],
            lowest: vec![0.0; fade],
            ramp: ramp.iter().map(|w| w / total).collect(),
            at: 0,
        }
    }

    fn hear(&mut self, x: f64) -> f64 {
        // SOURCE: own | match dsp-convolver's accepted input range, including the boundary
        let x = if (1e-100..=ABSURD).contains(&x.abs()) { x } else { 0.0 };
        self.recent[self.next] = x;
        self.recent[self.next + PROBE] = x;
        self.next = (self.next + 1) % PROBE;
        let recent = &self.recent[self.next..self.next + PROBE];
        let follow = |level: f64, x: f64| {
            let held = (level * self.keep).max(x * x);
            if held < 1e-30 { 0.0 } else { held }
        };
        let read = |probe: &[f64; PROBE]| probe.iter().zip(recent).map(|(p, x)| p * x).sum();
        self.levels = (follow(self.levels.0, read(&self.reference)), follow(self.levels.1, read(&self.top)));
        // SOURCE: common | six cascaded two-point averages, magnitude cos^6(omega/2), centred on the probes
        let m = PROBE / 2;
        let pair = |k| recent[m - k] + recent[m + k];
        let low = (pair(3) + 6.0 * pair(2) + 15.0 * pair(1) + 20.0 * recent[m]) / 64.0;
        self.body = (follow(self.body.0, low), follow(self.body.1, recent[m]));
        let (reference, top) = self.levels;
        let (bass, full) = self.body;
        // SOURCE: own | docs/dsp/plateau-notes.md "Isolated treble", require evidence below the edge as well
        let raw = if reference > QUIET && full > 0.0 && bass > 0.01 * full {
            let support = ((bass / full - 0.01) / 0.03).min(1.0);
            support * ((CLEAN_ABOVE * reference - top) / ((CLEAN_ABOVE - OPEN_BELOW) * reference)).clamp(0.0, 1.0)
        } else {
            0.0
        };
        // The lowest value over the fade time, then a smooth mean over the same time: the gain reaches 0 without a step.
        // SOURCE: common | look-ahead gain smoothing of peak limiters
        self.raw[self.at] = raw;
        self.lowest[self.at] = self.raw.iter().copied().fold(1.0, f64::min);
        self.at = (self.at + 1) % self.raw.len();
        let (newer, older) = self.lowest.split_at(self.at);
        older.iter().chain(newer).zip(&self.ramp).map(|(g, w)| g * w).sum()
    }

    fn reset(&mut self) {
        self.recent.fill(0.0);
        self.levels = (0.0, 0.0);
        self.body = (0.0, 0.0);
        self.raw.fill(0.0);
        self.lowest.fill(0.0);
        (self.next, self.at) = (0, 0);
    }
}

/// What one channel's listener has said. Only that channel writes. In a linked call the others read what it said of the call
/// before, never of the one it may still be hearing.
// SOURCE: own | docs/dsp/plateau-notes.md "Left and right together"
pub(crate) struct Said {
    heard: AtomicU64,
    /// Rings of openings; `ring` is the one in use. Ring k has room for calls of `block << k` samples. The first is made at the
    /// start, another when a longer call comes. An outgrown one stays, because another channel may still be reading it.
    rings: [OnceLock<Box<[AtomicU64]>>; usize::BITS as usize],
    ring: AtomicUsize,
    block: usize,
}

pub(crate) type Panel = Arc<Vec<Said>>;

/// The longest linked call that needs no new memory, in source samples. Longer ones work too, and mono needs none for any.
// SOURCE: own | docs/dsp/plateau-notes.md "Left and right together"
pub const LINKED_BLOCK: usize = 131_072;
/// The most source samples a convolver holds back.
const WAITING: usize = 1 << 16;
// SOURCE: own | docs/dsp/plateau-notes.md "Moving gain", the cubic also uses three previous decisions
const HISTORY: usize = WAITING + 3;

/// Openings kept for calls of up to `block` samples: this call, the one before, and what the convolver and the cubic look back.
fn ring_length(block: usize) -> Option<usize> {
    let len = block.checked_mul(2)?.checked_add(HISTORY)?;
    (len <= isize::MAX as usize / size_of::<AtomicU64>()).then_some(len)
}

fn ring(len: usize) -> Box<[AtomicU64]> {
    (0..len).map(|_| AtomicU64::new(0)).collect()
}

impl Said {
    /// Where opening n is: at n modulo the length.
    fn openings(&self) -> &[AtomicU64] {
        self.rings[self.ring.load(Acquire)].get().expect("a ring is made before it is used")
    }

    /// Makes room for a call of `call` samples: none is lost that another channel may still ask for.
    fn make_room(&self, call: usize) {
        let old = self.ring.load(Relaxed);
        let Some(new) = (old..self.rings.len()).find(|&k| self.block << k >> k == self.block && self.block << k >= call) else { return };
        if new == old {
            return;
        }
        let (from, heard) = (self.openings(), self.heard.load(Relaxed));
        let to = self.rings[new].get_or_init(|| ring(ring_length(self.block << new).expect("a call in memory has a ring that fits")));
        for n in heard.saturating_sub(from.len() as u64)..heard {
            to[slot(n, to)].store(from[slot(n, from)].load(Relaxed), Relaxed);
        }
        self.ring.store(new, Release);
    }
}

fn slot(n: u64, ring: &[AtomicU64]) -> usize {
    // SOURCE: common | reduce before narrowing so 32-bit indices survive long runs
    (n % ring.len() as u64) as usize
}

pub(crate) fn panel(channels: usize, block: usize) -> Option<Panel> {
    let block = if channels == 1 { PIECE } else { block.max(1) };
    let len = ring_length(block)?;
    let said = || Said {
        heard: AtomicU64::new(0),
        rings: std::array::from_fn(|k| if k == 0 { OnceLock::from(ring(len)) } else { OnceLock::new() }),
        ring: AtomicUsize::new(0),
        block,
    };
    Some(Arc::new((0..channels).map(|_| said()).collect()))
}

/// Links the channels: `chain` runs, for one channel each, a [`Fade`] and whatever stages come behind it.
pub(crate) fn listen(source_hz: u32, fir: &Fir, panel: &Panel, chain: Vec<Box<dyn Resampler>>) -> Vec<Box<dyn Resampler>> {
    let make = |(channel, inner): (usize, Box<dyn Resampler>)| {
        let listener = Listener::new(source_hz, fir.taps.len() / fir.up as usize);
        let held = Vec::with_capacity(if panel.len() > 1 { panel[channel].block } else { 0 });
        Box::new(Listening { listener, panel: panel.clone(), channel, fresh: true, held, inner }) as Box<dyn Resampler>
    };
    chain.into_iter().enumerate().map(make).collect()
}

/// One channel. It hears a call's music at once and filters it at the next call: by then the other channels, which may run
/// at the same time on other processors, have heard theirs. So the result depends neither on who is faster nor on the length of
/// the calls, and all channels give the same number of samples per call. A channel on its own waits for nobody.
struct Listening {
    listener: Listener,
    panel: Panel,
    channel: usize,
    /// Nothing heard since the last reset.
    fresh: bool,
    held: Vec<f64>,
    inner: Box<dyn Resampler>,
}

impl Listening {
    // SOURCE: own | docs/dsp/plateau-notes.md "Left and right together"
    fn hear(&mut self, input: &[f64]) {
        let said = &self.panel[self.channel];
        said.make_room(input.len());
        let (openings, first) = (said.openings(), said.heard.load(Relaxed));
        for (n, &x) in (first..).zip(input) {
            openings[slot(n, openings)].store(self.listener.hear(x).to_bits(), Relaxed);
        }
        said.heard.store(first + input.len() as u64, Release);
    }
}

impl Resampler for Listening {
    fn process(&mut self, input: &[f64], output: &mut Vec<f64>) {
        if input.is_empty() {
            return;
        }
        // Leave the previous run visible until every channel has flushed.
        if std::mem::take(&mut self.fresh) {
            self.panel[self.channel].heard.store(0, Relaxed);
        }
        if self.panel.len() == 1 {
            for piece in input.chunks(PIECE) {
                self.hear(piece);
                self.inner.process(piece, output);
            }
            return;
        }
        self.inner.process(&self.held, output);
        self.held.clear();
        self.hear(input);
        self.held.extend_from_slice(input);
    }

    fn flush(&mut self, output: &mut Vec<f64>) {
        self.inner.process(&self.held, output);
        self.inner.flush(output);
        self.reset();
    }

    fn reset(&mut self) {
        self.inner.reset();
        self.listener.reset();
        self.held.clear();
        self.fresh = true;
    }

    fn max_output(&self, input_len: usize) -> usize {
        self.inner.max_output(input_len.max(self.held.len()))
    }

    fn delay(&self) -> f64 {
        self.inner.delay()
    }
}

/// Input samples handled at a time, which bounds the buffers.
const PIECE: usize = 4096;

/// The clean and the open filter of one channel, both run by the engine's convolver, and the fade between them.
pub(crate) struct Fade {
    clean: Box<dyn Resampler>,
    open: Box<dyn Resampler>,
    panel: Panel,
    /// Table steps since the start: output m stands at m * down + lead, source sample n at n * up.
    step: u64,
    lead: u64,
    up: u64,
    down: u64,
    weights: Vec<[f64; 4]>,
    from_clean: Vec<f64>,
    from_open: Vec<f64>,
    /// The opening for each source sample that the present outputs need.
    openings: Vec<f64>,
}

impl Fade {
    /// `clean` and `open` run two filters of the same length and rates, of which `fir` is one.
    pub fn new(fir: &Fir, clean: Box<dyn Resampler>, open: Box<dyn Resampler>, panel: &Panel) -> Self {
        let room = clean.max_output(PIECE + fir.taps.len() / fir.up as usize);
        // An output is made from the source samples up to half a filter length after its own time. The listener's word on the
        // last of them counts. A convolver that leaves the filter's delay in has moved the output by just that.
        let lead = fir.centre - clean.delay() * fir.down as f64;
        // SOURCE: common | uniform cubic B-spline basis. Four nonnegative weights sum to one.
        // SOURCE: own | docs/dsp/plateau-notes.md "Moving gain", two samples of extra smoothing delay
        let weights = (0..fir.up).map(|n| {
            let t = n as f64 / fir.up as f64;
            let u = 1.0 - t;
            [
                u * u * u / 6.0,
                (4.0 - 6.0 * t * t + 3.0 * t * t * t) / 6.0,
                (4.0 - 6.0 * u * u + 3.0 * u * u * u) / 6.0,
                t * t * t / 6.0,
            ]
        }).collect();
        Fade {
            weights,
            panel: panel.clone(),
            step: 0,
            lead: lead.max(0.0).round() as u64,
            up: fir.up as u64,
            down: fir.down as u64,
            from_clean: Vec::with_capacity(room),
            from_open: Vec::with_capacity(room),
            openings: Vec::with_capacity(HISTORY + PIECE),
            clean,
            open,
        }
    }

    /// The lowest opening of all channels, from source sample `first` to `last`.
    fn agree(&mut self, first: u64, last: u64) {
        // SOURCE: own | docs/dsp/plateau-notes.md "Left and right together"
        self.openings.clear();
        self.openings.resize((last - first + 1) as usize, 1.0);
        for said in self.panel.iter() {
            let end = said.heard.load(Acquire);
            if end == 0 {
                self.openings.fill(0.0); // a channel that has heard nothing asks for the clean filter
                continue;
            }
            let openings = said.openings();
            for (n, g) in (first..).zip(&mut self.openings) {
                // Behind the end of the music the filter stays as it is.
                *g = g.min(f64::from_bits(openings[slot(n.min(end - 1), openings)].load(Relaxed)));
            }
        }
    }

    fn fade(&mut self, output: &mut Vec<f64>) {
        debug_assert_eq!(self.from_clean.len(), self.from_open.len());
        let count = self.from_clean.len() as u64;
        if count == 0 {
            return;
        }
        let first = ((self.step + self.lead) / self.up).saturating_sub(3);
        self.agree(first, (self.step + (count - 1) * self.down + self.lead) / self.up);
        for (clean, open) in self.from_clean.drain(..).zip(self.from_open.drain(..)) {
            let instant = self.step + self.lead;
            let i = (instant / self.up - first) as usize;
            let g = if i < 3 {
                0.0 // the initial fade is closed
            } else {
                let w = self.weights[(instant % self.up) as usize];
                let a = &self.openings[i - 3..=i];
                a[0] * w[0] + a[1] * w[1] + a[2] * w[2] + a[3] * w[3]
            };
            self.step += self.down;
            output.push(if g > 0.0 { clean + g * (open - clean) } else { clean });
        }
    }
}

impl Resampler for Fade {
    fn process(&mut self, input: &[f64], output: &mut Vec<f64>) {
        for piece in input.chunks(PIECE) {
            self.clean.process(piece, &mut self.from_clean);
            self.open.process(piece, &mut self.from_open);
            self.fade(output);
        }
    }

    fn flush(&mut self, output: &mut Vec<f64>) {
        self.clean.flush(&mut self.from_clean);
        self.open.flush(&mut self.from_open);
        self.fade(output);
        self.reset();
    }

    fn reset(&mut self) {
        self.clean.reset();
        self.open.reset();
        self.step = 0;
    }

    fn max_output(&self, input_len: usize) -> usize {
        self.clean.max_output(input_len)
    }

    fn delay(&self) -> f64 {
        self.clean.delay()
    }
}
