// SPDX-License-Identifier: MIT
//! What the control side, the worker thread and the output's callback share.
//!
//! Who touches what:
//! - the callback (`audio.rs`): the ring's reading side, the counters, `epoch`: atomics only, no lock;
//! - the worker (`worker.rs`): the DSP chain (it owns it), the ring's writing side, the model (briefly), the endpoint (to
//!   start and stop its stream);
//! - the control side (`lib.rs`, every `Engine` call): the model, the endpoint, the commands it hands the worker.
//!
//! **Lock order**: endpoint, then ring, then model, then `hist` and the loader's own lock. A lock is only ever taken while
//! holding locks that come before it. The model is never held across a wait, the sender or the DSP; it is held across the
//! loader's calls that never wait.
//!
//! **The epoch moves only with the model held.** So a check of the epoch and what is done on its strength under the same
//! hold is one step against every control call that gives a play up: a stop or a start lands wholly before it (the check
//! fails, nothing is done) or wholly after it (and overrides it).

use crate::audio::FRAME_WORDS;
use crate::chain::Music;
use crate::choice::Parts;
use crate::level::Loud;
use crate::listening::Show;
use crate::ring::{Kind, Ring};
use dsp_api::Level;
use engine_control::engine::{Format, Item, ItemId, PlayError};
use engine_loader::{Loader, Progress};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, AtomicU64, AtomicUsize, Ordering::*};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock};
use std::thread::Thread;
use std::time::{Duration, Instant};

/// A command for the worker. They run in the order they were given.
#[derive(Debug)]
pub(crate) enum Cmd {
    /// The play is given up (the control side has already moved `epoch` on and silenced the output).
    Stop,
    /// Play the row the loader has selected.
    Play { epoch: u64 },
    Pause { on: bool, epoch: u64 },
    /// Move in the track `serial`.
    Seek { serial: u32, position_s: f64, epoch: u64 },
    Volume(f32),
    /// From which volume down bass and treble follow it, and the ceiling: both are read from the model when it is run.
    Loudness,
    /// Another version in the listening test of this play.
    Sound { version: usize, press: u64, epoch: u64 },
    /// Turn it down to nothing and end the stream there.
    Leave { epoch: u64 },
    /// Go over to the row the loader has selected, in the stream that runs if that can be, or else like `Play`.
    Jump { epoch: u64 },
}

/// Two levels this near are one: they went through a logarithm.
pub(crate) const ROUNDING_DB: f32 = 0.001;

/// What the status says about a track that was handed to the DSP.
#[derive(Clone, Debug)]
pub(crate) struct TrackMeta {
    pub serial: u32,
    pub item_id: ItemId,
    /// The play serial while this track is heard.
    pub play_serial: u64,
    pub format: Format,
    /// Its frames carry DSD.
    pub dop: bool,
    pub duration_s: f64,
    pub progress: Arc<Progress>,
}

impl TrackMeta {
    pub fn music(&self) -> Music {
        Music { hz: self.format.rate_hz, dop: self.dop }
    }
}

/// What the control side knows and shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Transport {
    Stopped,
    Loading,
    Playing,
    Paused,
}

pub(crate) struct Model {
    pub cmds: VecDeque<Cmd>,
    pub issued: u64,
    pub done: u64,
    pub state: Transport,
    /// The queue, and the loader's list.
    pub items: Vec<Item>,
    /// The row being heard, or loading to be heard; after a stop the last one.
    pub current: Option<ItemId>,
    pub play_serial: u64,
    pub last_error: Option<PlayError>,
    /// While loading: end in `Paused`, and where to begin (taken by the worker when it begins).
    pub start_paused: bool,
    pub start_s: Option<f64>,
    /// The track being loaded again for the same play, as it is known from before.
    pub known: Option<TrackMeta>,
    /// Where the play began.
    pub begun_s: f64,
    /// Each output's DSP as it is chosen now, and the one the running play was made with.
    pub parts: Vec<Arc<Parts>>,
    pub playing: Option<Arc<Parts>>,
    /// The new choice is for the music that plays, in the stream that runs.
    pub apply_now: bool,
    /// The play is a listening test: these versions, over and over, in the place of what the chain would make of the track.
    pub show: Option<Arc<Show>>,
    /// The version asked for last. A play that is still loading begins with it.
    pub version: usize,
    /// How many were asked for, and the last of them that is played with the ring's count behind its first block.
    pub press: u64,
    pub sounds: Option<(u64, u64)>,
    /// The output whose profile is loaded, as an index into the configured list.
    pub profile: usize,
    /// For each output how changes are made: in what waits in the ring already, or behind it.
    pub changes: Vec<crate::Changes>,
    /// For each output whether music that begins or ends in the middle of a sound gets a way through the silence beside it.
    pub soft_edges: Vec<bool>,
    /// A stream runs whose waiting audio can be changed, and the worker is still to go over to the row that is selected now.
    pub in_buffer: bool,
    pub jump: bool,
    /// The level asked for, and the gain the volume applies to the block being made (while a play runs).
    pub target_db: f32,
    pub made_db: Option<f32>,
    /// The loudest a block still to be made can be, with every level asked for that the worker has not come to (while a play runs).
    pub coming: Option<Loud>,
    /// The tracks of the running play: the one heard and those behind it on their way to the output.
    pub tracks: Vec<TrackMeta>,
    /// The loader's current row is the next one already, although nothing of it was handed to the DSP yet.
    pub awaiting: bool,
    /// While a target loads the stream into its memory, and until it has played it from there.
    pub far: Option<Far>,
    /// For each output what its target plays from its memory: until when, and the loudest level in it. It stays when the host has gone on.
    pub memory: Vec<Option<(Instant, f32)>>,
    /// Of the stream that is being made: the ring's count where it begins, and the loudest level so far.
    pub first: u64,
    pub loudest: Loud,
    /// For each output: nothing is made louder than full scale at this level.
    pub ceiling_db: Vec<f32>,
    /// The place shown last: track, and seconds.
    pub shown: (u32, f64),
    /// The end mark of the stream is in the ring: the tracks in it can no longer be changed.
    pub marked: bool,
    /// The rate for people, and frames a second on the wire.
    pub output_rate_hz: Option<u32>,
    pub frame_hz: u32,
}

/// A stream to a target that preloads. It plays nothing before it has the end mark; then the connection is gone, and nobody can reach it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Far {
    Loading,
    /// By our reckoning until then: it began at the end mark.
    PlaysUntil(Instant),
}

/// Seconds until then, if it is still to come.
pub(crate) fn left_s(until: Instant) -> Option<f64> {
    Some(until.saturating_duration_since(Instant::now()).as_secs_f64()).filter(|s| *s > 0.0)
}

impl Far {
    pub fn left_s(self) -> Option<f64> {
        let Far::PlaysUntil(end) = self else { return None };
        left_s(end)
    }
}

impl Model {
    /// The running play was made with a choice that would sound different now, for what is heard or for the track behind it in the ring.
    pub fn outdated(&self) -> bool {
        let Some(p) = &self.playing else { return false };
        self.tracks.iter().any(|t| !p.same_for(&self.parts[self.profile], t.music()))
    }

    /// Where the volume of the output in use is to stand.
    pub fn level(&self) -> Level {
        let reference_db = self.parts[self.profile].choice.loudness.reference_db();
        Level { volume_db: self.target_db as f64, reference_db, ceiling_db: self.ceiling_db[self.profile] as f64 }
    }

    /// The row the loader is at. Its list is `items`, row for row: both change under one hold of the model.
    pub fn loader_row(&self, sh: &Shared) -> Option<&Item> {
        self.items.get((sh.loader.snapshot().current as usize).checked_sub(1)?)
    }
}

/// A run of frames of the stream: where in the ring's count it begins, and what it is.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Hist {
    pub start: u64,
    /// The number of its first frame since the stream began: words that were left out for a change are not counted there.
    pub frame: u64,
    pub part: crate::chain::Part,
}

/// What is leaving the host now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Heard {
    pub kind: Kind,
    pub track: u32,
    /// The place in the track, in frames of the wire.
    pub pos: u64,
}

/// The open endpoint, and whether a stream runs on it.
pub(crate) struct Endpoint {
    pub out: engine_sender::Output,
    pub streaming: bool,
    pub preload: bool,
}

/// Longest wait for the target's next request, to refuse it. After 2 s without one the sender closes the connection by itself.
const CUT_WAIT: Duration = Duration::from_millis(2500);
/// And to turn the music down in it: a target asks for a tenth of a second at a time.
// SOURCE: own | that tenth and a fifth more; chosen, not measured. Past it the stream is cut as before
const FADE_WAIT: Duration = Duration::from_millis(120);
/// And for the worker to do it in what waits in the ring, and the target to come and take that.
// SOURCE: own | two requests and a half of the target: the first may come before the worker is ready
const QUIET_WAIT: Duration = Duration::from_millis(250);
/// While it goes on asking. A modulator that takes half of a processor needs some 0.1 s to make the end, and that begins behind what it needs for it.
const QUIET_WAIT_AT_MOST: Duration = Duration::from_millis(1000);

/// The listener stops music in PCM: the output's callback turns its next words down to nothing, and then ends the stream.
pub(crate) mod leaving {
    pub const NO: u32 = 0;
    pub const ASKED: u32 = 1;
    pub const DONE: u32 = 2;
    /// The worker does it, and the callback goes on until it reads the end.
    pub const QUIET: u32 = 3;
}

impl Endpoint {
    /// Waits until the callback has read the end that the worker has set ([`Cmd::Leave`]). If it does not, the callback turns down what there is.
    pub fn wait_quiet(&self, sh: &Shared) {
        let began = Instant::now();
        let (mut handed, mut since) = (sh.handed.load(Acquire), began);
        while self.is_leaving(sh, leaving::QUIET) && since.elapsed() < QUIET_WAIT && began.elapsed() < QUIET_WAIT_AT_MOST {
            std::thread::sleep(Duration::from_millis(1));
            let now = sh.handed.load(Acquire);
            if now != handed {
                (handed, since) = (now, Instant::now());
            }
        }
        if sh.leaving.load(Acquire) == leaving::QUIET {
            self.fade_out(sh);
        }
    }
    fn is_leaving(&self, sh: &Shared, how: u32) -> bool {
        sh.leaving.load(Acquire) == how && self.out.status().is_ok_and(|s| s.state == engine_sender::State::Started)
    }

    /// Turns the music down before the stream is ended or another one begins.
    pub fn fade_out(&self, sh: &Shared) {
        if !self.streaming || self.preload || sh.fade_words.load(Relaxed) == 0 {
            return;
        }
        sh.leaving.store(leaving::ASKED, Release);
        let began = Instant::now();
        while self.is_leaving(sh, leaving::ASKED) && began.elapsed() < FADE_WAIT {
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    /// Ends the stream. The target plays out what it has, some tenths of a second. One that preloads would only begin to play then, so there
    /// the stream is cut: v1 calls it the emergency stop.
    pub fn end(&mut self, sh: &Shared) {
        if self.streaming && self.preload {
            sh.cut.store(true, Release);
            let began = Instant::now();
            while self.out.status().is_ok_and(|s| s.state == engine_sender::State::Started) && began.elapsed() < CUT_WAIT {
                std::thread::sleep(Duration::from_millis(1));
            }
            // Too late: it had the end already.
            if self.out.status().is_ok_and(|s| s.state == engine_sender::State::Lost && s.last_reason == engine_sender::Reason::SourceEnd) {
                sh.plays_from_memory(&mut lock(&sh.model));
            }
        }
        // A stop that fails leaves the stream as it was; the callback drops the old epoch's blocks by itself.
        self.streaming = self.streaming && self.out.stop().is_err();
        sh.cut.store(false, Release);
        sh.leaving.store(leaving::NO, Release);
    }
}

#[derive(Default)]
pub(crate) struct Counters {
    /// Pulls that found the ring short, and the frames of silence they made up.
    pub underruns: AtomicU64,
    pub underrun_frames: AtomicU64,
    /// Blocks of an older epoch the callback let go of.
    pub stale_dropped: AtomicU64,
    /// The streams of an output are numbered from 1. This one has ended; news of it can come when the next one runs already.
    pub ended: AtomicU64,
    /// This one sent everything up to its end mark.
    pub played_out: AtomicU64,
    /// This one was lost, and why (`engine_sender::Reason` code).
    pub lost: AtomicU64,
    pub lost_reason: AtomicI32,
    /// Times the stream carried silence because the next samples had not arrived.
    pub waits: AtomicU64,
    /// The loudest (dB bits) of the blocks in the buffer the callback fills now, or filled last: the sender has that one until it asks again.
    sent_gain: AtomicU32,
    sent_most: AtomicU32,
}

impl Counters {
    pub fn sent(&self) -> Loud {
        Loud { gain_db: f32::from_bits(self.sent_gain.load(Relaxed)), most_db: f32::from_bits(self.sent_most.load(Relaxed)) }
    }
    pub fn set_sent(&self, loud: Loud) {
        self.sent_gain.store(loud.gain_db.to_bits(), Relaxed);
        self.sent_most.store(loud.most_db.to_bits(), Relaxed);
    }
}

/// Places in the ring's count for the words handed out, run by run: a run ends where words were left out (a change) or silence was made up. The callback
/// writes, anybody reads, nobody waits.
#[derive(Default)]
pub(crate) struct Runs {
    begun: AtomicU64,
    /// Words handed out before the run, and its first place.
    at: [(AtomicU64, AtomicU64); RUNS],
}

/// More than there can be in what a target holds: a pull has one or two.
const RUNS: usize = 32;

impl Runs {
    pub fn clear(&self) {
        self.begun.store(0, Release);
    }
    pub fn begin(&self, total: u64, place: u64) {
        let n = self.begun.load(Relaxed);
        let (t, p) = &self.at[n as usize % RUNS];
        t.store(total, Relaxed);
        p.store(place, Relaxed);
        self.begun.store(n + 1, Release);
    }
    /// Where the word behind the first `total` stands. `None`: too long ago, or nothing went out yet.
    pub fn place(&self, total: u64) -> Option<u64> {
        let n = self.begun.load(Acquire);
        let mut next = u64::MAX;
        // Not the oldest ones: they may be written anew at this moment.
        for i in (n.saturating_sub(RUNS as u64 - 4)..n).rev() {
            let (t, p) = &self.at[i as usize % RUNS];
            let (from, place) = (t.load(Relaxed), p.load(Relaxed));
            if from <= total {
                // In silence that was made up the place holds until the next run begins there.
                return Some((place + (total - from)).min(next));
            }
            next = place;
        }
        None
    }
}

pub(crate) struct Shared {
    /// Counts `mute_and_retire`.
    pub generation: AtomicU64,
    /// Moves on with every stop and start: a block or a load of an older epoch is dropped.
    pub epoch: AtomicU64,
    pub ring: Ring,
    /// The format of the running stream (`engine_sender::Format` code): silence is not the same in each.
    pub format: AtomicU32,
    /// Words in which the callback turns it down before a stop. None in DSD: once made, that cannot be turned down.
    pub fade_words: AtomicU32,
    pub counters: Counters,
    pub model: Mutex<Model>,
    /// The ring's count behind the last word the callback handed out.
    pub handed: AtomicU64,
    /// Where the words handed out since the output was opened, silence too, which is what the sender counts, stand in the ring's count.
    pub runs: Runs,
    /// The ring's count behind the last word that was heard when it was last asked.
    pub heard: AtomicU64,
    /// The next pull refuses, which ends the connection without the end mark.
    pub cut: AtomicBool,
    /// How far the turning down before a stop is: [`leaving`].
    pub leaving: AtomicU32,
    /// The runs of frames in the ring, newest last, pruned behind what is being heard.
    pub hist: Mutex<VecDeque<Hist>>,
    /// Signalled when the worker has finished a command.
    pub changed: Condvar,
    pub endpoint: Mutex<Option<Endpoint>>,
    pub loader: Loader,
    pub worker: OnceLock<Thread>,
    pub shutdown: AtomicBool,
    /// Moves each time the worker looked for work and found none.
    pub idle: Mutex<u64>,
    pub idle_cv: Condvar,
    /// The worker is parked and wants a wake when the ring falls below its target.
    pub wants_wake: AtomicBool,
    pub target_words: AtomicUsize,
}

pub(crate) fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl Shared {
    pub fn wake(&self) {
        if let Some(t) = self.worker.get() {
            t.unpark();
        }
    }

    /// Hands the worker a command under the model hold it was decided in; returns its number.
    pub fn command(&self, mut m: MutexGuard<'_, Model>, cmd: Cmd) -> u64 {
        m.cmds.push_back(cmd);
        m.issued += 1;
        let n = m.issued;
        drop(m);
        self.wake();
        n
    }

    /// Waits until the worker has run command `n` and all before it. Only for `Stop`: a play may take a while.
    pub fn wait_done(&self, n: u64) {
        let mut m = lock(&self.model);
        while m.done < n && !self.shutdown.load(Relaxed) {
            m = self.changed.wait(m).unwrap_or_else(|e| e.into_inner());
        }
    }

    /// What is leaving the host. `None` before the first frame of a play.
    pub fn left(&self) -> Option<Heard> {
        self.at(self.handed.load(Acquire))
    }

    /// The run of frames that the word `c` of the ring is in, or just behind.
    pub fn run_at(&self, c: u64) -> Option<Hist> {
        lock(&self.hist).iter().rev().find(|b| b.start <= c).copied()
    }
    /// The run with the stream's frame `n`, as it was made last, or the one it is just behind.
    pub fn run_of(&self, n: u64) -> Option<Hist> {
        lock(&self.hist).iter().rev().find(|b| b.frame <= n).copied()
    }

    /// What stands at the ring's count `c`.
    fn at(&self, c: u64) -> Option<Heard> {
        let left = self.handed.load(Acquire);
        let hist = lock(&self.hist);
        // The frame taken last; at the very start the first one.
        let b = hist.iter().rev().find(|b| b.start <= c).or(hist.front().filter(|b| b.start <= left))?;
        let c = c.max(b.start);
        let run = b.part.frames as u64;
        let into = ((c - b.start) / crate::audio::FRAME_WORDS as u64).min(run);
        Some(Heard { kind: b.part.kind, track: b.part.track, pos: if b.part.kind == Kind::Track { b.part.pos + into } else { b.part.pos } })
    }

    /// The stream has gone out whole to a target that preloads: it begins to play it now, for as long as the stream lasts.
    pub fn plays_from_memory(&self, m: &mut Model) {
        if m.far == Some(Far::Loading) {
            let frames = (self.handed.load(Acquire) - m.first) / FRAME_WORDS as u64;
            let until = Instant::now() + Duration::from_secs_f64(frames as f64 / m.frame_hz as f64);
            m.far = Some(Far::PlaysUntil(until));
            m.memory[m.profile] = Some((until, m.loudest.most_db));
        }
    }

    /// The ring's count behind the last word that is heard. In one piece with what the sender says: the callback may run meanwhile.
    pub fn heard(&self, m: &Model) -> u64 {
        match m.far {
            Some(Far::Loading) => 0,
            Some(far) => self.handed.load(Acquire).saturating_sub((far.left_s().unwrap_or(0.0) * m.frame_hz as f64) as u64 * FRAME_WORDS as u64),
            None => {
                // Whoever holds the endpoint now starts or ends a stream: the figure from before does for that moment.
                if let Ok(ep) = self.endpoint.try_lock() {
                    self.look(ep.as_ref());
                }
                self.heard.load(Relaxed)
            }
        }
    }
    /// Takes note of what the sender says has been heard.
    pub fn look(&self, ep: Option<&Endpoint>) {
        if let Some(s) = ep.and_then(|e| e.out.status().ok()) {
            let words = (s.bytes / 4).saturating_sub(s.queued_frames * FRAME_WORDS as u64);
            if let Some(place) = self.runs.place(words) {
                self.heard.store(place.min(self.handed.load(Acquire)), Relaxed);
            }
        }
    }

    /// Forgets what was heard long ago.
    pub fn prune_hist(&self, m: &Model) {
        // More than any queue between here and the ear: 4 s, or what a target has in its memory.
        let c = if m.far.is_some() { self.heard(m) } else { self.handed.load(Acquire).saturating_sub(4 * m.frame_hz as u64 * FRAME_WORDS as u64) };
        let mut hist = lock(&self.hist);
        while hist.len() > 1 && hist.get(1).is_some_and(|b| b.start <= c) {
            hist.pop_front();
        }
    }

    /// Brings the model up to what is being heard: the row and the play serial change with the first frame of a new track.
    /// The kind of what is heard and its place in seconds.
    pub fn follow(&self, m: &mut Model) -> Option<(Kind, f64, TrackMeta)> {
        let h = self.at(self.heard(m))?;
        let t = m.tracks.iter().find(|t| t.serial == h.track)?.clone();
        if m.state != Transport::Loading && m.state != Transport::Stopped {
            m.current = Some(t.item_id);
            m.play_serial = t.play_serial;
            m.tracks.retain(|o| o.serial >= h.track);
        }
        let mut position_s = (h.pos as f64 / m.frame_hz.max(1) as f64).min(t.duration_s);
        // The target's figure jitters by some ms: that is no way back.
        if m.shown.0 == h.track && (0.0..0.15).contains(&(m.shown.1 - position_s)) {
            position_s = m.shown.1;
        }
        m.shown = (h.track, position_s);
        Some((h.kind, position_s, t))
    }
}
