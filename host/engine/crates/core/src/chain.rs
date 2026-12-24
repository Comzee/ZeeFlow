// SPDX-License-Identifier: MIT
//! The DSP chain of one stream: decoded samples in, the DAC's 32-bit words out.
//!
//! ```text
//! track samples x trim -> filter -> [pending] -> volume -> fade -> processes -> quantiser -> words
//!                         (feed)                 (make)
//! ```
//!
//! The chain is made of two *lanes*, one per channel, and the same work is done on both; the second one can run on a thread
//! of its own. A mono track goes into both. Only a process that needs both channels at once, such as a limiter with one gain for
//! the two, makes the lanes meet, behind their own processes and before the quantiser.
//!
//! **Delays are taken off.** A filter and a limiter give their first true sample late. The chain drops that many samples at
//! the start and fetches the tail at the end, so a track of N samples makes exactly N x ratio frames, and the first frame of
//! the output is the first of the music.
//!
//! **Every frame knows what it is.** The chain keeps a list of what lies in `pending` and in the processes, and hands out
//! each block with its [`Part`]s: this track from this position, or silence and why.
//!
//! **Untouched means untouched.** Without a filter, at 0 dB, untrimmed and with a word length that holds the source's, the
//! quantiser only rounds, and rounding a whole number changes nothing: bit for bit the track, whatever dither is configured.

use crate::choice::{Dsd, Parts, Wire};
use crate::ring::Kind;
use dsp_api::registry::Setup;
use dsp_api::{LinkedProcess, Modulator, Process, Quantiser, Resampler};
use dsp_basic::gain::{self, Gain};
use dsp_basic::quantise::{Dither, Reducer};
use std::collections::VecDeque;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::thread::JoinHandle;

pub(crate) const CHANNELS: usize = 2;
/// How long a change of volume takes, and a fade before and after silence.
const VOLUME_RAMP_S: f64 = 0.02;
const FADE_S: f64 = 0.01;

/// A run of frames that are the same thing. `pos` is the place in the track in OUTPUT frames, held in silence.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Part {
    pub kind: Kind,
    pub track: u32,
    pub pos: u64,
    pub frames: usize,
}

impl Part {
    /// Cuts `n` frames off the front.
    fn split(&mut self, n: usize) -> Part {
        let front = Part { frames: n, ..*self };
        self.frames -= n;
        if self.kind == Kind::Track {
            self.pos += n as u64;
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

/// A resampler whose output is exactly `ratio` samples for each one fed: its delay is taken off, its tail cut to length.
struct Exact {
    /// `None`: what goes in comes out.
    filter: Option<Box<dyn Resampler>>,
    ratio: usize,
    raw: Vec<f64>,
    /// Samples taken and samples given since the last reset or end, and what is still to drop.
    taken: u64,
    given: u64,
    skip: usize,
}

impl Exact {
    fn new(filter: Option<Box<dyn Resampler>>, ratio: usize) -> Exact {
        let mut e = Exact { filter, ratio, raw: Vec::new(), taken: 0, given: 0, skip: 0 };
        e.restart();
        e
    }

    fn restart(&mut self) {
        let delay = self.filter.as_mut().map_or(0, |f| {
            f.reset();
            f.delay().round() as usize
        });
        (self.taken, self.given, self.skip) = (0, 0, delay);
    }

    fn feed(&mut self, input: &[f64], out: &mut Vec<f64>) {
        self.taken += input.len() as u64;
        self.raw.clear();
        match &mut self.filter {
            Some(f) => f.process(input, &mut self.raw),
            None => self.raw.extend_from_slice(input),
        }
        self.keep(out);
    }

    fn keep(&mut self, out: &mut Vec<f64>) {
        let drop = self.skip.min(self.raw.len());
        self.skip -= drop;
        out.extend_from_slice(&self.raw[drop..]);
        self.given += (self.raw.len() - drop) as u64;
    }

    /// Everything fed so far is then in `out`, to the sample, and the next begins afresh.
    fn end(&mut self, out: &mut Vec<f64>) {
        self.raw.clear();
        if let Some(f) = &mut self.filter {
            f.flush(&mut self.raw);
        }
        self.keep(out);
        // The tail behind the last sample's own place goes; a filter without enough of one is made up with zeros.
        let len = out.len() as u64 + self.taken * self.ratio as u64 - self.given;
        out.resize(len as usize, 0.0);
        self.restart();
    }
}

/// How a lane ends: words for the DAC, or DSD bits.
enum Finish {
    Pcm { quantiser: Box<dyn Quantiser>, round: Reducer, words: Vec<i32> },
    /// `late`: bytes still to drop at the start, which the modulator gives before the first of the music. `ending`: bytes behind the last of
    /// it, in which the noise is led to its balance, so that the stream ends without a click.
    Dsd { step: Exact, modulator: Box<dyn Modulator>, fast: Vec<f64>, bytes: Vec<u8>, frame_bytes: usize, late: usize, dsd_hz: u32, ending: usize },
}

struct Lane {
    filter: Exact,
    input: Vec<f64>,
    pending: Vec<f64>,
    head: usize,
    volume: Gain,
    fade: Gain,
    processes: Vec<Box<dyn Process>>,
    /// Frames the processes still hold back at the start of the stream.
    lag: usize,
    finish: Finish,
    block: Vec<f64>,
}

#[derive(Clone, Copy)]
enum Job {
    /// Runs `input` through the filter into `pending`.
    Feed,
    /// Fetches the filter's tail: everything fed so far is then in `pending`, to the sample.
    End,
    /// Takes `audio` frames from `pending`, then `silence` zeros, and finishes them. `last`: nothing follows in this stream.
    Make { audio: usize, silence: usize, exact: bool, last: bool },
    /// The two halves of `Make`, for a chain in which something happens to both lanes' blocks in between.
    Level { audio: usize, silence: usize },
    Finish { exact: bool, last: bool },
}

impl Lane {
    fn restart(&mut self) {
        self.filter.restart();
        self.pending.clear();
        self.head = 0;
    }

    fn run(&mut self, job: Job) {
        match job {
            Job::Feed => self.filter.feed(&self.input, &mut self.pending),
            Job::End => self.filter.end(&mut self.pending),
            Job::Make { audio, silence, exact, last } => {
                self.run(Job::Level { audio, silence });
                self.run(Job::Finish { exact, last });
            }
            Job::Level { audio, silence } => {
                self.block.clear();
                self.block.extend_from_slice(&self.pending[self.head..self.head + audio]);
                self.head += audio;
                if self.head * 2 > self.pending.len() {
                    self.pending.drain(..self.head);
                    self.head = 0;
                }
                self.fade.process(&mut self.block);
                self.block.resize(audio + silence, 0.0);
                self.volume.process(&mut self.block);
                for p in &mut self.processes {
                    p.process(&mut self.block);
                }
            }
            Job::Finish { exact, last } => {
                let late = self.lag.min(self.block.len());
                self.lag -= late;
                self.finish.run(&self.block[late..], exact, last);
            }
        }
    }
}

impl Finish {
    fn run(&mut self, ready: &[f64], exact: bool, last: bool) {
        match self {
            Finish::Pcm { quantiser, round, words } => {
                words.resize(ready.len(), 0);
                if exact { round.process(ready, words) } else { quantiser.process(ready, words) }
            }
            Finish::Dsd { step, modulator, fast, bytes, frame_bytes, late, dsd_hz, ending } => {
                step.feed(ready, fast);
                let frame = *frame_bytes * 8;
                if last {
                    step.end(fast);
                    // The last frame is made whole with silence.
                    fast.resize(fast.len().next_multiple_of(frame), 0.0);
                    // And more of it pushes out what the modulator holds back.
                    fast.resize(fast.len() + modulator.delay() / frame * frame, 0.0);
                }
                let whole = fast.len() / frame * frame;
                bytes.resize(whole / 8, 0);
                modulator.process(&fast[..whole], bytes);
                let early = (*late).min(bytes.len());
                *late -= early;
                bytes.drain(..early);
                fast.drain(..whole);
                if last {
                    let music = bytes.len();
                    bytes.resize(music + *ending, 0);
                    dsp_seam::end_dsd(modulator.as_mut(), *dsd_hz, &mut bytes[music..]);
                }
            }
        }
    }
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
    pub applied_db: f32,
}

pub(crate) struct Chain {
    /// Both lanes, except while the helper has the second. Fewer than two for good after a DSP part panicked.
    lanes: Vec<Box<Lane>>,
    linked: Vec<Box<dyn LinkedProcess>>,
    pub ratio: usize,
    /// The rate behind the filter: everything here counts its frames, up to the volume and the processes.
    pub rate_hz: u32,
    /// How it goes out. In PCM its frames are the same ones.
    pub wire: Wire,
    delay: usize,
    filtered: bool,
    /// What lies in `pending`, and whether its samples are the source's own (no trim, and a word length that fits).
    spans: VecDeque<(Part, bool)>,
    pending: usize,
    /// What lies in the processes, their delay long, and in the step to DSD.
    inside: VecDeque<Part>,
    /// Frames that have left `inside`, and frames made for the wire.
    left: u64,
    made: u64,
    packed: Vec<u8>,
    level_db: f32,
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
    bits: u32,
}

impl Chain {
    /// Whether music of `source_hz` can go on from the filter's `rate_hz`. It designs nothing.
    pub fn check(parts: &Parts, source_hz: u32, rate_hz: u32) -> Result<(), String> {
        let wire = parts.wire(source_hz, rate_hz)?;
        Self::processes(parts, rate_hz)?;
        Self::linked(parts, rate_hz)?;
        match &parts.dsd {
            Some(d) => Self::modulators(d, &wire).map(|_| ()),
            None => Self::quantisers(parts, rate_hz).map(|_| ()),
        }
    }

    fn missing(what: &str, name: &str, rate_hz: u32) -> String {
        format!("the {what} \"{name}\" does not work at {rate_hz} Hz")
    }

    fn processes(parts: &Parts, rate_hz: u32) -> Result<Vec<Vec<Box<dyn Process>>>, String> {
        let mut lanes: Vec<Vec<Box<dyn Process>>> = (0..CHANNELS).map(|_| Vec::new()).collect();
        for (name, make) in &parts.processes {
            let made = make(&Setup { rate_hz, bits: parts.bits, channels: CHANNELS }).filter(|m| m.len() == CHANNELS).ok_or_else(|| Self::missing("process", name, rate_hz))?;
            lanes.iter_mut().zip(made).for_each(|(lane, p)| lane.push(p));
        }
        Ok(lanes)
    }

    fn linked(parts: &Parts, rate_hz: u32) -> Result<Vec<Box<dyn LinkedProcess>>, String> {
        let setup = Setup { rate_hz, bits: parts.bits, channels: CHANNELS };
        parts.linked.iter().map(|(name, make)| make(&setup).ok_or_else(|| Self::missing("process", name, rate_hz))).collect()
    }

    fn quantisers(parts: &Parts, rate_hz: u32) -> Result<Vec<Finish>, String> {
        let round = |c: usize| Reducer::new(Dither::None, rate_hz, parts.bits, c as u64).ok_or_else(|| format!("{} bits are not possible", parts.bits));
        let quantisers: Vec<Box<dyn Quantiser>> = match &parts.dither {
            Some((name, make)) => {
                let made = make(&Setup { rate_hz, bits: parts.bits, channels: CHANNELS }).filter(|m| m.len() == CHANNELS);
                made.ok_or_else(|| Self::missing("dither", name, rate_hz) + &format!(" with {} bits", parts.bits))?
            }
            None => (0..CHANNELS).map(|c| Ok(Box::new(round(c)?) as Box<dyn Quantiser>)).collect::<Result<_, String>>()?,
        };
        quantisers.into_iter().enumerate().map(|(c, quantiser)| Ok(Finish::Pcm { quantiser, round: round(c)?, words: Vec::new() })).collect()
    }

    fn modulators(d: &Dsd, wire: &Wire) -> Result<Vec<Box<dyn Modulator>>, String> {
        let (name, make) = &d.modulator;
        make(&Setup { rate_hz: wire.rate_hz, bits: 1, channels: CHANNELS }).filter(|m| m.len() == CHANNELS).ok_or_else(|| Self::missing("modulator", name.as_str(), wire.rate_hz))
    }

    /// The chain for music of `source_hz`. This designs the filters.
    pub fn new(parts: &Parts, source_hz: u32, level_db: f32) -> Result<Chain, String> {
        let (rate_hz, filters) = parts.plan(source_hz)?;
        let wire = parts.wire(source_hz, rate_hz)?;
        let ratio = (rate_hz / source_hz) as usize;
        let filtered = filters.is_some();
        let filters: Vec<_> = filters.map_or_else(|| (0..CHANNELS).map(|_| None).collect(), |f| f.into_iter().map(Some).collect());
        let processes = Self::processes(parts, rate_hz)?;
        let linked = Self::linked(parts, rate_hz)?;
        let delay = processes[0].iter().map(|p| p.delay()).chain(linked.iter().map(|p| p.delay())).sum();
        let finishes = match &parts.dsd {
            None => Self::quantisers(parts, rate_hz)?,
            Some(d) => {
                let steps = (d.step)(source_hz, rate_hz, wire.rate_hz, CHANNELS).filter(|s| s.len() == CHANNELS);
                let steps = steps.ok_or_else(|| format!("there is no way from {rate_hz} Hz up to DSD at {} Hz", wire.rate_hz))?;
                let up = (wire.rate_hz / rate_hz) as usize;
                let frame_bytes = wire.format.dsd_bytes();
                let dsd = |(step, modulator): (_, Box<dyn Modulator>)| {
                    let late = modulator.delay() / 8 / frame_bytes * frame_bytes;
                    let ending = dsp_seam::end_bytes(wire.rate_hz).next_multiple_of(4); // whole frames, native and DoP
                    Finish::Dsd { step: Exact::new(Some(step), up), modulator, fast: Vec::new(), bytes: Vec::new(), frame_bytes, late, dsd_hz: wire.rate_hz, ending }
                };
                steps.into_iter().zip(Self::modulators(d, &wire)?).map(dsd).collect()
            }
        };
        let ramp = |s: f64| (rate_hz as f64 * s) as usize;
        let lanes = filters.into_iter().zip(processes).zip(finishes).map(|((filter, processes), finish)| {
            Box::new(Lane {
                filter: Exact::new(filter, ratio),
                input: Vec::new(),
                pending: Vec::new(),
                head: 0,
                volume: Gain::new(gain::from_db(level_db as f64), ramp(VOLUME_RAMP_S)),
                fade: Gain::new(1.0, ramp(FADE_S)),
                processes,
                lag: delay,
                finish,
                block: Vec::new(),
            })
        });
        Ok(Chain {
            lanes: lanes.collect(),
            linked,
            ratio,
            rate_hz,
            wire,
            delay,
            filtered,
            spans: VecDeque::new(),
            pending: 0,
            inside: VecDeque::new(),
            left: 0,
            made: 0,
            packed: Vec::new(),
            level_db,
            sounding: false,
            faded: false,
            closed: true,
            at: (0, 0),
            untouched: 0,
            bits: parts.bits,
        })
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
            if first { Ok(()) } else { Err(failed()) }
        } else {
            catch_unwind(AssertUnwindSafe(|| self.lanes.iter_mut().for_each(|l| l.run(job)))).map_err(|_| failed())
        }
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
        let scale = gain::from_db(trim_db as f64) / (1u64 << (source_bits - 1)) as f64;
        for (c, lane) in self.lanes.iter_mut().enumerate() {
            lane.input.clear();
            lane.input.extend(samples.iter().skip(c % channels).step_by(channels).map(|s| *s as f64 * scale));
        }
        self.run(Job::Feed, helper)?;
        let part = Part { kind: Kind::Track, track, pos: at * self.ratio as u64, frames: samples.len() / channels * self.ratio };
        let own = trim_db == 0.0 && source_bits <= self.bits;
        match self.spans.back_mut() {
            Some((p, o)) if p.track == track && *o == own && p.pos + p.frames as u64 == part.pos => p.frames += part.frames,
            _ => self.spans.push_back((part, own)),
        }
        self.closed = false;
        self.count_pending();
        Ok(())
    }

    /// The music fed so far has ended here: its last samples come out of the filter, and what is fed next begins afresh.
    pub fn end(&mut self, helper: Option<&Helper>) -> Result<(), String> {
        self.run(Job::End, helper)?;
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
            l.restart();
            l.fade.jump(if from > 0 { 0.0 } else { 1.0 });
        }
        self.spans.clear();
        self.at = (track, from * self.ratio as u64);
        (self.pending, self.sounding, self.closed) = (0, false, true);
    }

    fn count_pending(&mut self) {
        self.pending = self.lanes.first().map_or(0, |l| l.pending.len() - l.head);
    }

    pub fn set_volume(&mut self, level_db: f32) {
        self.level_db = level_db;
        for l in &mut self.lanes {
            l.volume.set(gain::from_db(level_db as f64));
        }
    }

    /// The gain the volume applies to the next sample.
    pub fn applied_db(&self) -> f32 {
        match self.lanes.first() {
            Some(l) if l.volume.is_moving() => (20.0 * l.volume.now().log10()) as f32,
            _ => self.level_db,
        }
    }

    /// `frames` of music (at most [`Chain::pending`]).
    pub fn play(&mut self, frames: usize, out: &mut Made, helper: Option<&Helper>) -> Result<(), String> {
        if self.faded {
            self.faded = false;
            self.lanes.iter_mut().for_each(|l| l.fade.set(1.0));
        }
        self.make(frames, None, false, out, helper)?;
        self.sounding = !(self.closed && self.pending == 0);
        Ok(())
    }

    /// Before silence: when music is under way, its next moment (or what there is of it), turned down to nothing on the way.
    pub fn play_out(&mut self, out: &mut Made, helper: Option<&Helper>) -> Result<(), String> {
        let frames = if self.sounding { self.pending.min((self.rate_hz as f64 * FADE_S) as usize) } else { 0 };
        if self.sounding {
            self.faded = true;
            self.lanes.iter_mut().for_each(|l| l.fade.set(0.0));
        }
        self.sounding = false;
        self.make(frames, None, false, out, helper)?;
        if self.faded {
            self.lanes.iter_mut().for_each(|l| l.fade.jump(0.0));
        }
        Ok(())
    }

    /// Silence of a kind, in which the position holds.
    pub fn silence(&mut self, kind: Kind, frames: usize, out: &mut Made, helper: Option<&Helper>) -> Result<(), String> {
        self.make(0, Some(Part { kind, track: self.at.0, pos: self.at.1, frames }), false, out, helper)
    }

    /// What the processes and the step to DSD still hold of the music: the last block of a stream. Empty when they hold nothing.
    pub fn tail(&mut self, out: &mut Made, helper: Option<&Helper>) -> Result<(), String> {
        let frames = self.delay;
        self.make(0, Some(Part { kind: Kind::Idle, track: 0, pos: 0, frames }), true, out, helper)
    }

    fn make(&mut self, audio: usize, quiet: Option<Part>, last: bool, out: &mut Made, helper: Option<&Helper>) -> Result<(), String> {
        out.words.clear();
        out.parts.clear();
        let silence = quiet.map_or(0, |q| q.frames);
        let before = self.applied_db();
        let still = |l: &Box<Lane>| l.volume.is_unity() && (audio == 0 || l.fade.is_unity());
        let mut own = !self.filtered && self.lanes.iter().all(still);
        let mut left = audio;
        while left > 0 {
            let Some((p, o)) = self.spans.front_mut() else { return Err("the chain lost count".into()) };
            let n = left.min(p.frames);
            own &= *o;
            let taken = p.split(n);
            self.at = (taken.track, taken.pos + n as u64);
            self.inside.push_back(taken);
            left -= n;
            if p.frames == 0 {
                self.spans.pop_front();
            }
        }
        self.inside.extend(quiet.filter(|q| q.frames > 0));
        let total = audio + silence;
        self.untouched = if own { self.untouched.saturating_add(total) } else { 0 };
        // Untouched as far back as the oldest frame that leaves now.
        let exact = self.untouched >= self.inside.iter().map(|p| p.frames).sum();
        if self.linked.is_empty() {
            self.run(Job::Make { audio, silence, exact, last }, helper)?;
        } else {
            self.run(Job::Level { audio, silence }, helper)?;
            self.link()?;
            self.run(Job::Finish { exact, last }, helper)?;
        }
        self.count_pending();
        self.collect(last, out);
        out.applied_db = before.max(self.applied_db());
        Ok(())
    }

    /// The processes that see both lanes' blocks.
    fn link(&mut self) -> Result<(), String> {
        let (linked, [l, r]) = (&mut self.linked, &mut self.lanes[..]) else { return Err("a DSP part failed".into()) };
        catch_unwind(AssertUnwindSafe(|| linked.iter_mut().for_each(|p| p.process(&mut [&mut l.block, &mut r.block])))).map_err(|_| "a DSP part failed".to_string())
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
                out.words.extend(self.packed.chunks_exact(4).map(|b| i32::from_le_bytes([b[0], b[1], b[2], b[3]])));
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
