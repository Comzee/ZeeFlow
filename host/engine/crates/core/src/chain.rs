// SPDX-License-Identifier: MIT
//! The DSP chain of one stream: decoded samples in, the DAC's 32-bit words out.
//!
//! ```text
//! track samples x trim -> source processes -> filter -> [pending] -> volume -> fade -> processes -> quantiser -> words
//!                         (feed)                                 (make)                      -> step to DSD -> modulator -> bits
//! ```
//!
//! The chain is made of two *lanes*, one per channel, and the same work is done on both; the second one can run on a thread
//! of its own. A mono track goes into both. Only a process that needs both channels at once, such as a limiter with one gain for
//! the two, makes the lanes meet, behind their own processes and before the filter or the quantiser.
//!
//! **Delays are taken off.** A filter and a limiter give their first true sample late. The chain drops that many samples at
//! the start and fetches the tail at the end, so a track of N samples makes exactly N x ratio frames, and the first frame of
//! the output is the first of the music.
//!
//! **The front can change while the music runs** ([`Chain::change`]): the filter, for another choice or for a track of another
//! rate, the dither, and the step to DSD. Everything behind it goes on, so the target hears of nothing.
//!
//! **DSD inside FLAC** (DoP, 16 bits of a channel in each frame) becomes PCM at the frames' rate ahead of everything else, or, on its way to DSD, goes
//! through one filter from bits to what the modulator takes. Then the processes ahead of the filter see bits, and those behind it the DSD
//! rate. Untouched, its bits pass from the file to the wire: no volume, no fade, no process, and the pattern of silence where nothing plays.
//!
//! **What was made can be made anew** ([`Chain::keep`]). The chain keeps the last 0.7 s of what the filter gave and of what went into the last step. So a
//! change goes back to a frame that still waits in the ring ([`Chain::leave`], [`Chain::wind`]), makes everything from there on as it is to be now, and
//! crosses over from what lay there before ([`Chain::arrive`]). The crossing is the last thing before the rounding: of two signals that keep to full
//! scale it makes a third that does.
//!
//! **Every frame knows what it is.** The chain keeps a list of what lies in `pending` and in the processes, and hands out
//! each block with its [`Part`]s: this track from this position, or silence and why.
//!
//! **Untouched means untouched.** Without a filter, at 0 dB, untrimmed and with a word length that holds the source's, the
//! quantiser only rounds, and rounding a whole number changes nothing: bit for bit the track, whatever dither is configured.
//! From the first sample on that a process has made into something between two whole numbers, the dither is there.
//!
//! **No number that is none.** A part that gives an infinite value or none at all ends the play, as one that panics does. In a
//! modulator such a value would stay for good and hold the bits at full scale.

use crate::choice::{Dsd, Parts, Wire};
use crate::level::{Loud, Volume};
use crate::line::{Line, Ratio, step};
use crate::ring::Kind;
use dsp_change::{left_of, Ear, Lead};
use dsp_api::registry::{MakeLinkedProcess, MakeProcess, Setup};
use dsp_api::{Kept as Held, Level, LinkedProcess, Loudest, Modulator, Process, Quantiser, Resampler};
use dsp_basic::gain;
use dsp_basic::quantise::{Dither, Reducer};
use std::collections::VecDeque;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::thread::JoinHandle;

pub(crate) const CHANNELS: usize = 2;
/// How long a change of volume takes, and a fade before and after silence.
const VOLUME_RAMP_S: f64 = 0.02;
pub(crate) const FADE_S: f64 = 0.01;
/// How long a filter takes over from another inside a track, and how much is held back for what it rings ahead.
// SOURCE: own | docs/dsp/chain-changes.md "Another filter, another rate": 20 ms leave nothing above -149 dBFS
const EXCHANGE_S: f64 = 0.02;
/// The same for the step to DSD, in frames.
// SOURCE: own | docs/dsp/dsd-oversampling.md, table of the methods: the steps are 31 us late at most, 24 frames at 768 kHz
const STEP_HELD: usize = 128;
// SOURCE: own | measured with loud noise from 44.1 to 88.2 kHz at DSD256: 1 to 8192 frames all leave -147 dBFS or less up to 20 kHz
const STEP_EXCHANGE: usize = 1024;

/// Bits of each channel in a DoP frame.
const DOP_BITS: u32 = 16;

/// What a track brings: frames of this rate, which are PCM or carry DSD (DoP).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Music {
    pub hz: u32,
    pub dop: bool,
}

impl Music {
    pub fn pcm(hz: u32) -> Music {
        Music { hz, dop: false }
    }
    /// The rate of the bits in DoP.
    pub fn bit_hz(self) -> u32 {
        self.hz * DOP_BITS
    }
}

/// The marker of the last of these DoP frames of 24 bits, `None` if one of them is not marked as it should be: 05 and FA by turns, the same in
/// all channels. `last`: the marker before them, if it is known.
// SOURCE: public | DoP open standard 1.1, https://dsd-guide.com/sites/default/files/white-papers/DoP_openStandard_1v1.pdf
pub(crate) fn dop_marker(samples: &[i32], channels: usize, mut last: Option<u8>) -> Option<u8> {
    for frame in samples.chunks_exact(channels) {
        let marker = (frame[0] >> 16) as u8;
        if !matches!(marker, 0x05 | 0xFA) || last == Some(marker) || frame.iter().any(|s| (s >> 16) as u8 != marker) {
            return None;
        }
        last = Some(marker);
    }
    last
}

/// So many runs of different loudness behind the volume are kept apart: 2.5 s of a volume that never rests.
const HELD: usize = 64;
/// How far back a change can go, and how much of the music ahead of it the processes get to find their state again.
// SOURCE: own | the ring holds 0.5 s at most; 0.1 s are the settling of a limiter's gain and of an equaliser down to 20 Hz. What is still missing then
// is hidden by the crossing
const KEEP_S: f64 = 0.65;
const WARM_S: f64 = 0.1;
/// Music that a filter gets ahead of a place it begins at, so that it has rung in.
pub(crate) const AHEAD_S: f64 = 0.1;
/// Shortest crossing from one piece of music to another.
// SOURCE: own | a matter of taste: under some 50 ms a change of music sounds like a cut, however clean it is
const MEET_S: f64 = 0.06;

/// A run of frames that are the same thing. `pos` is the place in the track in OUTPUT frames, held in silence. `music` counts the frames of music ahead
/// of it, over all tracks: held in silence too.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Part {
    pub kind: Kind,
    pub track: u32,
    pub pos: u64,
    pub music: u64,
    pub frames: usize,
}

impl Part {
    /// Cuts `n` frames off the front.
    fn split(&mut self, n: usize) -> Part {
        let front = Part { frames: n, ..*self };
        self.frames -= n;
        if self.kind == Kind::Track {
            self.pos += n as u64;
            self.music += n as u64;
        }
        front
    }
}

/// Moves `n` frames from the front of one list to the back of another.
fn move_parts(from: &mut VecDeque<Part>, mut n: usize, mut to: impl FnMut(Part)) {
    while n > 0 {
        let Some(p) = from.front_mut() else { break };
        let k = n.min(p.frames);
        to(p.split(k));
        n -= k;
        if p.frames == 0 {
            from.pop_front();
        }
    }
}

/// The last samples that went by, by their number since the stream began.
struct Kept {
    buf: Box<[f64]>,
    begin: u64,
    end: u64,
}

impl Kept {
    fn new(least: usize) -> Kept {
        Kept { buf: vec![0.0; least.next_power_of_two()].into(), begin: 0, end: 0 }
    }
    fn push(&mut self, x: &[f64]) {
        let mask = self.buf.len() - 1;
        for x in x {
            self.buf[self.end as usize & mask] = *x;
            self.end += 1;
        }
        self.begin = self.begin.max(self.end.saturating_sub(self.buf.len() as u64));
    }
    /// Silence up to the sample `end`.
    fn fill(&mut self, end: u64) {
        while self.end < end {
            self.push(&[0.0]);
        }
    }
    fn get(&self, i: u64) -> f64 {
        if (self.begin..self.end).contains(&i) { self.buf[i as usize & (self.buf.len() - 1)] } else { 0.0 }
    }
    /// Forgets all from the sample `end` on.
    fn cut(&mut self, end: u64) {
        self.end = end.clamp(self.begin, self.end);
    }
}

/// A moment of a modulator: the number of the wire's next frame, and of the next sample that goes into the step to DSD.
struct Moment {
    wire: u64,
    sample: u64,
    bits: u64,
    state: Held,
}

/// The moments a modulator can go back to. From there the bits go on as if they had never been other ones.
struct Moments {
    /// Oldest first; then those a change has left behind, should it come too late; then places to use again.
    list: VecDeque<Moment>,
    aside: Vec<Moment>,
    free: Vec<Moment>,
    /// Bits from one to the next: whole frames of the wire that are whole samples ahead of the step.
    every: u64,
    now: Origin,
    /// As it was ahead of the last change.
    before: Origin,
    step: Ratio,
    /// Bits that it gives ahead of the first one of the music and that are thrown away; in a frame of the wire.
    late: u64,
    frame: u64,
}

/// Where a modulator began.
#[derive(Clone, Copy, Default)]
struct Origin {
    /// Bits made since then.
    bits: u64,
    /// The first frame of the wire, and the first sample ahead of the step.
    wire: u64,
    sample: u64,
    /// The wire has carried a pattern from this frame up to there: a new beginning can be anywhere in it.
    pattern: Option<u64>,
}

// SOURCE: own | a change waits for the next one: a tenth of what the ear takes for "at once". 9 kB each with the largest modulator here
const MOMENTS_S: f64 = 0.004;
/// No music, no filter and no level comes near this much over full scale (60 dB): a part that gives it is broken, and a curve over it would be full scale
/// for a moment, however low the volume is.
const ABSURD: f64 = 1000.0;
/// Samples that the step to DSD gets anew when it goes back.
// SOURCE: own | docs/dsp/dsd-oversampling.md: the longest step sees 48 frames at 768 kHz
const STEP_AHEAD: u64 = 1024;

impl Moments {
    fn new(step: Ratio, wire: &Wire, late_bytes: usize) -> Moments {
        let frame = wire.format.dsd_bytes() as u64 * 8;
        let mut every = step.up().max(1);
        while every % frame != 0 {
            every += step.up().max(1);
        }
        every *= ((wire.rate_hz as f64 * MOMENTS_S) as u64 / every).max(1);
        Moments { list: VecDeque::new(), aside: Vec::new(), free: Vec::new(), every, now: Origin::default(), before: Origin::default(), step, late: late_bytes as u64 * 8, frame }
    }
    /// The modulator begins afresh, behind a pattern: its first frame is `wire`, its first sample `sample`.
    fn begin(&mut self, wire: u64, sample: u64) {
        self.free.extend(self.list.drain(..).chain(self.aside.drain(..)));
        self.now = Origin { bits: 0, wire, sample, pattern: Some(wire) };
    }
    fn wire_at(&self, bits: u64) -> u64 {
        self.now.wire + bits.saturating_sub(self.late) / self.frame
    }
    /// The first frame from `at` on that it can go back to.
    fn point(&self, at: u64) -> Option<u64> {
        if self.now.pattern.is_some_and(|from| (from..self.now.wire).contains(&at)) {
            return Some(at);
        }
        self.list.get(self.list.partition_point(|m| m.wire < at)).map(|m| m.wire)
    }
    /// Keeps the state if this is the moment for it. Those too old go.
    fn look(&mut self, modulator: &dyn Modulator) {
        let bits = self.now.bits;
        if bits % self.every != 0 || bits < self.late || self.list.back().is_some_and(|m| m.bits >= bits) {
            return;
        }
        let oldest = bits.saturating_sub((KEEP_S / MOMENTS_S) as u64 * self.every);
        while self.list.front().is_some_and(|m| m.bits < oldest) {
            self.free.extend(self.list.pop_front());
        }
        let mut m = self.free.pop().unwrap_or(Moment { wire: 0, sample: 0, bits: 0, state: Held::default() });
        (m.wire, m.sample, m.bits) = (self.wire_at(bits), self.now.sample + bits / self.step.up() * self.step.down(), bits);
        if modulator.save(&mut m.state) {
            self.list.push_back(m);
        }
    }
}

/// What a lane needs to go back and make anew.
struct Again {
    kept: Kept,
    /// What the change crosses over from, from the frame on at which it begins: what lay in the ring, or what lay there before another change that nobody
    /// has heard yet.
    old: Vec<f64>,
    old_from: u64,
    /// `old` is there in full.
    whole: bool,
    /// What lay in the ring, for a change that comes too late.
    lay: Vec<f64>,
    /// Frames for which the old stays as it is, then the way to the new: done, in all.
    wait: usize,
    done: usize,
    len: usize,
}

impl Again {
    /// Crosses from the old to what `ready` holds, as far as the way still goes; how many samples are not the new ones alone.
    fn cross(&mut self, ready: &mut [f64]) -> usize {
        let at = |i: usize| self.old.get(i).copied().unwrap_or(0.0);
        let (mut n, total) = (0, self.wait + self.len);
        while n < ready.len() && self.done < total {
            // A piece at a time: the old may have ended, and is silence from there on.
            let mut old = [0.0; 256];
            let m = old.len().min(ready.len() - n).min(if self.done < self.wait { self.wait } else { total } - self.done);
            old[..m].iter_mut().enumerate().for_each(|(i, x)| *x = at(self.done + i));
            if self.done < self.wait {
                ready[n..n + m].copy_from_slice(&old[..m]);
            } else {
                dsp_change::cross(&old[..m], &mut ready[n..n + m], self.done - self.wait, self.len);
            }
            self.done += m;
            n += m;
        }
        n
    }
}

/// The turning down before silence and up behind it. It always gets to its end, however short the music is that is left for it.
struct Fade {
    from: f64,
    to: f64,
    done: usize,
    len: usize,
}

impl Fade {
    fn stay(gain: f64) -> Fade {
        Fade { from: gain, to: gain, done: 0, len: 0 }
    }
    fn go(&mut self, to: f64, len: usize) {
        *self = Fade { from: self.now(), to, done: 0, len };
    }
    fn now(&self) -> f64 {
        if self.done >= self.len { self.to } else { self.from + (self.to - self.from) * step(self.done as f64 / self.len as f64) }
    }
    fn is_unity(&self) -> bool {
        self.done >= self.len && self.to == 1.0
    }
    fn process(&mut self, block: &mut [f64]) {
        if self.is_unity() {
            return;
        }
        for x in block {
            self.done += 1;
            *x *= self.now();
        }
    }
}

/// A shaper that another one has replaced while it still added a constant to the music. It gets silence until that is gone, and its words are added
/// to those of the new one: no step.
struct Leaving {
    quantiser: Box<dyn Quantiser>,
    left: usize,
}

/// So many at once, when somebody tries one shaper after the other. The next one takes the place of the oldest, which is the nearest to its end.
const LEAVING: usize = 8;

/// Gives `quantiser` silence, and adds what it makes of that to `words`.
fn add_silence_of(quantiser: &mut dyn Quantiser, words: &mut [i32]) {
    const N: usize = 256;
    let highest = i32::MAX & !((1u32 << (32 - quantiser.bits())) - 1) as i32;
    let mut made = [0; N];
    for words in words.chunks_mut(N) {
        let made = &mut made[..words.len()];
        quantiser.process(&[0.0; N][..words.len()], made);
        words.iter_mut().zip(made).for_each(|(w, more)| *w = w.saturating_add(*more).min(highest));
    }
}

impl Leaving {
    /// `None` for a shaper that adds nothing.
    fn new(quantiser: Box<dyn Quantiser>, most: usize) -> Option<Leaving> {
        let left = quantiser.settle().min(most);
        (left > 0).then_some(Leaving { quantiser, left })
    }

    fn add_to(&mut self, words: &mut [i32]) {
        let n = self.left.min(words.len());
        add_silence_of(self.quantiser.as_mut(), &mut words[..n]);
        self.left -= n;
    }
}

/// How a lane ends: words for the DAC, or DSD bits.
enum Finish {
    /// `made_new`: a process has made something of an untouched track that is no whole number.
    Pcm { quantiser: Box<dyn Quantiser>, round: Reducer, made_new: bool, words: Vec<i32>, leaving: Vec<Leaving> },
    /// `late`: bytes still to drop at the start, which the modulator gives before the first of the music. `ending`: bytes behind the last of
    /// it, in which the noise is led to its balance, so that the stream ends without a click. No modulator: the samples are the music's own bits.
    /// `skip`: samples of the step still to drop, made only so that it is where it was.
    Dsd { step: Line, modulator: Option<Box<dyn Modulator>>, bytes: Vec<u8>, frame_bytes: usize, late: usize, dsd_hz: u32, ending: usize, moments: Option<Moments>, skip: usize },
}

struct Lane {
    /// Makes PCM of DSD.
    decoder: Option<Line>,
    /// Ahead of the filter, and the samples these still hold back since the music began.
    source: Vec<Box<dyn Process>>,
    source_lag: usize,
    filter: Line,
    input: Vec<f64>,
    volume: Volume,
    fade: Fade,
    processes: Vec<Box<dyn Process>>,
    /// Frames the processes still hold back at the start of the stream.
    lag: usize,
    finish: Finish,
    block: Vec<f64>,
    /// A part gave something that is no number, or [`ABSURD`].
    broken: bool,
    again: Option<Again>,
    /// The last of the music that was fed, for a way out of it.
    recent: Option<Kept>,
}

#[derive(Clone, Copy)]
enum Job {
    /// Makes PCM of the bits in `input`. `last`: these are the last ones, and all of it comes out.
    Decode { last: bool },
    /// Runs `input` through the processes ahead of the filter and then through that.
    Feed,
    /// The two halves of `Feed`, for a chain in which something happens to both lanes' input in between.
    Correct,
    Filter,
    /// Fetches the filter's tail: everything fed so far is then ready, to the sample.
    End,
    /// Takes `audio` frames from the filter, then `silence` zeros, and finishes them. `last`: nothing follows in this stream.
    Make { audio: usize, silence: usize, exact: bool, last: bool },
    /// The two halves of `Make`, for a chain in which something happens to both lanes' blocks in between.
    Level { audio: usize, silence: usize },
    Finish { exact: bool, last: bool },
}

impl Lane {
    fn run(&mut self, job: Job) {
        match job {
            Job::Decode { last } => {
                if let Some(d) = &mut self.decoder {
                    d.feed(&self.input);
                    if last {
                        d.end();
                    }
                    let ready = d.ready();
                    self.input.clear();
                    self.input.extend_from_slice(d.take(ready));
                }
            }
            Job::Feed => {
                self.run(Job::Correct);
                self.run(Job::Filter);
            }
            Job::Correct => self.source.iter_mut().for_each(|p| p.process(&mut self.input)),
            Job::Filter => {
                let late = self.source_lag.min(self.input.len());
                self.source_lag -= late;
                self.filter.feed(&self.input[late..]);
            }
            Job::End => self.filter.end(),
            Job::Make { audio, silence, exact, last } => {
                self.run(Job::Level { audio, silence });
                self.run(Job::Finish { exact, last });
            }
            Job::Level { audio, silence } => {
                self.block.clear();
                self.block.extend_from_slice(self.filter.take(audio));
                if matches!(self.finish, Finish::Dsd { modulator: None, .. }) {
                    self.block.resize(audio + silence, 0.0);
                    self.volume.process(&mut []);
                    return;
                }
                self.fade.process(&mut self.block);
                self.block.resize(audio + silence, 0.0);
                self.volume.process(&mut self.block);
                for p in &mut self.processes {
                    p.process(&mut self.block);
                }
            }
            Job::Finish { exact, last } => {
                // No number is not within it either.
                self.broken |= !self.block.iter().fold(true, |ok, x| ok & (x.abs() <= ABSURD));
                if self.broken {
                    return;
                }
                let late = self.lag.min(self.block.len());
                self.lag -= late;
                let ready = &mut self.block[late..];
                let mut mixed = 0;
                if let Some(again) = &mut self.again {
                    mixed = again.cross(ready);
                    again.kept.push(ready);
                }
                self.finish.run(ready, mixed, exact, last);
            }
        }
    }
}

impl Finish {
    fn dsd(step: Line, modulator: Option<Box<dyn Modulator>>, wire: &Wire) -> Finish {
        let frame_bytes = wire.format.dsd_bytes();
        let late = modulator.as_ref().map_or(0, |m| m.delay()) / 8 / frame_bytes * frame_bytes;
        let ending = if modulator.is_some() { dsp_seam::end_bytes(wire.rate_hz).next_multiple_of(4) } else { 0 }; // whole frames, native and DoP
        Finish::Dsd { step, modulator, bytes: Vec::new(), frame_bytes, late, dsd_hz: wire.rate_hz, ending, moments: None, skip: 0 }
    }

    /// The first `mixed` samples are nobody's own.
    fn run(&mut self, ready: &[f64], mixed: usize, exact: bool, last: bool) {
        match self {
            Finish::Pcm { quantiser, round, made_new, words, leaving } => {
                words.resize(ready.len(), 0);
                let steps = (1u64 << (round.bits() - 1)) as f64;
                quantiser.process(&ready[..mixed], &mut words[..mixed]);
                let (ready, words) = (&ready[mixed..], &mut words[mixed..]);
                let plain = match exact {
                    true if !*made_new => ready.iter().position(|x| (x * steps).fract() != 0.0).unwrap_or(ready.len()),
                    _ => 0,
                };
                *made_new |= exact && plain < ready.len();
                round.process(&ready[..plain], &mut words[..plain]);
                // What passes as it is needs no shaper, but one that still adds a constant from before lets go of it slowly.
                let settling = quantiser.settle().min(plain);
                add_silence_of(quantiser.as_mut(), &mut words[..settling]);
                quantiser.process(&ready[plain..], &mut words[plain..]);
                leaving.iter_mut().for_each(|old| old.add_to(words));
                leaving.retain(|old| old.left > 0);
            }
            Finish::Dsd { step, modulator, bytes, frame_bytes, late, dsd_hz, ending, moments, skip } => {
                step.feed(ready);
                let over = (*skip).min(step.ready());
                step.take(over);
                *skip -= over;
                let frame = *frame_bytes * 8;
                if last {
                    step.end();
                    // The last frame is made whole with silence, and more of it pushes out what the modulator holds back.
                    let missing = step.ready().next_multiple_of(frame) - step.ready();
                    step.pad(missing + modulator.as_ref().map_or(0, |m| m.delay()) / frame * frame);
                }
                let whole = step.ready() / frame * frame;
                bytes.resize(whole / 8, 0);
                match modulator {
                    Some(m) => {
                        let (samples, mut done) = (step.take(whole), 0);
                        while let Some(moments) = moments.as_mut().filter(|_| done < whole) {
                            moments.look(m.as_ref());
                            let n = ((moments.every - moments.now.bits % moments.every) as usize).min(whole - done);
                            m.process(&samples[done..done + n], &mut bytes[done / 8..(done + n) / 8]);
                            moments.now.bits += n as u64;
                            done += n;
                        }
                        m.process(&samples[done..], &mut bytes[done / 8..]);
                    }
                    None => bytes.iter_mut().zip(step.take(whole).as_chunks::<8>().0).for_each(|(byte, bits)| *byte = pack(bits)),
                }
                let early = (*late).min(bytes.len());
                *late -= early;
                bytes.drain(..early);
                if let Some(modulator) = modulator.as_mut().filter(|_| last) {
                    let music = bytes.len();
                    bytes.resize(music + *ending, 0);
                    dsp_seam::end_dsd(modulator.as_mut(), *dsd_hz, &mut bytes[music..]);
                }
            }
        }
    }
}

impl Finish {
    fn lifts(&self) -> bool {
        matches!(self, Finish::Pcm { quantiser, .. } if quantiser.lifts())
    }

    /// Whether what it made can be left, and prepares for it. It may be asked once, before the music.
    fn keep(&mut self, wire: &Wire, rate_hz: u32) -> bool {
        match self {
            Finish::Pcm { .. } => true,
            Finish::Dsd { modulator, late, moments, .. } => {
                *moments = Some(Moments::new(Ratio::of(rate_hz, wire.rate_hz), wire, *late));
                modulator.as_ref().is_some_and(|m| m.save(&mut Held::default()))
            }
        }
    }

    /// Back to the wire's frame `at`, where a moment was kept, or, if there is none, to a new beginning there. The sample ahead of the step that comes next, if
    /// it is not simply the one of that frame, and whether the modulator goes on. `kept`: the samples that went into it.
    fn go_back(&mut self, at: u64, kept: &Kept) -> Option<(u64, bool)> {
        let Finish::Dsd { step, modulator, late, moments: Some(moments), skip, frame_bytes, .. } = self else { return None };
        let modulator = modulator.as_mut()?;
        step.restart();
        moments.free.append(&mut moments.aside);
        moments.before = moments.now;
        while moments.list.back().is_some_and(|m| m.wire > at) {
            moments.aside.extend(moments.list.pop_back());
        }
        match moments.list.back() {
            Some(m) if m.wire == at && modulator.restore(&m.state) => {
                (moments.now.bits, *late) = (m.bits, 0);
                // It has rung in when it comes to where it stood.
                let ahead = STEP_AHEAD.next_multiple_of(moments.step.down());
                let from = m.sample.wrapping_sub(ahead);
                let mut piece = [0.0; 256];
                for i in (0..ahead).step_by(piece.len()) {
                    let n = piece.len().min((ahead - i) as usize);
                    piece[..n].iter_mut().enumerate().for_each(|(k, x)| *x = kept.get(from.wrapping_add(i + k as u64)));
                    step.feed(&piece[..n]);
                }
                *skip = (ahead / moments.step.down() * moments.step.up()) as usize;
                Some((m.sample, true))
            }
            _ => {
                modulator.reset();
                (*late, *skip) = (modulator.delay() / 8 / *frame_bytes * *frame_bytes, 0);
                while let Some(m) = moments.list.pop_back() {
                    moments.aside.push(m);
                }
                let pattern = moments.now.pattern.filter(|from| (*from..=moments.now.wire).contains(&at));
                moments.now = Origin { bits: 0, wire: at, sample: kept.end, pattern };
                Some((kept.end, false))
            }
        }
    }

    /// The change was too late: the moments it had left are good again.
    fn come_back(&mut self, at: u64) {
        if let Finish::Dsd { moments: Some(m), .. } = self {
            while m.list.back().is_some_and(|k| k.wire > at) {
                m.free.extend(m.list.pop_back());
            }
            while let Some(k) = m.aside.pop() {
                m.list.push_back(k);
            }
            m.now = m.before;
        }
    }
}

/// The byte for eight bits of the music, the first one highest. Where nothing plays they are zeros, and it is DSD's silence.
fn pack(bits: &[f64; 8]) -> u8 {
    if bits[0] == 0.0 { dsp_seam::SILENCE_BYTE } else { bits.iter().fold(0, |byte, x| byte << 1 | (*x > 0.0) as u8) }
}

fn words(bytes: &[u8]) -> impl Iterator<Item = i32> {
    bytes.chunks_exact(4).map(|b| i32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

type Work = (Box<Lane>, Job);

/// Starts a thread and returns when it runs. A new thread takes its name by itself, and whoever gives the threads their
/// processors finds them by name.
pub(crate) fn start_thread(name: &str, body: impl FnOnce() + Send + 'static) -> std::io::Result<JoinHandle<()>> {
    let (runs, wait) = sync_channel(1);
    let join = std::thread::Builder::new().name(name.into()).spawn(move || {
        let _ = runs.send(());
        body();
    })?;
    let _ = wait.recv();
    Ok(join)
}

/// The thread of the second lane. It lives as long as the engine, so that the host can give it a processor of its own.
pub(crate) struct Helper {
    work: Option<SyncSender<Work>>,
    done: Receiver<Option<Box<Lane>>>,
    join: Option<JoinHandle<()>>,
}

impl Helper {
    pub fn start() -> std::io::Result<Helper> {
        let (work, jobs) = sync_channel::<Work>(1);
        let (results, done) = sync_channel(1);
        let join = start_thread("dsp-1", move || {
            while let Ok((mut lane, job)) = jobs.recv() {
                let ok = catch_unwind(AssertUnwindSafe(|| lane.run(job))).is_ok();
                if results.send(ok.then_some(lane)).is_err() {
                    break;
                }
            }
        })?;
        Ok(Helper { work: Some(work), done, join: Some(join) })
    }
}

impl Drop for Helper {
    fn drop(&mut self) {
        drop(self.work.take());
        if let Some(j) = self.join.take() {
            let _ = j.join();
        }
    }
}

/// A block of finished audio.
#[derive(Default)]
pub(crate) struct Made {
    /// Interleaved stereo.
    pub words: Vec<i32>,
    pub parts: Vec<Part>,
    pub loud: Loud,
    /// The number of its first frame, in frames of the wire since the stream began.
    pub first: u64,
}

/// One change: the frame of the wire at which it began, the first one behind it, and its share of what goes unheard ([`Ear::length`]).
#[derive(Clone, Copy, Default)]
struct Change {
    from: u64,
    until: u64,
    share: f64,
}

pub(crate) struct Chain {
    /// Both lanes, except while the helper has the second. Fewer than two for good after a DSP part panicked.
    lanes: Vec<Box<Lane>>,
    linked: Vec<Box<dyn LinkedProcess>>,
    source_linked: Vec<Box<dyn LinkedProcess>>,
    /// Samples that the processes ahead of the filter hold back.
    source_delay: usize,
    /// How many zeros have pushed those out already, once the music has ended.
    pushed: Option<usize>,
    /// Samples of the music fed since it began, those held back included.
    taken: u64,
    /// The choice it was made with, and the music it takes now.
    parts: Arc<Parts>,
    music: Music,
    /// The marker of the last DoP frame, if the next one follows it.
    marker: Option<u8>,
    /// The highest rate of music the step to DSD was made for.
    step_for_hz: u32,
    ratio: Ratio,
    /// The rate behind the filter: everything here counts its frames, up to the volume and the processes.
    pub rate_hz: u32,
    /// How it goes out. In PCM its frames are the same ones.
    pub wire: Wire,
    delay: usize,
    filtered: bool,
    /// What the filter has and has not given out yet, and whether its samples are the source's own (no filter, no trim, and a word length
    /// that fits).
    spans: VecDeque<(Part, bool)>,
    /// Frames still to come over which an earlier filter rings out.
    ringing: usize,
    pending: usize,
    /// What lies in the processes, their delay long, and in the step to DSD.
    inside: VecDeque<Part>,
    /// How loud the volume made that: runs of frames, and the loudest in each. The oldest run can reach back further.
    held: VecDeque<(usize, Loud)>,
    /// Frames for which that still counts once it has left `inside`: a part can send one channel, or an echo, later.
    after: usize,
    /// Frames that have left `inside`, and frames made for the wire.
    left: u64,
    made: u64,
    packed: Vec<u8>,
    level: Level,
    /// Frames of silence made since the last of the music.
    silent: usize,
    /// The last frame made was music that goes on: silence after it needs a fade.
    sounding: bool,
    /// Music was cut off: the next music is faded in.
    faded: bool,
    /// Nothing was fed since the last [`Chain::end`].
    closed: bool,
    /// The track, and the place in it, right behind the last music made.
    at: (u32, u64),
    /// Frames made in a row that nothing has touched.
    untouched: usize,
    /// [`Chain::rest`] was the last thing that happened.
    rested: bool,
    /// Frames of the wire handed out since the stream began.
    out: u64,
    /// The number of the next frame of music, and of the first one since the last [`Chain::restart`]: before that there is nothing to go back to.
    music_at: u64,
    music_from: u64,
    /// What the music was that can still be had again, newest last. Only with [`Chain::keep`].
    past: VecDeque<(Part, bool)>,
    ear: Option<Ear>,
    /// The last changes, the newest behind.
    recent: [Change; 8],
    was_recent: [Change; 8],
    /// Frames of the filter's still to be thrown away: it was given music ahead of the place it begins at.
    pub ahead: usize,
    /// How loud the old of a crossing can be. And the level, this, and what the processes held before [`Chain::leave`].
    old_loud: Loud,
    was: (Level, Loud),
    was_held: Vec<(usize, Loud)>,
    /// Makes a way through the silence beside music that begins or ends in the middle of a sound. Only with [`Chain::soften`].
    edges: Option<Lead>,
    /// A track is to begin out of silence, and it has not been looked at yet.
    enters: bool,
}

/// What a chain needs for one choice and one kind of music. Making it designs the filters, which may take seconds.
pub(crate) struct Front {
    parts: Arc<Parts>,
    music: Music,
    rate_hz: u32,
    wire: Wire,
    decoders: Vec<Option<Line>>,
    source: Processes,
    filters: Vec<Option<Box<dyn Resampler>>>,
    finishes: Vec<Finish>,
}

/// A list of processes at one rate: for each lane its own, those for both at once, and how late they all are together.
struct Processes {
    lanes: Vec<Vec<Box<dyn Process>>>,
    linked: Vec<Box<dyn LinkedProcess>>,
    delay: usize,
    /// Frames after which one has left them all, beyond `delay`.
    after: usize,
}

impl Front {
    pub fn lifts(&self) -> bool {
        self.finishes.iter().any(|f| f.lifts())
    }

    pub fn make(parts: &Arc<Parts>, music: Music) -> Result<Front, String> {
        let (rate_hz, filters) = parts.plan(music)?;
        let wire = parts.wire(music, rate_hz)?;
        let source = Chain::source(parts, music)?;
        let decoder = if music.dop && !parts.stays_dsd(music) {
            Some(parts.decoder(music)?)
        } else {
            None
        };
        let decoders = (0..CHANNELS).map(|_| decoder.as_ref().map(|d| Line::new(Some(Box::new(d.clone())), Ratio::of(DOP_BITS, 1), 0))).collect();
        let filters = filters.map_or_else(|| (0..CHANNELS).map(|_| None).collect(), |f| f.into_iter().map(Some).collect());
        let finishes = match parts.dsd_for(music) {
            None => Chain::quantisers(parts, rate_hz)?,
            Some(d) if parts.stays_dsd(music) => {
                let direct = parts.is_direct(music);
                let modulators = if direct { (0..CHANNELS).map(|_| None).collect() } else { Chain::modulators(d, &wire)?.into_iter().map(Some).collect::<Vec<_>>() };
                modulators.into_iter().map(|m| Finish::dsd(Line::new(None, Ratio::of(1, 1), 0), m, &wire)).collect()
            }
            Some(d) => {
                let steps = (d.step)(music.hz, rate_hz, wire.rate_hz, CHANNELS).filter(|s| s.len() == CHANNELS);
                let steps = steps.ok_or_else(|| format!("there is no way from {rate_hz} Hz up to DSD at {} Hz", wire.rate_hz))?;
                let up = Ratio::of(rate_hz, wire.rate_hz);
                let step = |s| Line::new(Some(s), up, up.out(STEP_HELD as u64) as usize);
                steps.into_iter().zip(Chain::modulators(d, &wire)?).map(|(s, m)| Finish::dsd(step(s), Some(m), &wire)).collect()
            }
        };
        Ok(Front { parts: parts.clone(), music, rate_hz, wire, decoders, source, filters, finishes })
    }
}

impl Chain {
    /// Whether this music can go on from the filter's `rate_hz`. It designs nothing.
    pub fn check(parts: &Parts, music: Music, rate_hz: u32) -> Result<(), String> {
        let wire = parts.wire(music, rate_hz)?;
        if parts.is_direct(music) {
            return Ok(());
        }
        Self::source(parts, music)?;
        Self::processes(parts, rate_hz, &parts.processes, &parts.linked)?;
        match parts.dsd_for(music) {
            Some(d) => Self::modulators(d, &wire).map(|_| ()),
            None => Self::quantisers(parts, rate_hz).map(|_| ()),
        }
    }

    fn missing(what: &str, name: &str, rate_hz: u32) -> String {
        format!("the {what} \"{name}\" does not work at {rate_hz} Hz")
    }

    fn processes(parts: &Parts, rate_hz: u32, single: &[(String, MakeProcess)], linked: &[(String, MakeLinkedProcess)]) -> Result<Processes, String> {
        let setup = Setup { rate_hz, bits: parts.output.bits, channels: CHANNELS };
        let mut lanes: Vec<Vec<Box<dyn Process>>> = (0..CHANNELS).map(|_| Vec::new()).collect();
        for (name, make) in single {
            let made = make(&setup).filter(|m| m.len() == CHANNELS).ok_or_else(|| Self::missing("process", name, rate_hz))?;
            lanes.iter_mut().zip(made).for_each(|(lane, p)| lane.push(p));
        }
        let linked = linked.iter().map(|(name, make)| make(&setup).ok_or_else(|| Self::missing("process", name, rate_hz))).collect::<Result<Vec<_>, _>>()?;
        let delay = lanes[0].iter().map(|p| p.delay()).chain(linked.iter().map(|p| p.delay())).sum();
        let own = lanes.iter().map(|l| l.iter().map(|p| p.holds()).sum::<usize>()).max().unwrap_or(0);
        let after = (own + linked.iter().map(|p| p.holds()).sum::<usize>()).saturating_sub(delay);
        Ok(Processes { lanes, linked, delay, after })
    }

    /// Those ahead of the filter. DSD that stays DSD has them at the rate of its bits.
    // SOURCE: public | a correction at the music's own rate: Jussi Laako, 2023, https://community.roonlabs.com/t/260616/5
    fn source(parts: &Parts, music: Music) -> Result<Processes, String> {
        if parts.is_direct(music) {
            return Self::processes(parts, music.hz, &[], &[]);
        }
        Self::processes(parts, if parts.stays_dsd(music) { music.bit_hz() } else { music.hz }, &parts.source_processes, &parts.source_linked)
    }

    /// What the filter goes from, for its [`Line`].
    fn line_ratio(parts: &Parts, music: Music, rate_hz: u32) -> Ratio {
        Ratio::of(if parts.stays_dsd(music) { music.bit_hz() } else { music.hz }, rate_hz)
    }

    fn quantisers(parts: &Parts, rate_hz: u32) -> Result<Vec<Finish>, String> {
        let round = |c: usize| Reducer::new(Dither::None, rate_hz, parts.output.bits, c as u64).ok_or_else(|| format!("{} bits are not possible", parts.output.bits));
        let quantisers: Vec<Box<dyn Quantiser>> = match &parts.dither {
            Some((name, make)) => {
                let made = make(&Setup { rate_hz, bits: parts.output.bits, channels: CHANNELS }).filter(|m| m.len() == CHANNELS);
                made.ok_or_else(|| Self::missing("dither", name, rate_hz) + &format!(" with {} bits", parts.output.bits))?
            }
            None => (0..CHANNELS).map(|c| Ok(Box::new(round(c)?) as Box<dyn Quantiser>)).collect::<Result<_, String>>()?,
        };
        quantisers.into_iter().enumerate().map(|(c, quantiser)| Ok(Finish::Pcm { quantiser, round: round(c)?, made_new: false, words: Vec::new(), leaving: Vec::with_capacity(LEAVING) })).collect()
    }

    fn modulators(d: &Dsd, wire: &Wire) -> Result<Vec<Box<dyn Modulator>>, String> {
        let (name, make) = &d.modulator;
        make(&Setup { rate_hz: wire.rate_hz, bits: 1, channels: CHANNELS }).filter(|m| m.len() == CHANNELS).ok_or_else(|| Self::missing("modulator", name.as_str(), wire.rate_hz))
    }

    pub fn new(front: Front, level: Level) -> Result<Chain, String> {
        let Front { parts, music, rate_hz, wire, decoders, source, filters, finishes } = front;
        let (ratio, line_ratio) = (Ratio::of(music.hz, rate_hz), Self::line_ratio(&parts, music, rate_hz));
        let filtered = filters.iter().any(|f| f.is_some());
        let Processes { lanes: processes, linked, delay, after } = if parts.is_direct(music) { Self::processes(&parts, rate_hz, &[], &[])? } else { Self::processes(&parts, rate_hz, &parts.processes, &parts.linked)? };
        let frames = |s: f64| (rate_hz as f64 * s) as usize;
        let mut stages = parts.volume_stages(rate_hz, music);
        let lanes = filters.into_iter().zip(decoders).zip(source.lanes).zip(processes).zip(finishes).map(|((((filter, decoder), before), processes), finish)| {
            Box::new(Lane {
                decoder,
                source: before,
                source_lag: source.delay,
                filter: Line::new(filter, line_ratio, frames(EXCHANGE_S)),
                input: Vec::new(),
                volume: Volume::new(frames(VOLUME_RAMP_S), stages.pop(), level),
                fade: Fade::stay(1.0),
                processes,
                lag: delay,
                finish,
                block: Vec::new(),
                broken: false,
                again: None,
                recent: None,
            })
        });
        Ok(Chain {
            lanes: lanes.collect(),
            linked,
            source_linked: source.linked,
            source_delay: source.delay,
            pushed: None,
            taken: 0,
            parts,
            music,
            marker: None,
            step_for_hz: music.hz,
            ratio,
            rate_hz,
            wire,
            delay,
            filtered,
            spans: VecDeque::new(),
            ringing: 0,
            pending: 0,
            inside: VecDeque::new(),
            held: VecDeque::with_capacity(HELD),
            after,
            left: 0,
            made: 0,
            packed: Vec::new(),
            level,
            silent: usize::MAX,
            sounding: false,
            faded: false,
            closed: true,
            at: (0, 0),
            untouched: 0,
            rested: false,
            out: 0,
            music_at: 0,
            music_from: 0,
            past: VecDeque::new(),
            ear: None,
            recent: [Change::default(); 8],
            was_recent: [Change::default(); 8],
            ahead: 0,
            old_loud: Loud::SILENT,
            was: (level, Loud::SILENT),
            was_held: Vec::with_capacity(HELD),
            edges: None,
            enters: false,
        })
    }

    /// Whether this music with this choice needs nothing new.
    pub fn is_for(&self, parts: &Parts, music: Music) -> bool {
        self.music == music && self.parts.same_for(parts, music)
    }
    /// Whether the stream can go on with this choice and this music, as far as it can be known without a design.
    pub fn can_become(&self, parts: &Parts, music: Music) -> bool {
        parts.stream_for(music) == Some((self.rate_hz, self.wire, self.parts.modulator(self.music)))
    }
    /// The same, for certain. While what was made is kept, a shaper that adds a constant does not fit: [`Chain::keep_no_more`].
    pub fn fits(&self, front: &Front) -> bool {
        (self.ear.is_none() || !front.lifts()) && (front.rate_hz, front.wire, front.parts.modulator(front.music)) == (self.rate_hz, self.wire, self.parts.modulator(self.music))
    }

    /// Goes on with what `front` holds from the next sample fed: another filter takes over in 20 ms, or at once where music of another
    /// rate begins. One that does not fit changes nothing.
    pub fn change(&mut self, front: Front, helper: Option<&Helper>) -> Result<(), String> {
        if !self.fits(&front) {
            return Ok(());
        }
        let other_music = front.music != self.music;
        if other_music {
            // The last of the old music still goes through the old filter. The processes are the same for any choice, but made for one rate.
            self.push_out(usize::MAX, helper)?;
            self.pushed = None;
            for ((lane, source), decoder) in self.lanes.iter_mut().zip(front.source.lanes).zip(front.decoders) {
                (lane.decoder, lane.source, lane.source_lag) = (decoder, source, front.source.delay);
            }
            self.marker = None;
            (self.source_linked, self.source_delay, self.taken) = (front.source.linked, front.source.delay, 0);
        }
        let other_filter = other_music || front.parts.filter_name(front.music.hz) != self.parts.filter_name(self.music.hz);
        let wider = front.music.hz > self.step_for_hz;
        self.ratio = Ratio::of(front.music.hz, front.rate_hz);
        let line_ratio = Self::line_ratio(&front.parts, front.music, front.rate_hz);
        let stays = front.parts.stays_dsd(front.music);
        if other_filter {
            if self.filtered {
                self.ringing = (self.rate_hz as f64 * EXCHANGE_S) as usize;
            }
            self.filtered = front.filters.iter().any(|f| f.is_some());
        }
        for ((lane, filter), finish) in self.lanes.iter_mut().zip(front.filters).zip(front.finishes) {
            match (other_music, other_filter) {
                (true, _) => lane.filter.follow(filter, line_ratio),
                (false, true) => lane.filter.exchange(filter, (front.music.hz as f64 * EXCHANGE_S) as usize),
                _ => {}
            }
            match (&mut lane.finish, finish) {
                (Finish::Pcm { quantiser, leaving, .. }, Finish::Pcm { quantiser: new, .. }) => {
                    if front.parts.dither_name() != self.parts.dither_name() {
                        if let Some(old) = Leaving::new(std::mem::replace(quantiser, new), self.rate_hz as usize) {
                            if leaving.len() == LEAVING {
                                leaving.remove(0);
                            }
                            leaving.push(old);
                        }
                    }
                }
                // One that was made for more than the music has does no harm.
                (Finish::Dsd { step, .. }, Finish::Dsd { step: new, .. }) if wider && !stays => step.exchange(new.into_filter(), STEP_EXCHANGE),
                _ => {}
            }
        }
        self.step_for_hz = self.step_for_hz.max(front.music.hz);
        (self.parts, self.music) = (front.parts, front.music);
        if other_music && self.edges.is_some() {
            self.soften();
        }
        self.count_pending();
        Ok(())
    }

    /// Sends the lanes' input on its way: through the processes ahead of the filter, and through that.
    fn take_in(&mut self, helper: Option<&Helper>) -> Result<(), String> {
        if self.source_linked.is_empty() {
            return self.run(Job::Feed, helper);
        }
        self.run(Job::Correct, helper)?;
        Self::link(&mut self.source_linked, &mut self.lanes, |l| &mut l.input)?;
        self.run(Job::Filter, helper)
    }

    /// What the decoder and the processes ahead of the filter hold back of the music goes into the filter; the processes are pushed by zeros, at
    /// most `most` in one call: they may do much work for them.
    pub fn push_out(&mut self, most: usize, helper: Option<&Helper>) -> Result<(), String> {
        if self.closed {
            return Ok(());
        }
        if self.pushed.is_none() && self.lanes.iter().any(|l| l.decoder.is_some()) {
            self.lanes.iter_mut().for_each(|l| l.input.clear());
            self.run(Job::Decode { last: true }, helper)?;
            self.take_in(helper)?;
        }
        let done = self.pushed.unwrap_or(0);
        let n = most.min(self.source_delay - done);
        self.pushed = Some(done + n);
        if n > 0 {
            for lane in &mut self.lanes {
                lane.input.clear();
                lane.input.resize(n, 0.0);
            }
            self.take_in(helper)?;
            self.count_pending();
        }
        Ok(())
    }

    pub fn music(&self) -> Music {
        self.music
    }

    /// Pushing has begun: the music that was fed cannot go on.
    pub fn ending(&self) -> bool {
        self.pushed.is_some()
    }
    /// Nothing is held back ahead of the filter any more.
    pub fn pushed_out(&self) -> bool {
        self.closed || self.pushed == Some(self.source_delay)
    }

    /// The processes ahead of the filter forget the music they had.
    fn reset_source(&mut self) {
        for lane in &mut self.lanes {
            lane.source.iter_mut().for_each(|p| p.reset());
            lane.source_lag = self.source_delay;
            if let Some(d) = &mut lane.decoder {
                d.restart();
            }
        }
        (self.marker, self.pushed) = (None, None);
        self.source_linked.iter_mut().for_each(|p| p.reset());
        self.taken = 0;
    }

    pub fn parts(&self) -> &Parts {
        &self.parts
    }

    /// The place in the output of a frame of the source.
    pub fn place(&self, source: u64) -> u64 {
        self.ratio.out(source)
    }
    /// What is played next comes in out of silence, as behind a pause.
    pub fn begin_here(&mut self) {
        self.faded = true;
        self.lanes.iter_mut().for_each(|l| l.fade = Fade::stay(0.0));
    }

    /// The source frames that make about `frames` of the chain's.
    pub fn source_frames(&self, frames: usize) -> usize {
        self.ratio.back(frames as u64) as usize
    }

    /// Runs a job on both lanes. A part that panics ends the play, not the host.
    fn run(&mut self, job: Job, helper: Option<&Helper>) -> Result<(), String> {
        let failed = || "a DSP part failed".to_string();
        if self.lanes.len() != CHANNELS {
            return Err(failed());
        }
        if let Some((h, work)) = helper.and_then(|h| Some((h, h.work.as_ref()?))) {
            let second = self.lanes.pop().ok_or_else(failed)?;
            work.send((second, job)).map_err(|_| failed())?;
            let first = catch_unwind(AssertUnwindSafe(|| self.lanes[0].run(job))).is_ok();
            let second = h.done.recv().ok().flatten().ok_or_else(failed)?;
            self.lanes.push(second);
            if !first {
                return Err(failed());
            }
        } else {
            catch_unwind(AssertUnwindSafe(|| self.lanes.iter_mut().for_each(|l| l.run(job)))).map_err(|_| failed())?;
        }
        if self.lanes.iter().any(|l| l.broken) { Err(failed() + ": it gave a value that is no number, or far beyond full scale") } else { Ok(()) }
    }

    /// Output frames that can be made at once.
    pub fn pending(&self) -> usize {
        self.pending
    }
    /// The filter holds nothing back: all that was fed is made or pending.
    pub fn closed(&self) -> bool {
        self.closed
    }

    /// Takes a block of `track` from its frame `at`: interleaved samples of `source_bits` bits, `channels` 1 or 2.
    pub fn feed(&mut self, samples: &[i32], channels: usize, source_bits: u32, trim_db: f32, track: u32, at: u64, helper: Option<&Helper>) -> Result<(), String> {
        // SOURCE: public | a DAC may play full scale in PCM louder than in DSD: Signalyst, HQPlayer Desktop User Manual 6.3.0 (2026), section
        // 4.2, p. 16, "PCM gain compensation", https://signalyst.com/hqplayer-desktop/
        if self.music.dop {
            if trim_db != 0.0 && self.is_direct() {
                return Err("this track is to be turned down by itself, and DSD that passes untouched cannot be".into());
            }
            self.marker = dop_marker(samples, channels, if at == 0 { None } else { self.marker });
            if self.marker.is_none() {
                return Err("the DSD in this track is damaged: a frame without its marker".into());
            }
        }
        let trim_db = trim_db + self.format_trim_db();
        let gain = gain::from_db(trim_db as f64);
        if self.music.dop {
            for (c, lane) in self.lanes.iter_mut().enumerate() {
                lane.input.clear();
                // The first bit is the highest of the lower 16.
                samples.iter().skip(c % channels).step_by(channels).for_each(|s| lane.input.extend((0..DOP_BITS).rev().map(|bit| if s >> bit & 1 == 1 { gain } else { -gain })));
            }
        } else {
            self.load(samples, channels, source_bits, gain);
        }
        self.enters = false;
        for lane in &mut self.lanes {
            if let Some(recent) = &mut lane.recent {
                recent.push(&lane.input);
            }
        }
        if self.lanes.iter().any(|l| l.decoder.is_some()) {
            self.run(Job::Decode { last: false }, helper)?;
        }
        let before = self.ratio.out(self.taken);
        self.taken += (samples.len() / channels) as u64;
        let frames = (self.ratio.out(self.taken) - before) as usize;
        self.take_in(helper)?;
        let part = Part { kind: Kind::Track, track, pos: self.ratio.out(at), music: 0, frames };
        let own = trim_db == 0.0 && source_bits <= self.parts.output.bits && !self.filtered && self.ringing == 0 && self.parts.output.source_processes.is_empty() && !self.music.dop;
        self.ringing = self.ringing.saturating_sub(frames);
        match self.spans.back_mut() {
            // A sample more or less where the ratio is no whole number.
            Some((p, o)) if p.kind == Kind::Track && p.track == track && *o == own && (p.pos + p.frames as u64).abs_diff(part.pos) <= 1 => p.frames += part.frames,
            _ => self.spans.push_back((part, own)),
        }
        self.closed = false;
        self.count_pending();
        Ok(())
    }

    fn format_trim_db(&self) -> f32 {
        if self.wire.format == engine_sender::Format::PcmS32 { self.parts.output.pcm_trim_db } else { 0.0 }
    }

    /// PCM into the lanes' input.
    fn load(&mut self, samples: &[i32], channels: usize, source_bits: u32, gain: f64) {
        let scale = gain / (1u64 << (source_bits - 1)) as f64;
        for (c, lane) in self.lanes.iter_mut().enumerate() {
            lane.input.clear();
            lane.input.extend(samples.iter().skip(c % channels).step_by(channels).map(|s| *s as f64 * scale));
        }
    }

    // ---- hard edges ----

    /// From now on music that begins or ends a play in the middle of a sound gets a way through the silence beside it. The music stays as it is.
    pub fn soften(&mut self) {
        let edges = Lead::new(self.music.hz, self.ratio.down() as usize);
        for lane in &mut self.lanes {
            // Bits have no way between them and silence but through a modulator, and those of the music pass without one.
            lane.recent = (!self.music.dop).then(|| Kept::new(edges.look()));
        }
        self.edges = Some(edges);
        self.enters &= !self.music.dop;
    }

    /// How many frames of a track that is about to begin are to be looked at first: [`Chain::enter`].
    pub fn enters(&self) -> Option<usize> {
        self.edges.as_ref().filter(|_| self.enters).map(|e| e.look())
    }

    /// Makes the way into the track that begins with these samples, if it needs one. They themselves are fed as ever.
    pub fn enter(&mut self, samples: &[i32], channels: usize, source_bits: u32, trim_db: f32, track: u32, helper: Option<&Helper>) -> Result<(), String> {
        self.enters = false;
        self.load(samples, channels, source_bits, gain::from_db((trim_db + self.format_trim_db()) as f64));
        self.beside(Part { kind: Kind::Idle, track, pos: 0, music: 0, frames: 0 }, true, helper)
    }

    /// The way out of the music fed last, if it needs one, before [`Chain::end`].
    pub fn go_out(&mut self, helper: Option<&Helper>) -> Result<(), String> {
        let (track, pos) = self.spans.back().map_or(self.at, |(p, _)| (p.track, p.pos + if p.kind == Kind::Track { p.frames as u64 } else { 0 }));
        for lane in &mut self.lanes {
            let Some(recent) = &lane.recent else { return Ok(()) };
            lane.input.clear();
            lane.input.extend((recent.begin..recent.end).map(|i| recent.get(i)));
        }
        self.beside(Part { kind: Kind::Idle, track, pos, music: 0, frames: 0 }, false, helper)
    }

    /// Puts leads in place of the music in the lanes' input, and sends them on. The place in the track holds meanwhile.
    fn beside(&mut self, part: Part, before: bool, helper: Option<&Helper>) -> Result<(), String> {
        let Some(edges) = &mut self.edges else { return Ok(()) };
        let mut any = false;
        for lane in &mut self.lanes {
            let lead = if before { edges.ahead_of(lane.input.iter().copied()) } else { edges.behind(lane.input.iter().copied()) };
            any |= lead.is_some();
            lane.input.clear();
            match lead {
                Some(lead) => lane.input.extend_from_slice(lead),
                None => lane.input.resize(edges.len(), 0.0),
            }
        }
        if !any {
            return Ok(());
        }
        let from = self.ratio.out(self.taken);
        self.taken += edges.len() as u64;
        let frames = (self.ratio.out(self.taken) - from) as usize;
        self.take_in(helper)?;
        self.ringing = self.ringing.saturating_sub(frames);
        self.spans.push_back((Part { frames, ..part }, false));
        self.closed = false;
        self.count_pending();
        Ok(())
    }

    /// Frames of a way into the next music that come first.
    pub fn leads(&self) -> usize {
        self.spans.front().filter(|(p, _)| p.kind == Kind::Idle && p.pos == 0).map_or(0, |(p, _)| p.frames)
    }

    /// The music fed so far has ended here: its last samples come out of the filter, and what is fed next begins afresh. To be called until
    /// [`Chain::closed`], with `most` as for [`Chain::push_out`].
    pub fn end(&mut self, most: usize, helper: Option<&Helper>) -> Result<(), String> {
        self.push_out(most, helper)?;
        if !self.pushed_out() {
            return Ok(());
        }
        self.run(Job::End, helper)?;
        self.reset_source();
        self.lanes.iter_mut().filter_map(|l| l.recent.as_mut()).for_each(|r| r.begin = r.end);
        self.closed = true;
        self.count_pending();
        self.sounding &= self.pending > 0;
        Ok(())
    }

    /// Forgets what was fed and not yet made. The next music is `track` from its source frame `from`: faded in, unless that is
    /// its beginning.
    pub fn restart(&mut self, track: u32, from: u64) {
        self.faded = from > 0;
        for l in &mut self.lanes {
            l.filter.restart();
            l.fade = Fade::stay(if from > 0 { 0.0 } else { 1.0 });
        }
        self.reset_source();
        self.lanes.iter_mut().filter_map(|l| l.recent.as_mut()).for_each(|r| r.begin = r.end);
        self.enters = from == 0 && self.edges.is_some() && !self.music.dop;
        self.spans.clear();
        self.ringing = 0;
        self.at = (track, self.ratio.out(from));
        (self.pending, self.sounding, self.closed) = (0, false, true);
        self.past.clear();
        // Numbers of its own: none of them is one that was given out before.
        self.music_at = self.music_at.max(self.music_from) + (self.rate_hz as u64);
        (self.music_from, self.ahead) = (self.music_at, 0);
    }

    fn count_pending(&mut self) {
        self.pending = self.lanes.first().map_or(0, |l| l.filter.ready());
    }

    pub fn level(&self) -> Level {
        self.level
    }
    pub fn set_volume(&mut self, level_db: f32) {
        self.level.volume_db = level_db as f64;
        // In a pattern no block moves it.
        self.lanes.iter_mut().for_each(|l| l.volume.set(self.level, self.rested));
    }
    /// From where down bass and treble follow the volume, and how loud full scale may become with them.
    pub fn set_loudness(&mut self, reference_db: Option<f64>, ceiling_db: f64) {
        (self.level.reference_db, self.level.ceiling_db) = (reference_db, ceiling_db);
        // A plain volume hears nothing of either.
        self.lanes.iter_mut().filter(|l| reference_db.is_some() || l.volume.is_staged()).for_each(|l| l.volume.set(self.level, self.rested));
    }

    /// Both before anything is made: there from the first sample on.
    pub fn start_at(&mut self, level: Level) {
        self.level = level;
        self.lanes.iter_mut().for_each(|l| l.volume.set(level, true));
    }

    /// How loud the next sample can be.
    pub fn now(&self) -> Loud {
        self.in_db(|v| v.now())
    }
    /// At least the loudest of the samples to come, unless another level is set. What stands behind the volume still has some that were made
    /// before.
    pub fn coming(&self) -> Loud {
        self.in_db(|v| v.coming()).or(self.held()).or(if self.crossing() { self.old_loud } else { Loud::SILENT })
    }
    fn held(&self) -> Loud {
        self.held.iter().fold(Loud::SILENT, |loud, h| loud.or(h.1))
    }
    /// The level itself where the gain has arrived.
    fn in_db(&self, of: impl Fn(&Volume) -> Loudest) -> Loud {
        let level_db = self.level.volume_db as f32;
        let at_level = gain::from_db(self.level.volume_db);
        let db = |gain: f64| if gain == at_level { level_db } else { (20.0 * gain.log10()) as f32 };
        self.lanes.first().map_or(Loud::plain(level_db), |l| {
            let x = of(&l.volume);
            Loud { gain_db: db(x.gain), most_db: db(x.most) }
        })
    }
    /// Frames of silence it takes until nothing is left of what the volume adds to the music. Cut off, that would click.
    pub fn ringing_out(&self) -> usize {
        self.lanes.first().map_or(0, |l| ((l.volume.tail_s() * self.rate_hz as f64) as usize).saturating_sub(self.silent))
    }

    /// At most `most` frames that are ready and alike: all of them the track's own samples, or none. So the dither does not reach into
    /// a track that needs none.
    pub fn next_run(&self, most: usize) -> usize {
        let own = self.spans.front().is_some_and(|s| s.1);
        let alike: usize = self.spans.iter().take_while(|s| s.1 == own).map(|s| s.0.frames).sum();
        alike.min(self.pending).min(most)
    }

    /// The music's own bits go out.
    fn is_direct(&self) -> bool {
        self.parts.is_direct(self.music)
    }

    fn fade_to(&mut self, gain: f64, frames: usize) {
        self.lanes.iter_mut().for_each(|l| l.fade.go(gain, frames));
    }

    /// `frames` of music (at most [`Chain::pending`]).
    pub fn play(&mut self, frames: usize, out: &mut Made, helper: Option<&Helper>) -> Result<(), String> {
        if self.faded {
            self.faded = false;
            self.fade_to(1.0, (self.rate_hz as f64 * FADE_S) as usize);
        }
        self.make(frames, None, false, out, helper)?;
        self.sounding = !(self.closed && self.pending == 0);
        Ok(())
    }

    /// Before silence: when music is under way, its next moment (or what there is of it), turned down to nothing on the way. That takes what
    /// the filter holds back for a change.
    pub fn play_out(&mut self, out: &mut Made, helper: Option<&Helper>) -> Result<(), String> {
        let made = self.lanes.first().map_or(0, |l| l.filter.made());
        // Bits cannot be turned down.
        self.sounding &= !self.is_direct();
        let frames = if self.sounding { made.min((self.rate_hz as f64 * FADE_S) as usize) } else { 0 };
        if self.sounding {
            self.faded = true;
            self.fade_to(0.0, frames);
        }
        self.sounding = false;
        self.make(frames, None, false, out, helper)
    }

    fn quiet(&self, kind: Kind, frames: usize) -> Part {
        Part { kind, track: self.at.0, pos: self.at.1, music: self.music_at + self.ahead as u64, frames }
    }

    /// Silence of a kind, in which the position holds.
    pub fn silence(&mut self, kind: Kind, frames: usize, out: &mut Made, helper: Option<&Helper>) -> Result<(), String> {
        self.make(0, Some(self.quiet(kind, frames)), false, out, helper)
    }

    /// Before a pattern that no part of the chain makes: what the processes and the step to DSD hold, and the quiet end of the bits. What comes
    /// behind the pattern begins like a stream.
    pub fn rest(&mut self, out: &mut Made, helper: Option<&Helper>) -> Result<(), String> {
        self.make(0, Some(self.quiet(Kind::Paused, self.delay)), true, out, helper)?;
        for lane in &mut self.lanes {
            lane.volume.rest();
            lane.processes.iter_mut().for_each(|p| p.reset());
            lane.lag = self.delay;
            if let Finish::Dsd { step, modulator, frame_bytes, late, moments, skip, .. } = &mut lane.finish {
                step.restart();
                *skip = 0;
                if let Some(m) = modulator {
                    m.reset();
                    *late = m.delay() / 8 / *frame_bytes * *frame_bytes;
                }
                if let Some((moments, again)) = moments.as_mut().zip(lane.again.as_ref()) {
                    moments.begin(self.out, again.kept.end);
                }
            }
        }
        self.linked.iter_mut().for_each(|p| p.reset());
        self.inside.clear();
        (self.left, self.made, self.untouched, self.rested) = (0, 0, 0, true);
        Ok(())
    }

    /// The wire's own silence for a pause. It costs nothing.
    pub fn pattern(&mut self, frames: usize, out: &mut Made) {
        let frame_hz = |n: u64| n * self.wire.frame_hz as u64 / self.rate_hz as u64;
        let frames = frame_hz(frames as u64) as usize;
        self.packed.resize(frames * CHANNELS * 4, 0);
        self.wire.format.fill_silence(&mut self.packed);
        out.words.clear();
        out.words.extend(words(&self.packed));
        out.parts.clear();
        out.parts.push(Part { pos: frame_hz(self.at.1), ..self.quiet(Kind::Paused, frames) });
        self.count_out(out);
        let end = self.frame_of(self.out);
        for lane in &mut self.lanes {
            match (&mut lane.finish, &mut lane.again) {
                (Finish::Pcm { .. }, Some(a)) => a.kept.fill(end),
                (Finish::Dsd { moments: Some(m), .. }, Some(_)) => m.now.wire = self.out,
                _ => {}
            }
        }
        out.loud = self.now();
    }
    pub fn rested(&self) -> bool {
        self.rested
    }

    /// What the processes and the step to DSD still hold of the music: the last block of a stream. Empty when they hold nothing.
    pub fn tail(&mut self, out: &mut Made, helper: Option<&Helper>) -> Result<(), String> {
        let frames = self.delay;
        self.make(0, Some(Part { track: 0, pos: 0, ..self.quiet(Kind::Idle, frames) }), true, out, helper)
    }

    /// Frames of silence after which the words rest at zero. 0 unless a shaper adds a constant to the music, which it lets go of slowly. Never more
    /// than a second, whatever the part says.
    pub fn settle(&self) -> usize {
        let of = |l: &Box<Lane>| if let Finish::Pcm { quantiser, leaving, .. } = &l.finish { leaving.iter().map(|l| l.left).fold(quantiser.settle(), usize::max) } else { 0 };
        self.lanes.iter().map(of).max().unwrap_or(0).min(self.rate_hz as usize)
    }

    fn make(&mut self, audio: usize, quiet: Option<Part>, last: bool, out: &mut Made, helper: Option<&Helper>) -> Result<(), String> {
        out.words.clear();
        out.parts.clear();
        let silence = quiet.map_or(0, |q| q.frames);
        self.rested &= audio + silence == 0;
        self.silent = if audio > 0 { silence } else { self.silent.saturating_add(silence) };
        let still = |l: &Box<Lane>| l.volume.is_unity() && (audio == 0 || l.fade.is_unity());
        let mut own = self.lanes.iter().all(still) && (audio > 0 || !self.filtered);
        let mut left = audio;
        while left > 0 {
            let Some((p, o)) = self.spans.front_mut() else { return Err("the chain lost count".into()) };
            let n = left.min(p.frames);
            own &= *o;
            let taken = Part { music: self.music_at, ..p.split(n) };
            if self.ear.is_some() {
                self.past.push_back((taken, *o));
            }
            self.music_at += n as u64;
            self.at = (taken.track, taken.pos + if taken.kind == Kind::Track { n as u64 } else { 0 });
            self.inside.push_back(taken);
            left -= n;
            if p.frames == 0 {
                self.spans.pop_front();
            }
        }
        self.inside.extend(quiet.filter(|q| q.frames > 0));
        let (total, crossed) = (audio + silence, self.crossing());
        self.untouched = if own { self.untouched.saturating_add(total) } else { 0 };
        // Untouched as far back as the oldest frame that leaves now.
        let exact = self.untouched >= self.inside.iter().map(|p| p.frames).sum();
        if self.linked.is_empty() {
            self.run(Job::Make { audio, silence, exact, last }, helper)?;
        } else {
            self.run(Job::Level { audio, silence }, helper)?;
            Self::link(&mut self.linked, &mut self.lanes, |l| &mut l.block)?;
            self.run(Job::Finish { exact, last }, helper)?;
        }
        self.count_pending();
        self.collect(last, out);
        self.count_out(out);
        // While a change crosses over, both of its sides are in the block.
        let made = self.in_db(|v| v.made());
        self.hold(total, if crossed { made.or(self.old_loud) } else { made });
        // Any of these can be in the block: a filter also gives something of a sample before its time.
        out.loud = self.held();
        if last {
            self.held.clear();
        }
        self.let_go_of_held();
        self.forget_past();
        Ok(())
    }

    /// So many frames more stand behind the volume, that loud.
    fn hold(&mut self, frames: usize, loud: Loud) {
        let full = self.held.len() == HELD;
        match self.held.back_mut() {
            Some(h) if h.1 == loud => h.0 += frames,
            // No room for another run, and no memory is asked for here: the last one grows, with the louder of both.
            Some(h) if full => *h = (h.0 + frames, h.1.or(loud)),
            _ => self.held.push_back((frames, loud)),
        }
    }
    /// Runs of which nothing stands behind the volume any more are forgotten.
    fn let_go_of_held(&mut self) {
        let (inside, mut later) = (self.after + self.inside.iter().map(|p| p.frames).sum::<usize>(), self.held.iter().map(|h| h.0).sum::<usize>());
        while let Some(h) = self.held.front().filter(|h| later - h.0 >= inside) {
            later -= h.0;
            self.held.pop_front();
        }
    }

    fn count_out(&mut self, out: &mut Made) {
        out.first = self.out;
        self.out += (out.words.len() / CHANNELS) as u64;
    }

    // ---- making anew what was made ----

    /// From now on what waits can be changed. `false`: with this chain it cannot, and nothing is kept.
    pub fn keep(&mut self) -> bool {
        // Bits of the music's own cannot be crossed over, and a signal that is at the rate of the bits all along takes too much room.
        // SOURCE: own | up to DSD64 as it comes: 2 x 32 MB
        if self.is_direct() || self.lifts() || self.rate_hz > 3_100_000 || !self.lanes.iter_mut().all(|l| l.finish.keep(&self.wire, self.rate_hz)) {
            return false;
        }
        let frames = |s: f64| (self.rate_hz as f64 * s) as usize;
        let ear = Ear::new(self.rate_hz);
        for lane in &mut self.lanes {
            lane.filter.keep(frames(KEEP_S + WARM_S));
            let (mut old, mut lay) = (Vec::new(), Vec::new());
            old.reserve_exact(frames(KEEP_S));
            lay.reserve_exact(frames(KEEP_S));
            lane.again = Some(Again { kept: Kept::new(frames(KEEP_S)), old, old_from: 0, whole: false, lay, wait: 0, done: 0, len: 0 });
        }
        self.past.reserve(1024);
        self.ear = Some(ear);
        true
    }

    /// The shaper adds a constant to the music, which comes and goes slowly. It cannot be taken back to where it was, and the constant would make a step.
    fn lifts(&self) -> bool {
        self.lanes.iter().any(|l| l.finish.lifts())
    }
    /// From here on nothing is kept any more, and changes are made behind the buffer. Not while one is under way.
    pub fn keep_no_more(&mut self) {
        (self.ear, self.old_loud) = (None, Loud::SILENT);
        self.past.clear();
        for lane in &mut self.lanes {
            lane.again = None;
            if let Finish::Dsd { moments, .. } = &mut lane.finish {
                *moments = None;
            }
        }
    }

    /// A change is under way.
    pub fn crossing(&self) -> bool {
        self.lanes.first().and_then(|l| l.again.as_ref()).is_some_and(|a| a.done < a.wait + a.len)
    }

    fn forget_past(&mut self) {
        let most = (self.rate_hz as f64 * (KEEP_S + WARM_S)) as u64;
        while self.past.front().is_some_and(|(p, _)| p.music + p.frames as u64 + most < self.music_at) {
            self.past.pop_front();
        }
    }

    /// The chain's frame that belongs to a frame of the wire. Only those the wire's frame begins with count: see [`Chain::unit`].
    fn frame_of(&self, wire: u64) -> u64 {
        wire * self.rate_hz as u64 / self.wire.frame_hz as u64
    }
    /// The first frame of the wire from `at` on at which a change can begin: any in PCM, in DSD one with a moment of the modulator. `None`: none so far.
    pub fn point(&self, at: u64) -> Option<u64> {
        match &self.lanes.first()?.finish {
            Finish::Dsd { moments, .. } => moments.as_ref()?.point(at),
            _ => Some(at),
        }
    }
    /// How many frames of the wire are settled already when a change begins: the modulator has their music and still decides on the bits.
    pub fn settled(&self) -> u64 {
        match self.lanes.first().map(|l| &l.finish) {
            Some(Finish::Dsd { moments: Some(m), .. }) => m.late / m.frame,
            _ => 0,
        }
    }
    /// The first frame of the wire behind the last change. Two at once would multiply their curves: that is a sharper one, and it could be heard.
    pub fn changed_until(&self) -> u64 {
        self.recent[7].until
    }
    /// The number of the music frame that is `frames` of the wire into a part.
    pub fn music_in(&self, part: &Part, frames: u64) -> u64 {
        if part.kind == Kind::Track { part.music + self.frame_of(frames) } else { part.music }
    }

    /// Goes back to the wire's frame `at`, a [`Chain::point`]: what was made from there on is what the change crosses over from. `there`: what the frame is part of,
    /// from it on. Without a point the chain begins anew there. `lay`: how loud that is, up to [`Chain::replaces`].
    pub fn leave(&mut self, at: u64, there: Part, lay: Loud) {
        let from = self.frame_of(at);
        let mut goes_on = true;
        // Nothing of the last change has gone out yet: this one takes its place, over from what was there before both. One behind the other they would
        // multiply their curves to a sharper one.
        let instead = self.replaces(at).is_some();
        self.was = (self.level, self.old_loud);
        self.was_held.clear();
        self.was_held.extend(self.held.drain(..));
        self.old_loud = if instead { self.old_loud.or(lay) } else { lay };
        for lane in &mut self.lanes {
            let Some(a) = &mut lane.again else { continue };
            let (from, same) = lane.finish.go_back(at, &a.kept).unwrap_or((from, true));
            goes_on &= same;
            a.lay.clear();
            a.lay.extend((from..a.kept.end).map(|i| a.kept.get(i)));
            if instead {
                let ahead = a.old_from.saturating_sub(from) as usize;
                a.old.splice(..0, a.lay[..ahead.min(a.lay.len())].iter().copied());
            } else {
                a.old.clear();
                a.old.extend_from_slice(&a.lay);
            }
            (a.old_from, a.whole) = (from, true);
            (a.wait, a.done, a.len) = (0, 0, 0);
            a.kept.cut(from);
            lane.processes.iter_mut().for_each(|p| p.reset());
            lane.lag = self.delay;
            // A filter's own samples pass as they are again, if nothing has touched them since. Bass and treble forget the music they had.
            lane.volume.rest();
            lane.volume.set(self.level, true);
        }
        self.linked.iter_mut().for_each(|p| p.reset());
        self.inside.clear();
        (self.left, self.made) = (0, 0);
        let settled = self.frame_of(self.settled()) as usize;
        if settled > 0 && goes_on {
            self.inside.push_back(Part { pos: self.frame_of(there.pos), frames: settled, ..there });
            self.hold(settled, self.old_loud);
        }
        self.silent = 0;
        self.was_recent = self.recent;
        if !instead {
            self.recent.rotate_left(1);
        }
        self.recent[7] = Change { from: at, until: at, share: 0.0 };
        // In the middle of a pattern it is as at rest: nothing needs to be brought to its end first.
        self.rested = matches!(self.lanes.first().map(|l| &l.finish), Some(Finish::Dsd { moments: Some(m), .. }) if !goes_on && m.now.pattern.is_some());
        (self.out, self.untouched, self.sounding, self.faded) = (at, 0, false, false);
    }

    /// The frame at which the last change began, if one that begins at `at` takes its place: from there on nothing of what lies in the ring is heard.
    pub fn replaces(&self, at: u64) -> Option<u64> {
        let from = self.recent[7].from;
        (at <= from && self.lanes.iter().all(|l| l.again.as_ref().is_some_and(|a| a.whole))).then_some(from)
    }

    /// The change at the frame `at` came too late: everything waits as it did before [`Chain::leave`]. The next one begins anew.
    pub fn undo(&mut self, at: u64) {
        for lane in &mut self.lanes {
            let Some(a) = &mut lane.again else { continue };
            a.kept.cut(a.old_from);
            a.kept.push(&a.lay);
            std::mem::swap(&mut a.old, &mut a.lay);
            a.whole = true;
            (a.wait, a.done, a.len) = (0, 0, 0);
            lane.finish.come_back(at);
        }
        (self.level, self.old_loud) = self.was;
        self.held.clear();
        self.held.extend(self.was_held.drain(..));
        self.recent = self.was_recent;
    }
    /// What follows begins behind silence: there is nothing to cross over from.
    pub fn from_silence(&mut self) {
        for a in self.lanes.iter_mut().filter_map(|l| l.again.as_mut()) {
            a.old.clear();
            a.whole = false;
        }
        self.old_loud = Loud::SILENT;
    }

    /// The music goes on with its frame `to`, as numbered in the parts: back, or ahead again, for which there may be too little of it yet: then
    /// [`Chain::skip_ahead`] does the rest. No further back than to the last restart.
    pub fn wind(&mut self, to: u64) {
        let to = to.max(self.music_from);
        self.ahead = 0;
        if to < self.music_at {
            let least = self.lanes.iter().map(|l| l.filter.used()).min().unwrap_or(0);
            let mut n = ((self.music_at - to) as usize).min(least);
            for lane in &mut self.lanes {
                lane.filter.back(n);
            }
            self.music_at -= n as u64;
            while n > 0 {
                let Some((mut p, own)) = self.past.pop_back() else { break };
                let k = n.min(p.frames);
                let front = p.split(p.frames - k);
                if front.frames > 0 {
                    self.past.push_back((front, own));
                }
                n -= k;
                match self.spans.front_mut() {
                    Some((next, o)) if next.track == p.track && *o == own && p.pos + k as u64 == next.pos => (next.pos, next.music, next.frames) = (p.pos, p.music, next.frames + k),
                    _ => self.spans.push_front((p, own)),
                }
                self.at = (p.track, p.pos);
            }
        } else {
            self.ahead = (to - self.music_at) as usize;
            self.skip_ahead();
        }
        self.count_pending();
    }

    /// The same, back only; how many frames that was.
    pub fn wind_to(&mut self, to: u64) -> usize {
        let before = self.music_at;
        self.wind(to);
        (before - self.music_at) as usize
    }
    /// What comes next is the beginning of a track.
    pub fn begins(&self) -> bool {
        self.spans.front().is_some_and(|(p, _)| p.pos == 0)
    }
    /// The last frame made was music, and it goes on.
    pub fn sounds_on(&self) -> bool {
        self.sounding
    }
    pub fn hush(&mut self) {
        self.sounding = false;
    }

    /// Leaves out the next `n` frames of music, or as many as are ready; how many.
    fn pass_over(&mut self, n: usize) -> usize {
        self.count_pending();
        let n = n.min(self.pending);
        for lane in &mut self.lanes {
            lane.filter.take(n);
        }
        let mut left = n;
        while left > 0 {
            let Some((p, own)) = self.spans.front_mut() else { break };
            let k = left.min(p.frames);
            let taken = Part { music: self.music_at, ..p.split(k) };
            self.past.push_back((taken, *own));
            self.music_at += k as u64;
            self.at = (taken.track, taken.pos + if taken.kind == Kind::Track { k as u64 } else { 0 });
            left -= k;
            if p.frames == 0 {
                self.spans.pop_front();
            }
        }
        self.count_pending();
        n
    }

    /// Begins anew at the frame `to` of a track, in the chain's frames. The filter gets some music ahead of it, so that it has rung in, and everything lies
    /// where it would lie had the track run through. Returns the source frame to feed from; [`Chain::skip_ahead`] when that is done.
    pub fn restart_at(&mut self, track: u32, to: u64) -> u64 {
        let ahead = (self.music.hz as f64 * AHEAD_S) as u64;
        // A source frame that lies on an output frame.
        let from = self.ratio.back(to).saturating_sub(ahead) / self.ratio.down() * self.ratio.down();
        self.restart(track, from);
        self.enters &= to == 0;
        (self.faded, self.ahead) = (false, (to - self.ratio.out(from)) as usize);
        self.at = (track, to);
        self.music_from += self.ahead as u64;
        from
    }
    /// Leaves out what [`Chain::restart_at`] wanted ahead, or [`Chain::wind`], as far as it is there. `true`: the next frame is the one asked for.
    pub fn skip_ahead(&mut self) -> bool {
        if self.ahead > 0 {
            self.ahead -= self.pass_over(self.ahead);
        }
        self.ahead == 0
    }
    /// The frame of the chain that a source frame makes.
    pub fn frame_from(&self, source: u64) -> u64 {
        self.ratio.out(source)
    }
    /// A place in the wire's frames as one in the chain's.
    pub fn place_of(&self, wire: u64) -> u64 {
        self.frame_of(wire)
    }

    /// The old stays for as long as the change can wait for it: the way begins so late that it ends `frames` from here.
    pub fn end_the_way(&mut self, frames: usize) {
        self.lanes.iter_mut().filter_map(|l| l.again.as_mut()).for_each(|a| a.wait = frames.saturating_sub(a.len));
    }
    /// From here on the music is heard.
    pub fn let_through(&mut self) {
        self.lanes.iter_mut().for_each(|l| l.fade = Fade::stay(1.0));
    }

    /// The level from the next frame on, bass and treble with it. What it was before is in the old, and the crossing goes over.
    pub fn level_from_here(&mut self, level: Level) {
        self.start_at(level);
    }
    /// For music that nobody hears: no crossing is needed.
    pub fn set_level(&mut self, level: Level) {
        self.level = level;
        self.lanes.iter_mut().for_each(|l| l.volume.set(level, self.rested));
    }

    /// Everything is in place behind [`Chain::leave`]: the processes find their state in the music just ahead, and the crossing is set. `to_silence`: the music
    /// goes on by its count, but is not heard. `meets`: it is other music than before. Returns how many frames the change takes.
    pub fn arrive(&mut self, to_silence: bool, meets: bool, helper: Option<&Helper>) -> Result<usize, String> {
        let frames = |s: f64| (self.rate_hz as f64 * s) as usize;
        let (span, most, meet) = (frames(dsp_change::LONGEST_S), frames(WARM_S), frames(MEET_S));
        let warm = if self.delay == 0 && self.linked.is_empty() && self.lanes.iter().all(|l| l.processes.is_empty() && !l.volume.is_staged()) { 0 } else { most.min(self.lanes.iter().map(|l| l.filter.used()).min().unwrap_or(0)) };
        if warm > 0 {
            for lane in &mut self.lanes {
                lane.filter.back(warm);
                lane.fade = Fade::stay(1.0);
            }
            self.run(Job::Level { audio: warm, silence: 0 }, helper)?;
            if !self.linked.is_empty() {
                Self::link(&mut self.linked, &mut self.lanes, |l| &mut l.block)?;
            }
            self.hold(warm, self.in_db(|v| v.made()));
            self.let_go_of_held();
        }
        let fade = if to_silence { 0.0 } else { 1.0 };
        // A track that begins after silence begins as it is.
        let (begins, leads) = (self.begins(), self.leads());
        let Some(ear) = &mut self.ear else { return Ok(0) };
        ear.clear();
        let mut silent = true;
        for lane in &mut self.lanes {
            lane.fade = Fade::stay(fade);
            let Some(a) = &lane.again else { continue };
            let staged = lane.volume.is_staged();
            let gain = if staged { fade } else { lane.volume.now().gain * fade };
            if staged {
                // What bass and treble make of the music is a part of the difference. They hear it ahead of time, and then find their state once more.
                if !to_silence {
                    lane.block.clear();
                    lane.block.extend_from_slice(lane.filter.peek(span));
                    lane.volume.process(&mut lane.block);
                }
                lane.volume.rest();
                lane.volume.set(self.level, true);
            }
            let new = if staged && !to_silence { &lane.block[..] } else { lane.filter.peek(span) };
            silent &= a.old.iter().take(span).all(|x| x.abs() < 1e-9);
            ear.hear(span, |i| a.old.get(i).copied().unwrap_or(0.0) - new.get(i).copied().unwrap_or(0.0) * gain);
            if staged && !to_silence {
                lane.filter.back(warm);
                lane.block.clear();
                lane.block.extend_from_slice(lane.filter.take(warm));
                lane.volume.process(&mut lane.block);
            }
        }
        let waiting = self.lanes.first().and_then(|l| l.again.as_ref()).map_or(0, |a| a.old.len());
        // The beginning itself is heard whole.
        let waiting = if leads > 0 { waiting.min(leads) } else { waiting };
        let at = self.recent[7].from;
        let spent = self.recent[..7].iter().map(|c| c.share * left_of(at.saturating_sub(c.from) as f64 / self.wire.frame_hz as f64)).sum();
        let (length, share) = ear.length(spent);
        let len = match () {
            _ if silent && (begins || to_silence) => 0,
            _ if silent => length,
            _ if meets => length.max(meet).min(waiting),
            _ => length.min(waiting),
        };
        let until = at + self.settled() + (len as u64 * self.wire.frame_hz as u64).div_ceil(self.rate_hz as u64);
        let c = &mut self.recent[7];
        (c.share, c.until) = (c.share.max(share), c.until.max(until));
        self.lanes.iter_mut().for_each(|l| l.again.iter_mut().for_each(|a| (a.wait, a.done, a.len) = (0, 0, len)));
        Ok(len)
    }

    /// Music that is counted and not heard, while the old is turned down over it.
    pub fn play_unheard(&mut self, frames: usize, out: &mut Made, helper: Option<&Helper>) -> Result<(), String> {
        self.make(frames, None, false, out, helper)
    }

    /// The processes that see both lanes' blocks, the ones that `of` names.
    fn link(linked: &mut [Box<dyn LinkedProcess>], lanes: &mut [Box<Lane>], of: fn(&mut Lane) -> &mut Vec<f64>) -> Result<(), String> {
        let [l, r] = lanes else { return Err("a DSP part failed".into()) };
        let (l, r) = (of(l), of(r));
        catch_unwind(AssertUnwindSafe(|| linked.iter_mut().for_each(|p| p.process(&mut [&mut l[..], &mut r[..]])))).map_err(|_| "a DSP part failed".to_string())
    }

    /// What the lanes made, as words of the wire, and what each run of them is.
    fn collect(&mut self, last: bool, out: &mut Made) {
        match (&self.lanes[0].finish, &self.lanes[1].finish) {
            (Finish::Pcm { words: l, .. }, Finish::Pcm { words: r, .. }) => {
                out.words.extend(l.iter().zip(r).flat_map(|(l, r)| [*l, *r]));
                move_parts(&mut self.inside, l.len(), |p| out.parts.push(p));
            }
            (Finish::Dsd { bytes: l, frame_bytes, .. }, Finish::Dsd { bytes: r, .. }) => {
                let frames = l.len() / frame_bytes;
                self.packed.resize(frames * CHANNELS * 4, 0);
                self.wire.format.pack_dsd(l, r, &mut self.packed);
                out.words.extend(words(&self.packed));
                // The same stretch of time counted in the chain's frames and in the wire's, from the start of the stream, so that
                // nothing adds up.
                let (rate, frame) = (self.rate_hz as u64, self.wire.frame_hz as u64);
                let to_wire = |n: u64| n * frame / rate;
                let mut edge = self.made;
                self.made += frames as u64;
                let n = if last {
                    // All but the silence that pushed the last music out of the processes.
                    self.inside.iter().map(|p| p.frames).sum::<usize>().saturating_sub(self.delay)
                } else {
                    (self.made * rate / frame - self.left) as usize
                };
                let left = &mut self.left;
                move_parts(&mut self.inside, n, |p| {
                    *left += p.frames as u64;
                    let end = to_wire(*left);
                    out.parts.push(Part { pos: to_wire(p.pos), frames: (end - edge) as usize, ..p });
                    edge = end;
                });
                // Less than a frame can be missing, or the silence at the end of the stream.
                if let Some(p) = out.parts.last_mut() {
                    p.frames += self.made.saturating_sub(edge) as usize;
                }
                out.parts.retain(|p| p.frames > 0);
            }
            _ => {}
        }
    }
}
