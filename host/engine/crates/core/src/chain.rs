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
use dsp_api::registry::{MakeLinkedProcess, MakeProcess, Setup};
use dsp_api::{Level, LinkedProcess, Loudest, Modulator, Process, Quantiser, Resampler};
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
    Dsd { step: Line, modulator: Option<Box<dyn Modulator>>, bytes: Vec<u8>, frame_bytes: usize, late: usize, dsd_hz: u32, ending: usize },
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
    /// A part gave something that is no number.
    broken: bool,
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
                self.broken |= !self.block.iter().fold(true, |ok, x| ok & x.is_finite());
                if self.broken {
                    return;
                }
                let late = self.lag.min(self.block.len());
                self.lag -= late;
                self.finish.run(&self.block[late..], exact, last);
            }
        }
    }
}

impl Finish {
    fn dsd(step: Line, modulator: Option<Box<dyn Modulator>>, wire: &Wire) -> Finish {
        let frame_bytes = wire.format.dsd_bytes();
        let late = modulator.as_ref().map_or(0, |m| m.delay()) / 8 / frame_bytes * frame_bytes;
        let ending = if modulator.is_some() { dsp_seam::end_bytes(wire.rate_hz).next_multiple_of(4) } else { 0 }; // whole frames, native and DoP
        Finish::Dsd { step, modulator, bytes: Vec::new(), frame_bytes, late, dsd_hz: wire.rate_hz, ending }
    }

    fn run(&mut self, ready: &[f64], exact: bool, last: bool) {
        match self {
            Finish::Pcm { quantiser, round, made_new, words, leaving } => {
                words.resize(ready.len(), 0);
                let steps = (1u64 << (round.bits() - 1)) as f64;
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
            Finish::Dsd { step, modulator, bytes, frame_bytes, late, dsd_hz, ending } => {
                step.feed(ready);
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
                    Some(m) => m.process(step.take(whole), bytes),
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
    /// The same, for certain.
    pub fn fits(&self, front: &Front) -> bool {
        (front.rate_hz, front.wire, front.parts.modulator(front.music)) == (self.rate_hz, self.wire, self.parts.modulator(self.music))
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
        if self.lanes.iter().any(|l| l.broken) { Err(failed() + ": it gave a value that is no number") } else { Ok(()) }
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
        let trim_db = trim_db + if self.wire.format == engine_sender::Format::PcmS32 { self.parts.output.pcm_trim_db } else { 0.0 };
        let gain = gain::from_db(trim_db as f64);
        let scale = gain / (1u64 << (source_bits - 1)) as f64;
        for (c, lane) in self.lanes.iter_mut().enumerate() {
            lane.input.clear();
            let own = samples.iter().skip(c % channels).step_by(channels);
            if self.music.dop {
                // The first bit is the highest of the lower 16.
                own.for_each(|s| lane.input.extend((0..DOP_BITS).rev().map(|bit| if s >> bit & 1 == 1 { gain } else { -gain })));
            } else {
                lane.input.extend(own.map(|s| *s as f64 * scale));
            }
        }
        if self.lanes.iter().any(|l| l.decoder.is_some()) {
            self.run(Job::Decode { last: false }, helper)?;
        }
        let before = self.ratio.out(self.taken);
        self.taken += (samples.len() / channels) as u64;
        let frames = (self.ratio.out(self.taken) - before) as usize;
        self.take_in(helper)?;
        let part = Part { kind: Kind::Track, track, pos: self.ratio.out(at), frames };
        let own = trim_db == 0.0 && source_bits <= self.parts.output.bits && !self.filtered && self.ringing == 0 && self.parts.output.source_processes.is_empty() && !self.music.dop;
        self.ringing = self.ringing.saturating_sub(frames);
        match self.spans.back_mut() {
            // A sample more or less where the ratio is no whole number.
            Some((p, o)) if p.track == track && *o == own && (p.pos + p.frames as u64).abs_diff(part.pos) <= 1 => p.frames += part.frames,
            _ => self.spans.push_back((part, own)),
        }
        self.closed = false;
        self.count_pending();
        Ok(())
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
        self.spans.clear();
        self.ringing = 0;
        self.at = (track, self.ratio.out(from));
        (self.pending, self.sounding, self.closed) = (0, false, true);
    }

    fn count_pending(&mut self) {
        self.pending = self.lanes.first().map_or(0, |l| l.filter.ready());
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
        self.in_db(|v| v.coming()).or(self.held())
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

    /// Silence of a kind, in which the position holds.
    pub fn silence(&mut self, kind: Kind, frames: usize, out: &mut Made, helper: Option<&Helper>) -> Result<(), String> {
        self.make(0, Some(Part { kind, track: self.at.0, pos: self.at.1, frames }), false, out, helper)
    }

    /// Before a pattern that no part of the chain makes: what the processes and the step to DSD hold, and the quiet end of the bits. What comes
    /// behind the pattern begins like a stream.
    pub fn rest(&mut self, out: &mut Made, helper: Option<&Helper>) -> Result<(), String> {
        self.make(0, Some(Part { kind: Kind::Paused, track: self.at.0, pos: self.at.1, frames: self.delay }), true, out, helper)?;
        for lane in &mut self.lanes {
            lane.volume.rest();
            lane.processes.iter_mut().for_each(|p| p.reset());
            lane.lag = self.delay;
            if let Finish::Dsd { step, modulator, frame_bytes, late, .. } = &mut lane.finish {
                step.restart();
                if let Some(m) = modulator {
                    m.reset();
                    *late = m.delay() / 8 / *frame_bytes * *frame_bytes;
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
        out.parts.push(Part { kind: Kind::Paused, track: self.at.0, pos: frame_hz(self.at.1), frames });
        out.loud = self.now();
    }
    pub fn rested(&self) -> bool {
        self.rested
    }

    /// What the processes and the step to DSD still hold of the music: the last block of a stream. Empty when they hold nothing.
    pub fn tail(&mut self, out: &mut Made, helper: Option<&Helper>) -> Result<(), String> {
        let frames = self.delay;
        self.make(0, Some(Part { kind: Kind::Idle, track: 0, pos: 0, frames }), true, out, helper)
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
            Self::link(&mut self.linked, &mut self.lanes, |l| &mut l.block)?;
            self.run(Job::Finish { exact, last }, helper)?;
        }
        self.count_pending();
        self.collect(last, out);
        let made = self.in_db(|v| v.made());
        let full = self.held.len() == HELD;
        match self.held.back_mut() {
            Some(h) if h.1 == made => h.0 += total,
            // No room for another run, and no memory is asked for here: the last one grows, with the louder of both.
            Some(h) if full => *h = (h.0 + total, h.1.or(made)),
            _ => self.held.push_back((total, made)),
        }
        // Any of these can be in the block: a filter also gives something of a sample before its time.
        out.loud = self.held();
        if last {
            self.held.clear();
        }
        let (inside, mut later) = (self.after + self.inside.iter().map(|p| p.frames).sum::<usize>(), self.held.iter().map(|h| h.0).sum::<usize>());
        while let Some(h) = self.held.front().filter(|h| later - h.0 >= inside) {
            later -= h.0;
            self.held.pop_front();
        }
        Ok(())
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
