// SPDX-License-Identifier: MIT
//! The worker thread: it owns the DSP chain, runs the control side's commands in order, waits for loads, starts and ends
//! streams, and keeps the ring filled ahead of the output.
//!
//! The control side never touches the chain. It hands over commands (`Cmd`) and reads the model. A slow start (a long
//! filter's design, a target that is switched off) therefore never holds a control call.
//!
//! What goes into the ring, in this order of preference (`Worker::produce`):
//!
//! 1. paused: the music's next 10 ms turned down to nothing, then silence;
//! 2. music, read from the track in RAM, running on into the next track without a seam when both go out at one rate;
//! 3. nothing yet, while the samples have not arrived but the ring still holds enough;
//! 4. silence of the kind `Waiting`, when it does not;
//! 5. after the last track: the end mark. The stream ends with the last sample of the music.
//!
//! **A change** ([`Changes::InBuffer`]) does not wait until the ring has run out. A command only says how the play is to be from now on; then `Worker::turn`
//! goes back to the first word that the callback has not claimed, makes the audio from there on anew, crossing over from what lay there, and sends the
//! callback to it with a detour. When the callback was faster, the same begins once more a little further on.

use crate::audio::{FRAME_WORDS, lost_text};
use crate::chain::{Chain, FADE_S, Front, Helper, Made, Music, Part, dop_marker};
use crate::choice::DOP_RATES;
use crate::design::Designer;
use crate::level::Loud;
use crate::listening::Stage;
use crate::ring::{BlockMeta, CAP_WORDS, Draft, Kind};
use crate::{Changes, OutputConfig};
use crate::shared::*;
use dsp_api::Level;
use engine_control::engine::{Format, ItemId, PlayError, PlayErrorCode};
use engine_loader::{LoadError, SlotView, Track};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering::*};
use std::time::{Duration, Instant};

macro_rules! dlog {
    ($($t:tt)*) => {
        #[cfg(feature = "debug-log")]
        eprintln!("core: {}", format_args!($($t)*));
    };
}

/// Longest wait for a load in one turn of the loop: commands behind it wait at most this long.
const LOAD_POLL: Duration = Duration::from_millis(20);
/// How often the worker looks again at something that does not wake it: the decoder, the ring running low.
const STALL_POLL: Duration = Duration::from_millis(2);
/// And at something that may take minutes.
const HOLD_POLL: Duration = Duration::from_millis(20);
/// What a target takes at once when a stream starts, and what it asks for at a time from then on. With less in the ring, silence goes out in the
/// middle of the music.
// SOURCE: own | docs/concepts/clocks-and-buffers.md "Buffers": the target keeps 300 to 400 ms ahead of the DAC and asks for 100 ms at a time
const TAKEN_AT_ONCE_MS: u32 = 400;
const ASKED_MS: u32 = 100;
/// Before a stream starts, longest wait for the track behind a first one that is over already.
// SOURCE: own | chosen, not measured: longer than a local file takes to open, short enough after "play". Past it the stream starts without the next track
const START_WAIT: Duration = Duration::from_millis(250);
/// What the ring holds in a listening test, so that a switch is heard soon: its words are there already, and nothing can make them late.
// SOURCE: own | the 100 ms a target asks for at a time, and as much again
const LISTENING_MS: u32 = 200;
/// How far ahead of the callback a change begins, by the attempt, when it is made fast. The callback may take its next words before the new ones are ready;
/// then it has [`ASKED_MS`] until it comes again, and the same place will do.
const LEADS_MS: [f64; 5] = [1.0, 1.0, 60.0, 160.0, 1000.0];
/// A change that takes longer than this to make begins further ahead at once.
const SLOW_MS: f64 = 50.0;
/// How long the music goes on after "next" while the other track is not here yet. Then it is turned down.
// SOURCE: own | a matter of taste: a tenth of a second is still "at once"
const JUMP_WAIT: Duration = Duration::from_millis(120);
/// A change begins behind the one before it, if that costs no more than this. Who presses faster than ten times a second for longer gets two at once.
// SOURCE: own | two changes of the longest kind, and a little
const BEHIND_MS: u32 = 200;
/// Finished audio that a change must have ready behind it before the callback is sent there: what it takes at a time, and a fifth more.
const READY_MS: u32 = 120;
/// Changes of level that come faster than this are made together: a knob that is turned sends dozens.
// SOURCE: own | the target asks as often: more changes would go nowhere. Ten a second at 705.6 kHz take 7 to 11 % of a core
const APART: Duration = Duration::from_millis(ASKED_MS as u64);
/// Blocks per second of music.
const BLOCKS_PER_S: u32 = 25;

pub(crate) struct Settings {
    /// The second channel's DSP runs on a thread of its own.
    pub two_threads: bool,
    /// Milliseconds of audio kept ready in the ring.
    pub buffer_ms: u32,
}

enum Mode {
    Idle,
    /// Waiting for the loader's current row to be playable, to play it under `epoch`.
    Loading { epoch: u64 },
    Running(Box<Sess>),
}

/// The track being read into the chain.
struct Reading {
    meta: TrackMeta,
    /// Let go of as soon as the last frame is read, so its RAM is free for the track after the next.
    track: Option<Arc<Track>>,
    frames: u64,
    pos: u64,
    trim_db: f32,
}

/// One stream.
struct Sess {
    epoch: u64,
    /// Its number (`Counters::ended`).
    stream: u64,
    preload: bool,
    chain: Chain,
    /// A listening test: its versions are played, and the chain has nothing to do.
    stage: Option<Stage>,
    /// Frames of a block, at the rate behind the filter.
    block: usize,
    reading: Reading,
    /// The stream has not started: what is not there yet can be waited for without silence.
    starting: bool,
    /// Frames of silence still to come ahead of the music.
    lead: usize,
    paused: bool,
    /// In a pause the chain rests.
    quick: bool,
    waiting: bool,
    /// Changes are made in what waits in the ring.
    in_buffer: bool,
    /// What waits in the ring is not what it should be now: [`Worker::turn`].
    outdated: bool,
    /// And the chain has gone over to something else already: only a change leads on from what waits, never the next block.
    parted: bool,
    /// What it should be, where that is not in the chain and in `paused`.
    level: Option<Level>,
    goto: Option<Goto>,
    leaving: bool,
    /// The listener has chosen another row, then: what is read now goes on until that is here.
    jump: Option<Instant>,
    /// How it was at the last change: when, and whether in a pause.
    turned: Option<Instant>,
    was_paused: bool,
    /// Milliseconds that a change takes to make, by the last one.
    takes_ms: f64,
    /// Frames of silence that were asked for ahead of the music, in all.
    lead_all: usize,
    /// The music begins in the middle: it is turned up, once it comes.
    arriving: bool,
    /// The end mark is in the ring: nothing follows in this stream.
    marked: bool,
    /// A track broke off. What was decoded of it plays out, then the play ends with this.
    failed: Option<(LoadError, ItemId)>,
}

impl Sess {
    /// How loud the next sample can be.
    fn now(&self) -> Loud {
        self.stage.as_ref().map_or_else(|| self.chain.now(), |stage| stage.now())
    }
    /// The level that was asked for last, where changes are made in what waits.
    fn wanted(&self) -> Level {
        self.level.unwrap_or(self.chain.level())
    }
    fn go_to(&mut self, level: Level) {
        let now = self.wanted();
        let nobody_hears = level.volume_db == now.volume_db && [level, now, self.chain.level()].iter().all(|l| l.reference_db.is_none());
        if level == now {
            // Nothing to do: music that nothing touches stays so.
        } else if nobody_hears {
            // The ceiling is only for bass and treble.
            self.level = self.level.map(|_| level);
            self.chain.set_loudness(None, level.ceiling_db);
        } else {
            (self.level, self.outdated) = (Some(level), true);
        }
    }
}

/// Where the music goes on, if not where it is.
#[derive(Clone)]
enum Goto {
    /// At this frame of this track. It is the one being read, unless that has gone on in the meantime: [`Worker::go_back`].
    Source(u64, TrackMeta),
    /// Where it is, but made anew from the source on: another filter.
    Here,
}

/// A change on its way: the word at which the callback will leave the old, and what it finds then.
struct Turning {
    from: u64,
    draft: Draft,
    /// Words it must have before the callback is sent there.
    ready: usize,
    hist: Vec<Hist>,
}

/// Where a change begins: the word of the ring, the frame of the stream, and what that is; and the first frame that can be other than it was, as a run and how
/// far into it. In PCM that is the same frame.
struct Spot {
    at: u64,
    frame: u64,
    there: Part,
    run: Hist,
    into: u64,
}

impl Spot {
    /// The first one from the word `at` on, no later than `last`.
    fn find(sh: &Shared, chain: &Chain, at: u64, last: u64) -> Option<Spot> {
        let run = sh.run_at(at)?;
        let near = run.frame + (at - run.start) / FRAME_WORDS as u64;
        let most = near + (last - at) / FRAME_WORDS as u64;
        let frame = chain.point(near).filter(|f| *f <= most).unwrap_or(most);
        let mut there = run.part;
        let into = (frame - run.frame).min(there.frames as u64);
        if there.kind == Kind::Track {
            (there.pos, there.music) = (there.pos + into, chain.music_in(&run.part, into));
        }
        let run = sh.run_of(frame + chain.settled())?;
        let into = (frame + chain.settled() - run.frame).min(run.part.frames as u64);
        Some(Spot { at: at + (frame - near) * FRAME_WORDS as u64, frame, there, run, into })
    }
}

enum Turned {
    Done,
    /// The callback was faster.
    Late,
    /// The ring has no room before the callback has gone on.
    Full,
    /// The callback has read the end of the stream.
    Over,
}

enum Pump {
    Fed,
    /// The next samples have not arrived.
    Short,
    /// There is no more music for this stream.
    End,
}

/// The words that `ms` of a stream take, never fewer, but no more than the ring can have waiting.
fn words_in(ms: u32, frame_hz: u32) -> usize {
    ((frame_hz as usize * ms as usize).div_ceil(1000) * FRAME_WORDS).min(CAP_WORDS * 3 / 4)
}

/// How often the target asks while a change is made that takes so long, a third allowed for a busy moment.
fn asks_in(takes_ms: f64) -> u32 {
    (takes_ms * 1.33 / ASKED_MS as f64).ceil().clamp(1.0, 20.0) as u32
}

fn error_code(e: LoadError) -> PlayErrorCode {
    use LoadError::*;
    match e {
        TooLarge | OverBudget | OutOfMemory => PlayErrorCode::TrackTooLarge,
        UnsupportedRate(_) => PlayErrorCode::RateNotSupported,
        NotFlac | Corrupt | UnsupportedBitDepth | UnsupportedChannels | NoTotalSamples | SampleCount | Md5Missing | Md5Mismatch => PlayErrorCode::BadAudio,
        _ => PlayErrorCode::FetchFailed,
    }
}

type Why = (PlayErrorCode, String);

pub(crate) struct Worker {
    sh: Arc<Shared>,
    settings: Settings,
    helper: Option<Helper>,
    designer: Designer,
    mode: Mode,
    made: Made,
    samples: Vec<i32>,
    next_serial: u32,
    /// Nothing wakes the worker for what it waits for: it looks again after this time.
    stalled: Option<Duration>,
    turning: Option<Turning>,
    /// Memory for the record of the next one.
    spare: Vec<Hist>,
    /// A change of level waits for others that may follow.
    held: bool,
}

impl Worker {
    pub fn new(sh: Arc<Shared>, settings: Settings) -> std::io::Result<Worker> {
        let helper = if settings.two_threads { Some(Helper::start()?) } else { None };
        Ok(Worker { sh, settings, helper, designer: Designer::start()?, mode: Mode::Idle, made: Made::default(), samples: Vec::new(), next_serial: 0, stalled: None, turning: None, spare: Vec::with_capacity(256), held: false })
    }

    pub fn run(mut self) {
        while !self.sh.shutdown.load(Acquire) {
            (self.stalled, self.held) = (None, false);
            let commands = self.apply_commands();
            if self.step() || commands {
                continue;
            }
            self.sh.wants_wake.store(true, SeqCst);
            // Anything that came since the last look has either been seen here or will unpark the thread.
            if self.has_work() {
                continue;
            }
            if !self.held {
                *lock(&self.sh.idle) += 1;
                self.sh.idle_cv.notify_all();
            }
            match self.stalled {
                Some(time) => std::thread::park_timeout(time),
                None => std::thread::park(),
            }
        }
        // The stream is the control side's to end: `CoreEngine::drop` does it before it joins this thread.
    }

    fn has_work(&self) -> bool {
        let c = &self.sh.counters;
        !lock(&self.sh.model).cmds.is_empty()
            || self.sh.shutdown.load(Acquire)
            || matches!(&self.mode, Mode::Running(s) if c.lost.load(Acquire) == s.stream || c.played_out.load(Acquire) == s.stream || s.outdated && self.stalled.is_none() || self.stalled.is_none() && !s.marked && self.wants_more())
    }

    /// The play is still wanted and its ring is not full. Of a play that was given up nothing reaches the ring any more: without the
    /// look at the epoch it would never be full.
    fn wants_more(&self) -> bool {
        let Mode::Running(s) = &self.mode else { return false };
        s.epoch == self.sh.epoch.load(Acquire)
            && self.sh.ring.len_words() < self.sh.target_words.load(Relaxed)
            // Many short pieces, or changes that wait to be taken, fill it too. Then the callback goes on first.
            && self.sh.ring.has_room(&self.sh.ring.draft(), words_in(4 * 1000 / BLOCKS_PER_S, s.chain.wire.frame_hz), 4)
    }

    // ---- commands ----

    fn apply_commands(&mut self) -> bool {
        let mut any = false;
        loop {
            let Some(cmd) = lock(&self.sh.model).cmds.pop_front() else { return any };
            any = true;
            self.run_command(cmd);
            lock(&self.sh.model).done += 1;
            self.sh.changed.notify_all();
        }
    }

    fn run_command(&mut self, cmd: Cmd) {
        match cmd {
            Cmd::Stop => self.drop_session(),
            Cmd::Play { epoch } => {
                lock(&self.sh.model).jump = false;
                self.drop_session();
                self.mode = Mode::Loading { epoch };
            }
            Cmd::Volume(db) => {
                if let Mode::Running(s) = &mut self.mode {
                    let mut m = lock(&self.sh.model);
                    match &mut s.stage {
                        Some(stage) => stage.set_level(m.level()),
                        None if s.in_buffer => s.go_to(Level { volume_db: db as f64, ..s.wanted() }),
                        None => s.chain.set_volume(db),
                    }
                    m.coming = m.coming.map(|_| coming(&m, s));
                }
            }
            Cmd::Loudness => {
                if let Mode::Running(s) = &mut self.mode {
                    let mut m = lock(&self.sh.model);
                    let level = m.level();
                    match &mut s.stage {
                        Some(stage) => stage.set_level(level),
                        None if s.in_buffer => s.go_to(Level { volume_db: s.wanted().volume_db, ..level }),
                        None => s.chain.set_loudness(level.reference_db, level.ceiling_db),
                    }
                    m.coming = m.coming.map(|_| coming(&m, s));
                }
            }
            Cmd::Sound { version, press, epoch } => {
                if let Mode::Running(s) = &mut self.mode {
                    if let Some(stage) = s.stage.as_mut().filter(|_| s.epoch == epoch) {
                        stage.go(version, press);
                    }
                }
            }
            Cmd::Jump { epoch } => {
                lock(&self.sh.model).jump = false;
                match &mut self.mode {
                    Mode::Running(s) if s.epoch == epoch && !s.leaving => s.jump = s.jump.or(Some(Instant::now())),
                    // The stream has ended, at this very moment perhaps.
                    _ => {
                        self.drop_session();
                        self.mode = Mode::Loading { epoch };
                    }
                }
            }
            Cmd::Leave { epoch } => {
                if let Mode::Running(s) = &mut self.mode {
                    if s.epoch == epoch && s.in_buffer {
                        (s.leaving, s.outdated) = (true, true);
                    }
                }
            }
            Cmd::Pause { on, epoch } => {
                if let Mode::Running(s) = &mut self.mode {
                    if s.epoch == epoch {
                        s.outdated |= s.in_buffer && s.paused != on;
                        s.paused = on;
                    }
                }
            }
            Cmd::Seek { serial, position_s, epoch } => {
                if let Mode::Running(s) = &mut self.mode {
                    if s.epoch == epoch && s.reading.meta.serial == serial && !s.marked && s.stage.is_none() {
                        let to = frame_at(position_s, s.reading.meta.format.rate_hz, s.reading.frames);
                        if s.in_buffer {
                            (s.goto, s.outdated) = (Some(Goto::Source(to, s.reading.meta.clone())), true);
                            return;
                        }
                        if let Err(e) = self.seek(to) {
                            self.over(Some((PlayErrorCode::DspFailed, e)));
                        }
                    }
                }
            }
        }
    }

    fn seek(&mut self, to: u64) -> Result<(), String> {
        let Mode::Running(s) = &mut self.mode else { return Ok(()) };
        if s.reading.track.is_none() {
            // Read to its end and let go of. The loader has it as the current one still: it goes on only when no command waits.
            // After a stop or a start the loader is another play's, and this one is over anyway.
            let _m = lock(&self.sh.model);
            match self.sh.loader.current() {
                SlotView::Ready(t) | SlotView::Streaming(t) if self.sh.epoch.load(Acquire) == s.epoch => s.reading.track = Some(t),
                _ => return Ok(()),
            }
        }
        s.chain.play_out(&mut self.made, self.helper.as_ref())?;
        s.reading.pos = to;
        s.chain.restart(s.reading.meta.serial, to);
        self.push(Kind::Track)
    }

    /// The play is over for the worker. The stream and the ring are the control side's, or `over`'s.
    fn drop_session(&mut self) {
        lock(&self.sh.hist).clear();
        self.designer.forget();
        // An error may have come in the middle of a change: what is made next is no part of it.
        self.turning = None;
        if let Mode::Running(s) = std::mem::replace(&mut self.mode, Mode::Idle) {
            let Sess { chain, stage, .. } = *s;
            if let Some(stage) = stage {
                stage.show.keep_chain(chain);
            }
        }
    }

    // ---- the loop's step ----

    fn step(&mut self) -> bool {
        match &self.mode {
            Mode::Idle => false,
            Mode::Loading { epoch } => {
                let epoch = *epoch;
                {
                    // A target that preloads cannot be held: what is to begin paused goes out when it is resumed.
                    let m = lock(&self.sh.model);
                    if m.start_paused && m.parts[m.profile].output.preload && self.sh.epoch.load(Acquire) == epoch {
                        self.stalled = Some(HOLD_POLL);
                        return false;
                    }
                }
                self.step_loading(epoch);
                true
            }
            Mode::Running(_) => self.step_running(),
        }
    }

    fn step_loading(&mut self, epoch: u64) {
        if self.sh.epoch.load(Acquire) != epoch {
            self.mode = Mode::Idle;
            return;
        }
        match self.sh.loader.wait_current_playable(LOAD_POLL) {
            SlotView::Ready(track) | SlotView::Streaming(track) => {
                // A play that begins inside the track needs the samples there: half a second of them.
                let f = track.format();
                let from = frame_at(lock(&self.sh.model).start_s.unwrap_or(0.0), f.rate, track.frames());
                // If that is all there is, the check of the whole track too: until then the stream has no end, and would run dry.
                let need = (from + f.rate as u64 / 2).min(track.frames());
                if (track.available() < need || need == track.frames() && !track.is_complete()) && track.failure().is_none() {
                    std::thread::sleep(STALL_POLL);
                    return;
                }
                if let Err(why) = self.start_session(track, epoch) {
                    self.fail(epoch, why);
                }
            }
            SlotView::Failed(e) => self.fail(epoch, (error_code(e), format!("the track did not load: {e}"))),
            SlotView::Loading => {}
            // Selected, and its load not begun yet: the loader's thread is still busy giving up another one.
            SlotView::Empty if self.sh.loader.snapshot().active => {}
            SlotView::Retired | SlotView::Absent | SlotView::Empty => {
                if self.sh.epoch.load(Acquire) == epoch && !self.sh.loader.snapshot().active {
                    self.fail(epoch, (PlayErrorCode::FetchFailed, "the track is not being loaded".into()));
                }
            }
        }
    }

    /// The loader's current row becomes the track to read. Call with the model held.
    fn meta(sh: &Shared, m: &Model, track: &Track, serial: u32, play_serial: u64) -> Option<(TrackMeta, f32)> {
        let item = m.loader_row(sh)?;
        let f = track.format();
        let meta = TrackMeta {
            serial,
            item_id: item.item_id,
            play_serial,
            format: Format { rate_hz: f.rate, bits: f.bits, channels: f.channels },
            dop: music_of(track, &m.parts[m.profile].output)?.dop,
            duration_s: track.duration_s(),
            progress: track.progress(),
        };
        Some((meta, item.trim_db))
    }

    /// The chain for the first track, a filled ring, and the stream.
    fn start_session(&mut self, track: Arc<Track>, epoch: u64) -> Result<(), Why> {
        let f = track.format();
        self.next_serial += 1;
        let (mut chain, stage, reading, paused, preload, in_buffer) = loop {
            let (parts, level, show, changes, soft) = {
                let m = lock(&self.sh.model);
                (m.show.as_ref().map_or(&m.parts[m.profile], |s| &s.parts).clone(), m.level(), m.show.clone(), m.changes[m.profile], m.soft_edges[m.profile])
            };
            let music = music_of(&track, &parts.output).unwrap_or(Music::pcm(f.rate));
            let mut chain = match show.as_ref().and_then(|s| s.take_chain()) {
                Some(chain) => chain,
                None => {
                    let front = self.designer.take(&parts, music).unwrap_or_else(|| Front::make(&parts, music));
                    front.and_then(|front| Chain::new(front, level)).map_err(|e| {
                        (if parts.rate_for(music).is_err() { PlayErrorCode::RateNotSupported } else { PlayErrorCode::DspFailed }, e)
                    })?
                }
            };
            // What a listening test plays is finished already.
            let in_buffer = show.is_none() && changes == Changes::InBuffer && !parts.output.preload && chain.keep();
            if soft && show.is_none() {
                chain.soften();
            }
            let mut m = lock(&self.sh.model);
            if self.sh.epoch.load(Acquire) != epoch {
                self.mode = Mode::Idle;
                return Ok(());
            }
            if show.is_none() && !m.parts[m.profile].same_for(&parts, music) {
                continue; // Chosen anew while this one was made.
            }
            let Some((meta, trim_db)) = Self::meta(&self.sh, &m, &track, self.next_serial, m.play_serial) else {
                return Err((PlayErrorCode::FetchFailed, "the track left the queue".into()));
            };
            m.begun_s = m.start_s.take().unwrap_or(0.0);
            let pos = frame_at(m.begun_s, f.rate, track.frames());
            // The level may have moved while the chain was made; its command, if it is still queued, changes nothing more.
            if m.level() != level {
                chain.start_at(m.level());
            }
            m.tracks = vec![meta.clone()];
            (m.in_buffer, m.jump) = (in_buffer, false);
            let preload = parts.output.preload;
            // What a test plays is no choice of the listener, and nobody is told of it.
            m.playing = Some(if show.is_some() { m.parts[m.profile].clone() } else { parts });
            m.first = self.sh.ring.written();
            let stage = show.map(|show| Stage::new(show, m.version, m.press, m.level()));
            let (now, next) = stage.as_ref().map_or_else(|| (chain.now(), chain.coming()), |s| (s.now(), s.now()));
            (m.loudest, m.coming) = (now, Some(waiting(&m, next)));
            break (chain, stage, Reading { meta, frames: track.frames(), track: Some(track), pos, trim_db }, m.start_paused, preload, in_buffer);
        };
        let mut reading = reading;
        if in_buffer {
            reading.pos = chain.restart_at(reading.meta.serial, chain.frame_from(reading.pos));
        } else {
            chain.restart(reading.meta.serial, reading.pos);
        }
        let arriving = in_buffer && chain.ahead > 0;
        let target = words_in(if stage.is_some() { self.settings.buffer_ms.min(LISTENING_MS) } else { self.settings.buffer_ms }, chain.wire.frame_hz);
        self.sh.target_words.store(target.max(words_in(TAKEN_AT_ONCE_MS + ASKED_MS, chain.wire.frame_hz)), Relaxed);
        dlog!("play: {} Hz to {:?}", f.rate, chain.wire);
        let block = (chain.rate_hz / BLOCKS_PER_S) as usize;
        let output = &chain.parts().output;
        // SOURCE: public | "One second pre-playback mute to give slow update rate PLLs time to properly acquire lock": Signalyst, release notes
        // of HQPlayer Desktop 2.8.0beta6, 2012, https://signalyst.com/hqplayer-desktop-2-8-0beta6-and-network-audio-daemon-1-2-0/
        let lead = (chain.rate_hz as u64 * output.start_silence_ms as u64 / 1000) as usize;
        let quick = output.quick_pause;
        self.mode = Mode::Running(Box::new(Sess { epoch, stream: 0, preload, chain, stage, block, reading, starting: true, lead, paused, quick, waiting: false, in_buffer, outdated: false, parted: false, level: None, goto: None, leaving: false, jump: None, turned: None, was_paused: paused, takes_ms: 0.0, lead_all: lead, arriving, marked: false, failed: None }));
        let began = Instant::now();
        while self.wants_more() {
            // The next track's filter as early as can be: this one may be over soon.
            self.look_ahead().map_err(|e| (PlayErrorCode::DspFailed, e))?;
            if self.produce().map_err(|e| (PlayErrorCode::DspFailed, e))? {
                continue;
            }
            let Mode::Running(s) = &mut self.mode else { break };
            if !s.starting || !s.waiting {
                break;
            }
            if began.elapsed() < START_WAIT { std::thread::sleep(STALL_POLL) } else { (s.starting, s.waiting) = (false, false) }
        }
        let made = self.sh.ring.len_words();
        if let Mode::Running(s) = &mut self.mode {
            s.starting = false;
            let ms = made as f64 / FRAME_WORDS as f64 / s.chain.wire.frame_hz as f64 * 1000.0;
            s.takes_ms = began.elapsed().as_secs_f64() * 1000.0 * (READY_MS as f64 / ms.max(1.0)).min(1.0);
        }
        self.sh.target_words.store(target, Relaxed);
        self.start_stream()
    }

    fn start_stream(&mut self) -> Result<(), Why> {
        let Mode::Running(s) = &mut self.mode else { return Ok(()) };
        let (epoch, wire, paused) = (s.epoch, s.chain.wire, s.paused);
        let mut ep = lock(&self.sh.endpoint);
        if self.sh.epoch.load(Acquire) != epoch {
            drop(ep);
            self.drop_session();
            return Ok(());
        }
        let Some(e) = ep.as_mut() else { return Err((PlayErrorCode::OutputLost, "no output is open".into())) };
        s.stream = e.out.status().map_or(0, |s| s.disconnects) + 1;
        self.sh.counters.set_sent(Loud::plain(lock(&self.sh.model).made_db.unwrap_or(0.0)));
        // The rate is asked for once, and a refusal fails the play: never another rate.
        self.sh.format.store(wire.format.code(), Relaxed);
        let fade_frames = if wire.format == engine_sender::Format::PcmS32 { (wire.frame_hz as f64 * FADE_S) as u32 } else { 0 };
        self.sh.fade_words.store(fade_frames * FRAME_WORDS as u32, Relaxed);
        e.out.set_format(wire.format, wire.frame_hz).and_then(|()| e.out.start()).map_err(|er| match er {
            engine_sender::Error::Format => (PlayErrorCode::RateNotSupported, format!("the target does not take {} Hz{}", wire.rate_hz, ["", " as native DSD", " as DoP"][wire.format.code() as usize - 1])),
            engine_sender::Error::Connect => {
                let m = lock(&self.sh.model);
                match m.memory[m.profile].and_then(|(until, _)| left_s(until)) {
                    Some(s) => (PlayErrorCode::OutOfReach, format!("the target plays from its memory, for about {s:.0} s more, and takes no other stream")),
                    None => (PlayErrorCode::OutputLost, "the target did not take the stream".into()),
                }
            }
            _ => (PlayErrorCode::OutputLost, format!("the stream did not start: {er}")),
        })?;
        e.streaming = true;
        let preload = e.preload;
        let mut m = lock(&self.sh.model);
        if m.jump {
            // Another row was chosen while the stream started: what is asked for now is meant for that one.
            return Ok(());
        }
        if preload {
            // Before anybody can end the stream. It is silent until it has the end, and what it had before is gone.
            m.far = Some(Far::Loading);
            m.frame_hz = wire.frame_hz;
            let profile = m.profile;
            m.memory[profile] = None;
        }
        drop(ep);
        if preload && !m.start_paused && m.start_s.is_none() && self.sh.epoch.load(Acquire) == epoch {
            m.output_rate_hz = Some(wire.rate_hz);
            return Ok(());
        }
        if (preload || s.marked && (m.start_paused != paused || m.start_s.is_some())) && self.sh.epoch.load(Acquire) == epoch {
            // Asked for while the stream started, and nothing in it can be changed, out of reach or with its end in the ring: once more.
            m.start_s = m.start_s.or(Some(m.begun_s));
            drop(m);
            let mut ep = lock(&self.sh.endpoint);
            if self.sh.epoch.load(Acquire) == epoch {
                if let Some(e) = ep.as_mut() {
                    e.end(&self.sh);
                }
                let _g = self.sh.ring.lock();
                self.sh.ring.reset();
                {
                    let mut m = lock(&self.sh.model);
                    (m.far, m.marked) = (None, false);
                }
                lock(&self.sh.hist).clear();
                self.mode = Mode::Loading { epoch };
            }
            return Ok(());
        }
        if self.sh.epoch.load(Acquire) == epoch {
            // What was accepted while the stream started.
            if m.start_paused != paused {
                let on = m.start_paused;
                m.cmds.push_back(Cmd::Pause { on, epoch });
                m.issued += 1;
            }
            if let Some(position_s) = m.start_s.take() {
                m.begun_s = position_s;
                let serial = m.tracks[0].serial;
                m.cmds.push_back(Cmd::Seek { serial, position_s, epoch });
                m.issued += 1;
            }
            m.state = if m.start_paused { Transport::Paused } else { Transport::Playing };
            (m.output_rate_hz, m.frame_hz) = (Some(wire.rate_hz), wire.frame_hz);
        }
        Ok(())
    }

    /// The play of `epoch` did not come to a stream.
    fn fail(&mut self, epoch: u64, (code, detail): Why) {
        dlog!("play failed: {detail}");
        {
            let ep = lock(&self.sh.endpoint);
            let _g = self.sh.ring.lock();
            if self.sh.epoch.load(Acquire) == epoch && !ep.as_ref().is_some_and(|e| e.streaming) {
                self.sh.ring.reset();
            }
        }
        self.drop_session();
        let mut m = lock(&self.sh.model);
        if self.sh.epoch.load(Acquire) == epoch {
            (m.in_buffer, m.coming) = (false, None);
            if m.jump {
                self.mode = Mode::Loading { epoch };
                return;
            }
            m.last_error = Some(PlayError { code, detail, item_id: m.current, play_serial: m.play_serial });
            stopped(&mut m);
            self.sh.loader.stop();
        }
    }

    // ---- running ----

    fn step_running(&mut self) -> bool {
        let Mode::Running(s) = &self.mode else { return false };
        // Each is told once.
        let is_this = |what: &AtomicU64| what.compare_exchange(s.stream, 0, AcqRel, Acquire).is_ok();
        if is_this(&self.sh.counters.lost) {
            let reason = engine_sender::Reason::from_code(self.sh.counters.lost_reason.load(Acquire));
            self.over(Some((PlayErrorCode::OutputLost, lost_text(reason).into())));
            return true;
        }
        if is_this(&self.sh.counters.played_out) && !self.plays_from_memory() {
            self.over(None);
            return true;
        }
        {
            let mut m = lock(&self.sh.model);
            if matches!(m.far, Some(far @ Far::PlaysUntil(_)) if far.left_s().is_none()) {
                drop(m);
                self.over(None);
                return true;
            }
            // Nothing wakes the worker at that time.
            self.stalled = matches!(m.far, Some(Far::PlaysUntil(_))).then_some(HOLD_POLL);
            self.sh.prune_hist(&m);
            self.sh.follow(&mut m);
        }
        if let Err(e) = self.look_ahead() {
            self.over(Some((PlayErrorCode::DspFailed, e)));
            return true;
        }
        let mut progress = false;
        if matches!(&self.mode, Mode::Running(s) if s.leaving && !s.outdated) {
            return false;
        }
        if matches!(&self.mode, Mode::Running(s) if s.jump.is_some() && !s.leaving) {
            match self.step_jump() {
                Ok(true) => {}
                Ok(false) => return true,
                Err(e) => {
                    self.over(Some((PlayErrorCode::DspFailed, e)));
                    return true;
                }
            }
        }
        if matches!(&self.mode, Mode::Running(s) if s.outdated) {
            match self.turn() {
                Ok(done) => progress = done,
                Err(e) => {
                    self.over(Some((PlayErrorCode::DspFailed, e)));
                    return true;
                }
            }
        }
        while matches!(&self.mode, Mode::Running(s) if !s.marked && !s.outdated && (s.jump.is_none() || !self.deep())) && self.wants_more() && lock(&self.sh.model).cmds.is_empty() {
            match self.produce() {
                Ok(true) => progress = true,
                Ok(false) => {
                    self.stalled = Some(STALL_POLL);
                    break;
                }
                Err(e) => {
                    self.over(Some((PlayErrorCode::DspFailed, e)));
                    return true;
                }
            }
        }
        progress
    }

    /// The listener has chosen another row: goes over to it as soon as it can be played. `false`: that is left to a stream of its own.
    fn step_jump(&mut self) -> Result<bool, String> {
        self.stalled = Some(STALL_POLL);
        let Mode::Running(s) = &mut self.mode else { return Ok(true) };
        let since = s.jump.unwrap_or_else(Instant::now);
        let track = match self.sh.loader.wait_current_playable(Duration::ZERO) {
            SlotView::Ready(track) | SlotView::Streaming(track) => track,
            // Not yet: the other music goes on for a moment, and no longer.
            SlotView::Loading | SlotView::Empty if self.sh.loader.snapshot().active => {
                if since.elapsed() > JUMP_WAIT && !s.paused {
                    (s.paused, s.outdated) = (true, true);
                }
                return Ok(true);
            }
            _ => return self.give_way(),
        };
        if self.fills_first()? {
            return Ok(true);
        }
        let Mode::Running(s) = &mut self.mode else { return Ok(true) };
        let f = track.format();
        let mut m = lock(&self.sh.model);
        if self.sh.epoch.load(Acquire) != s.epoch || !m.cmds.is_empty() {
            return Ok(true);
        }
        let from = frame_at(m.start_s.unwrap_or(0.0), f.rate, track.frames());
        let need = (from + f.rate as u64 / 2).min(track.frames());
        if (track.available() < need || need == track.frames() && !track.is_complete()) && track.failure().is_none() {
            if since.elapsed() > JUMP_WAIT && !s.paused {
                (s.paused, s.outdated) = (true, true);
            }
            return Ok(true);
        }
        let parts = m.parts[m.profile].clone();
        let Some(music) = music_of(&track, &parts.output) else { return Ok(true) };
        let other = !s.chain.is_for(&parts, music);
        if other {
            match if s.chain.can_become(&parts, music) { self.designer.look(&parts, music, |f| s.chain.fits(f)) } else { Some(false) } {
                Some(false) => {
                    drop(m);
                    return self.give_way();
                }
                None => {
                    self.designer.prepare(&parts, music);
                    return Ok(true);
                }
                Some(true) => {}
            }
        }
        self.next_serial += 1;
        let Some((meta, trim_db)) = Self::meta(&self.sh, &m, &track, self.next_serial, m.play_serial) else {
            drop(m);
            return self.give_way();
        };
        m.begun_s = m.start_s.take().unwrap_or(0.0);
        m.tracks = vec![meta.clone()];
        (m.playing, m.apply_now, m.marked) = (Some(parts.clone()), false, false);
        m.state = if m.start_paused { Transport::Paused } else { Transport::Playing };
        (m.output_rate_hz, m.frame_hz) = (Some(s.chain.wire.rate_hz), s.chain.wire.frame_hz);
        s.paused = m.start_paused;
        drop(m);
        if let Some(front) = if other { self.designer.take(&parts, music) } else { None } {
            s.chain.change(front?, self.helper.as_ref())?;
        }
        (s.goto, s.outdated, s.parted, s.jump, s.failed) = (Some(Goto::Source(from, meta.clone())), true, true, None, None);
        s.reading = Reading { meta, frames: track.frames(), track: Some(track), pos: from, trim_db };
        Ok(true)
    }

    /// What was chosen cannot go out in this stream, or not at all: the stream is ended quietly, and it is begun like any other.
    fn give_way(&mut self) -> Result<bool, String> {
        let Mode::Running(s) = &mut self.mode else { return Ok(false) };
        let epoch = s.epoch;
        self.sh.leaving.store(leaving::QUIET, Release);
        (s.leaving, s.outdated) = (true, true);
        // Longer than the callback leaves between two requests of the target.
        let until = Instant::now() + 2 * JUMP_WAIT;
        while !self.turn()? && Instant::now() < until {
            std::thread::sleep(STALL_POLL);
        }
        {
            let mut ep = lock(&self.sh.endpoint);
            if let Some(e) = ep.as_mut().filter(|_| self.sh.epoch.load(Acquire) == epoch) {
                e.wait_quiet(&self.sh);
                e.end(&self.sh);
                e.streaming = false;
                let _g = self.sh.ring.lock();
                self.sh.ring.reset();
            }
        }
        self.drop_session();
        let mut m = lock(&self.sh.model);
        if self.sh.epoch.load(Acquire) == epoch {
            (m.in_buffer, m.coming) = (false, None);
            // Whatever has been chosen meanwhile is what the loader has now.
            self.load_alone(&m);
            self.mode = Mode::Loading { epoch };
        }
        Ok(false)
    }

    /// The row that was chosen did not fit beside the one that was heard, and that is let go of now: once more.
    fn load_alone(&self, m: &Model) {
        if let (SlotView::Failed(LoadError::OverBudget), Some(id)) = (self.sh.loader.current(), m.current) {
            let _ = self.sh.loader.select(id.as_str());
        }
    }

    /// Another choice for the music that plays, and what the next track will need: both are made while the music goes on.
    fn look_ahead(&mut self) -> Result<(), String> {
        let Mode::Running(s) = &mut self.mode else { return Ok(()) };
        if s.marked || s.jump.is_some() || s.stage.is_some() {
            return Ok(());
        }
        let another = lock(&self.sh.model).apply_now && s.reading.pos < s.reading.frames;
        if another && self.fills_first()? {
            return Ok(());
        }
        let Mode::Running(s) = &mut self.mode else { return Ok(()) };
        let music = s.reading.meta.music();
        let mut m = lock(&self.sh.model);
        let parts = m.parts[m.profile].clone();
        if m.apply_now && self.sh.epoch.load(Acquire) == s.epoch {
            if s.reading.pos >= s.reading.frames {
                // Nothing is left to change it for, unless a seek goes back. `pump` has the filter for the next track made, and one is made at a time.
                return Ok(());
            }
            if !s.chain.is_for(&parts, music) {
                match self.designer.take(&parts, music) {
                    None => {
                        self.designer.prepare(&parts, music);
                        self.stalled = Some(HOLD_POLL);
                        return Ok(());
                    }
                    Some(front) => {
                        let front = front?;
                        if s.in_buffer && front.lifts() {
                            // From here on this stream has its changes behind the buffer: the constant this shaper adds cannot be taken back.
                            if s.outdated || s.parted || s.chain.crossing() || !m.cmds.is_empty() {
                                self.designer.put_back(&parts, music, front);
                                self.stalled = Some(STALL_POLL);
                                return Ok(());
                            }
                            (s.in_buffer, m.in_buffer) = (false, false);
                            s.chain.keep_no_more();
                        }
                        if !s.chain.fits(&front) {
                            // The filter came to another rate than it offers: this choice is for the next stream.
                            m.apply_now = false;
                            return Ok(());
                        }
                        s.chain.change(front, self.helper.as_ref())?;
                        if s.in_buffer {
                            (s.goto, s.outdated, s.parted) = (s.goto.take().or(Some(Goto::Here)), true, true);
                        }
                    }
                }
            }
            m.apply_now = false;
            m.playing = Some(parts);
            return Ok(());
        }
        if !m.awaiting {
            if let SlotView::Ready(t) | SlotView::Streaming(t) = self.sh.loader.next() {
                if let Some(next) = music_of(&t, &parts.output).filter(|n| !s.chain.is_for(&parts, *n)) {
                    self.designer.prepare(&parts, next);
                }
            }
        }
        Ok(())
    }

    /// The stream has gone out whole. With a target that preloads the play goes on for as long as the stream lasts.
    fn plays_from_memory(&self) -> bool {
        let Mode::Running(s) = &self.mode else { return false };
        let mut m = lock(&self.sh.model);
        if m.far != Some(Far::Loading) || self.sh.epoch.load(Acquire) != s.epoch {
            return false;
        }
        self.sh.plays_from_memory(&mut m);
        m.state = Transport::Playing;
        true
    }

    /// Makes one block and puts it into the ring. `false`: there is nothing to make yet, look again shortly.
    fn produce(&mut self) -> Result<bool, String> {
        let helper = self.helper.as_ref();
        let Mode::Running(s) = &mut self.mode else { return Ok(false) };
        // Behind a change there must be something, be it silence.
        let drafted = self.turning.as_ref().map(|t| t.draft.words() < t.ready);
        let low = drafted == Some(true) || drafted.is_none() && self.sh.ring.len_words() < (self.sh.target_words.load(Relaxed) / 4).max(words_in(ASKED_MS, s.chain.wire.frame_hz));
        if s.marked {
            return Ok(false);
        }
        if let Some(stage) = s.stage.as_mut().filter(|_| s.lead == 0) {
            stage.play(s.block, s.paused, s.reading.meta.serial, &mut self.made);
            let (sounds, epoch) = (stage.sounds().filter(|_| !s.paused), s.epoch);
            self.push(Kind::Track)?;
            if let Some(press) = sounds {
                let mut m = lock(&self.sh.model);
                if self.sh.epoch.load(Acquire) == epoch && m.sounds.is_none_or(|s| s.0 != press) {
                    m.sounds = Some((press, self.sh.ring.written()));
                }
            }
            return Ok(true);
        }
        if s.paused {
            s.lead = 0;
            self.made.words.clear();
            if !s.in_buffer {
                s.chain.play_out(&mut self.made, helper)?;
            }
            // SOURCE: public | the two ways to pause, "Quick pause": Signalyst, HQPlayer Desktop User Manual 6.3.0 (2026), section 4.2, p. 15,
            // https://signalyst.com/hqplayer-desktop/
            if self.made.words.is_empty() && s.quick && !s.chain.rested() && !s.chain.crossing() {
                match s.chain.ringing_out().max(s.chain.settle()) {
                    0 => s.chain.rest(&mut self.made, helper)?,
                    left => s.chain.silence(Kind::Paused, left.min(s.block), &mut self.made, helper)?,
                }
            }
            if self.made.words.is_empty() {
                if s.quick && s.chain.rested() { s.chain.pattern(s.block, &mut self.made) } else { s.chain.silence(Kind::Paused, s.block, &mut self.made, helper)? }
            }
            self.push(Kind::Paused)?;
            return Ok(true);
        }
        if s.lead > 0 {
            let frames = s.lead.min(s.block);
            s.lead -= frames;
            s.chain.silence(Kind::Idle, frames, &mut self.made, helper)?;
            self.push(Kind::Idle)?;
            return Ok(true);
        }
        if s.arriving {
            Self::come_ahead(&self.sh, s, &self.designer, &mut self.samples, &mut self.next_serial, helper)?;
            if s.chain.skip_ahead() {
                s.chain.from_silence();
                s.chain.arrive(false, false, helper)?;
                s.arriving = false;
            }
        }
        let mut end = false;
        while s.chain.pending() < s.block {
            match Self::pump(&self.sh, s, &self.designer, &mut self.samples, &mut self.next_serial, helper)? {
                Pump::Fed => {}
                Pump::Short => {
                    s.waiting |= s.starting;
                    break;
                }
                Pump::End => {
                    end = true;
                    break;
                }
            }
        }
        let between = s.reading.pos >= s.reading.frames;
        while !end && between && low && !s.starting && !s.chain.closed() && s.chain.pending() < s.block {
            // The track is over and the next one is late: this one's last samples need not wait for it.
            s.chain.end(s.chain.source_frames(s.block), helper)?;
        }
        let pending = s.chain.pending();
        if pending >= s.block || pending > 0 && s.chain.closed() {
            if s.waiting && s.in_buffer && !s.starting && drafted.is_none() {
                // The silence that waits in the ring is not needed any more.
                (s.waiting, s.outdated, s.parted) = (false, true, true);
                return Ok(true);
            }
            s.waiting = false;
            s.chain.play(s.chain.next_run(s.block), &mut self.made, helper)?;
            self.push(Kind::Track)?;
            return Ok(true);
        }
        // A stream that has not started and holds all its music already gets its end at once: the target takes all of that in one go, and with no
        // end behind it silence would follow.
        if !low && !(end && s.starting) {
            return Ok(false);
        }
        let ringing = s.chain.ringing_out();
        if end && s.jump.is_none() && ringing > 0 {
            s.chain.silence(Kind::Idle, ringing.min(s.block), &mut self.made, helper)?;
            self.push(Kind::Track)?;
            return Ok(true);
        }
        if end && s.jump.is_none() {
            {
                // Not over the head of a seek or a pause that was accepted for this stream.
                let mut m = lock(&self.sh.model);
                if !m.cmds.is_empty() || self.sh.epoch.load(Acquire) != s.epoch {
                    return Ok(false);
                }
                m.marked = true;
            }
            s.chain.tail(&mut self.made, helper)?;
            s.marked = true;
            let (mut left, block) = (s.chain.settle(), s.block);
            self.push(Kind::Track)?;
            // The ring has room for it: a second at most, behind no more than its target of half a second.
            while left > 0 {
                let Mode::Running(s) = &mut self.mode else { break };
                s.chain.silence(Kind::Idle, left.min(block), &mut self.made, self.helper.as_ref())?;
                left = left.saturating_sub(block);
                self.push(Kind::Track)?;
            }
            self.made.words.clear();
            self.push(Kind::End)?;
            return Ok(true);
        }
        if s.starting {
            return Ok(false);
        }
        if !s.waiting {
            s.waiting = true;
            self.sh.counters.waits.fetch_add(1, Relaxed);
        }
        if s.preload {
            // It would keep the silence. The callback waits, as long as the target does.
            return Ok(false);
        }
        if s.in_buffer {
            if drafted.is_none() && s.chain.sounds_on() {
                return self.turn_down_the_end();
            }
            self.made.words.clear();
        } else {
            s.chain.play_out(&mut self.made, helper)?;
        }
        if self.made.words.is_empty() {
            s.chain.silence(Kind::Waiting, s.block, &mut self.made, helper)?;
        }
        self.push(Kind::Waiting)?;
        Ok(true)
    }

    /// Feeds the chain a little more of the track, or of the next one.
    fn pump(sh: &Shared, s: &mut Sess, designer: &Designer, samples: &mut Vec<i32>, next_serial: &mut u32, helper: Option<&Helper>) -> Result<Pump, String> {
        let end = |s: &mut Sess| -> Result<Pump, String> {
            if !s.chain.closed() {
                if !s.chain.ending() {
                    s.chain.go_out(helper)?;
                }
                s.chain.end(s.chain.source_frames(s.block), helper)?;
            }
            Ok(if s.chain.closed() { Pump::End } else { Pump::Fed })
        };
        if s.failed.is_some() || s.jump.is_some() && (s.reading.track.is_none() || s.reading.pos >= s.reading.frames || s.reading.meta.progress.failure().is_some()) {
            return end(s);
        }
        let r = &mut s.reading;
        if let Some(track) = r.track.as_ref().filter(|_| r.pos < r.frames) {
            let ch = r.meta.format.channels as usize;
            if let Some(look) = s.chain.enters().filter(|_| r.pos == 0) {
                samples.resize(look * ch, 0);
                let n = track.read(0, samples);
                if (n as u64) < r.frames.min(look as u64) && r.meta.progress.failure().is_none() {
                    return Ok(Pump::Short);
                }
                s.chain.enter(&samples[..n * ch], ch, r.meta.format.bits, r.trim_db, r.meta.serial, helper)?;
                return Ok(Pump::Fed);
            }
            samples.resize(s.chain.source_frames(s.block) * ch, 0);
            let n = track.read(r.pos, samples);
            if n == 0 {
                // Never a guess: what is not decoded is waited for, or the load has failed.
                return match r.meta.progress.failure() {
                    None => Ok(Pump::Short),
                    Some(e) => {
                        s.failed = Some((e, r.meta.item_id));
                        end(s)
                    }
                };
            }
            s.chain.feed(&samples[..n * ch], ch, r.meta.format.bits, r.trim_db, r.meta.serial, r.pos, helper)?;
            r.pos += n as u64;
            return Ok(Pump::Fed);
        }
        r.track = None;
        // Its samples are all read, but its checksum may still fail, and the loader moves on only from a whole track.
        if let Some(e) = r.meta.progress.failure() {
            s.failed = Some((e, r.meta.item_id));
            return end(s);
        }
        if !r.meta.progress.is_complete() {
            return Ok(Pump::Short);
        }
        let mut m = lock(&sh.model);
        // A command first: a seek accepted now is meant for the track that is still heard. And only for this play: a stop or
        // a start since has moved the epoch and owns the loader.
        if !m.cmds.is_empty() || sh.epoch.load(Acquire) != s.epoch {
            return Ok(Pump::Short);
        }
        if !m.awaiting && matches!(sh.loader.current(), SlotView::Streaming(_)) {
            // Whole, but the loader has not taken the result yet.
            return Ok(Pump::Short);
        }
        let view = if m.awaiting { sh.loader.current() } else { sh.loader.next() };
        match view {
            SlotView::Ready(t) | SlotView::Streaming(t) => {
                let parts = m.parts[m.profile].clone();
                let Some(music) = music_of(&t, &parts.output) else { return Ok(Pump::Short) };
                let other = !s.chain.is_for(&parts, music);
                let same_music = s.chain.music() == music;
                if same_music && s.chain.ending() {
                    // Its end began before this track was the next one, and cannot be taken back.
                    drop(m);
                    s.chain.end(s.chain.source_frames(s.block), helper)?;
                    return Ok(Pump::Fed);
                }
                if other {
                    match if s.chain.can_become(&parts, music) { designer.look(&parts, music, |f| s.chain.fits(f)) } else { Some(false) } {
                        // Another stream: `over` starts it when this one has played out.
                        Some(false) => {
                            drop(m);
                            return end(s);
                        }
                        None => {
                            designer.prepare(&parts, music);
                            return Ok(Pump::Short);
                        }
                        Some(true) if !same_music && !s.chain.pushed_out() => {
                            // The processes ahead of the filter are made anew for other music. The last of this track first, a block at a
                            // time: the ring is filled in between.
                            drop(m);
                            s.chain.push_out(s.chain.source_frames(s.block), helper)?;
                            return Ok(Pump::Fed);
                        }
                        Some(true) => {}
                    }
                }
                if !m.awaiting && sh.loader.advance().is_err() {
                    return Ok(Pump::Short);
                }
                *next_serial += 1;
                let play_serial = r.meta.play_serial + 1;
                let Some((meta, trim_db)) = Self::meta(sh, &m, &t, *next_serial, play_serial) else { return Ok(Pump::Short) };
                m.awaiting = false;
                m.tracks.push(meta.clone());
                *r = Reading { meta, frames: t.frames(), track: Some(t), pos: 0, trim_db };
                if other {
                    m.playing = Some(parts.clone());
                    m.apply_now = false;
                }
                drop(m);
                if let Some(Ok(front)) = if other { designer.take(&parts, music) } else { None } {
                    s.chain.change(front, helper)?;
                }
                Ok(Pump::Fed)
            }
            SlotView::Empty if !m.awaiting => {
                // Put off because the RAM was full: it is loaded once it is the current row.
                m.awaiting = sh.loader.advance().is_ok();
                Ok(Pump::Short)
            }
            SlotView::Loading | SlotView::Empty if sh.loader.snapshot().active => Ok(Pump::Short),
            // None, or one that failed: `over` finds out which.
            _ => {
                drop(m);
                end(s)
            }
        }
    }

    /// Puts what the chain made (or the end mark) into the ring, or into the draft of a change.
    fn push(&mut self, kind: Kind) -> Result<(), String> {
        let Mode::Running(s) = &self.mode else { return Ok(()) };
        if self.made.words.is_empty() && kind != Kind::End {
            return Ok(());
        }
        let meta = BlockMeta { epoch: s.epoch, kind, loud: self.made.loud };
        let parts = |mut start: u64| {
            let mut frame = self.made.first;
            self.made.parts.iter().filter(move |_| kind != Kind::End).map(move |part| {
                let run = Hist { start, frame, part: *part };
                start += (part.frames * FRAME_WORDS) as u64;
                frame += part.frames as u64;
                run
            })
        };
        const FULL: &str = "the ring has no room for a block";
        if let Some(t) = &mut self.turning {
            let _g = self.sh.ring.lock();
            t.hist.extend(parts(t.draft.place()));
            if !self.sh.ring.add(&mut t.draft, &self.made.words, meta) {
                return Err(FULL.into());
            }
        } else {
            let _g = self.sh.ring.lock();
            // Given up while it was made: nothing of it reaches the ring.
            if self.sh.epoch.load(Acquire) == s.epoch {
                // The record of what it is goes first: whoever sees the words taken finds it.
                lock(&self.sh.hist).extend(parts(self.sh.ring.written()));
                if !self.sh.ring.push(&self.made.words, meta) {
                    return Err(FULL.into());
                }
            }
        }
        let mut m = lock(&self.sh.model);
        // After a stop these are no longer this play's.
        if self.sh.epoch.load(Acquire) == s.epoch {
            m.made_db = Some(s.now().gain_db);
            m.coming = Some(coming(&m, s));
            m.loudest = m.loudest.or(self.made.loud);
        }
        Ok(())
    }

    // ---- changes in what waits ----

    /// The ring holds what the target takes while a change is made, and once more. With less it could run dry, and with one change behind the other it would:
    /// each leaves [`READY_MS`] behind it.
    fn deep(&self) -> bool {
        let Mode::Running(s) = &self.mode else { return true };
        s.marked || !s.in_buffer || self.sh.ring.len_words() >= words_in(asks_in(s.takes_ms) * ASKED_MS + READY_MS, s.chain.wire.frame_hz) || !self.wants_more()
    }

    /// Before a change: one more block of the play as it was, if the ring is not [`deep`](Self::deep). `false`: the change can be made now. That is so too
    /// where there is nothing more to put in: at the end of a track, or with a slow server.
    fn fills_first(&mut self) -> Result<bool, String> {
        let deep = self.deep();
        let Mode::Running(s) = &mut self.mode else { return Ok(false) };
        if deep || s.parted {
            return Ok(false);
        }
        let paused = std::mem::replace(&mut s.paused, s.was_paused);
        let made = self.produce();
        if let Mode::Running(s) = &mut self.mode {
            s.paused = paused;
        }
        made
    }

    /// Makes what waits in the ring anew, as the play is to be now. `false`: not possible yet, look again shortly.
    fn turn(&mut self) -> Result<bool, String> {
        if let Mode::Running(s) = &mut self.mode {
            if self.sh.epoch.load(Acquire) != s.epoch {
                s.outdated = false;
                return Ok(true);
            }
            let only_level = s.level.is_some() && s.goto.is_none() && !s.leaving && s.paused == s.was_paused;
            if only_level && s.paused && s.chain.rested() {
                // Nobody hears it, and the pattern is to stay as it is.
                s.level.take().into_iter().for_each(|level| s.chain.set_level(level));
                s.outdated = false;
                let mut m = lock(&self.sh.model);
                m.coming = m.coming.map(|_| coming(&m, s));
                return Ok(true);
            }
            let apart = APART.max(Duration::from_secs_f64(s.takes_ms * 2.0 / 1000.0));
            let wait = s.turned.filter(|_| only_level).and_then(|t| apart.checked_sub(t.elapsed())).filter(|w| !w.is_zero());
            if self.fills_first()? {
                (self.stalled, self.held) = (Some(Duration::ZERO), true);
                return Ok(false);
            }
            if let Some(wait) = wait {
                (self.stalled, self.held) = (Some(wait), true);
                return Ok(false);
            }
        }
        let takes_ms = if let Mode::Running(s) = &self.mode { s.takes_ms } else { 0.0 };
        let asks = asks_in(takes_ms) as f64;
        let leads = if takes_ms < SLOW_MS { LEADS_MS } else { [0.0, 1.0, 2.0, 4.0, 10.0].map(|n| (asks + n) * ASKED_MS as f64 + 1.0) };
        for lead_ms in leads {
            if self.go_back() {
                return Ok(true);
            }
            let began = Instant::now();
            let turned = self.try_turn(lead_ms)?;
            if let Mode::Running(s) = &mut self.mode {
                s.takes_ms = began.elapsed().as_secs_f64() * 1000.0;
            }
            match turned {
                Turned::Done => {
                    if let Mode::Running(s) = &mut self.mode {
                        (s.outdated, s.parted, s.level, s.goto) = (false, false, None, None);
                        (s.turned, s.was_paused) = (Some(Instant::now()), s.paused);
                    }
                    return Ok(true);
                }
                Turned::Late => {}
                Turned::Full => break,
                Turned::Over => {
                    let Mode::Running(s) = &mut self.mode else { return Ok(true) };
                    s.outdated = false;
                    if let Some(Goto::Source(from, track)) = s.goto.take().filter(|_| !s.leaving) {
                        // The end was read already, and this is to go on elsewhere: in a stream of its own.
                        let position_s = from as f64 / track.format.rate_hz as f64;
                        let mut m = lock(&self.sh.model);
                        if self.sh.epoch.load(Acquire) == s.epoch && !m.jump {
                            begin(&mut m, track.item_id, position_s, s.paused);
                        }
                        drop(m);
                        return self.give_way().map(|_| true);
                    }
                    return Ok(true);
                }
            }
        }
        self.stalled = Some(STALL_POLL);
        Ok(false)
    }

    /// A seek waited, or came too late, and what was made meanwhile went on into the next track: the one it is meant for is loaded again and played from there,
    /// as the control side does it when the worker has gone on.
    fn go_back(&mut self) -> bool {
        let Mode::Running(s) = &mut self.mode else { return false };
        let mut m = lock(&self.sh.model);
        // The loader may be a step ahead of what is read: it has let go of the track too then.
        if s.leaving || !matches!(&s.goto, Some(Goto::Source(_, track)) if track.serial != s.reading.meta.serial || m.awaiting) {
            return false;
        }
        let Some(Goto::Source(to, track)) = s.goto.take() else { return false };
        // Another row may have been chosen since, and counts.
        if self.sh.epoch.load(Acquire) == s.epoch && !m.jump && s.jump.is_none() && self.sh.loader.select(track.item_id.as_str()).is_ok() {
            let paused = m.state == Transport::Paused;
            begin_beside(&mut m, track.item_id, to as f64 / track.format.rate_hz as f64, paused);
            m.known = Some(track);
            s.jump = Some(Instant::now());
        }
        true
    }

    /// Feeds the chain until it knows enough of what comes to choose the length of a change: 90 ms, or what there is.
    fn come_ahead(sh: &Shared, s: &mut Sess, designer: &Designer, samples: &mut Vec<i32>, next_serial: &mut u32, helper: Option<&Helper>) -> Result<(), String> {
        let span = (s.chain.rate_hz as f64 * dsp_change::LONGEST_S) as usize;
        while s.chain.pending() < s.chain.ahead + span {
            // Into the next track only from where it is anyway: a change that comes too late must be able to begin once more.
            if s.goto.is_some() && s.reading.pos >= s.reading.frames {
                break;
            }
            if !matches!(Self::pump(sh, s, designer, samples, next_serial, helper)?, Pump::Fed) {
                break;
            }
        }
        Ok(())
    }

    fn try_turn(&mut self, lead_ms: f64) -> Result<Turned, String> {
        let helper = self.helper.as_ref();
        let Mode::Running(s) = &mut self.mode else { return Ok(Turned::Done) };
        let frame_hz = s.chain.wire.frame_hz;
        let Some((claimed, way)) = self.sh.ring.claimed() else { return Ok(Turned::Over) };
        let first = lock(&self.sh.model).first;
        let last = way.unwrap_or(self.sh.ring.written());
        let at = (claimed + (frame_hz as f64 * lead_ms / 1000.0) as u64 * FRAME_WORDS as u64).min(last);
        let Some(mut spot) = Spot::find(&self.sh, &s.chain, at, last) else { return Ok(Turned::Done) };
        let behind = s.chain.changed_until().saturating_sub(spot.frame);
        if behind > 0 && behind <= (words_in(BEHIND_MS, frame_hz) / FRAME_WORDS) as u64 {
            spot = Spot::find(&self.sh, &s.chain, (spot.at + behind * FRAME_WORDS as u64).min(last), last).unwrap_or(spot);
        }
        let Spot { at, frame, there, run, into } = spot;
        if at < claimed {
            return Ok(Turned::Full);
        }
        // What the callback has not begun to read must all be there again: it takes more at once then.
        let ready = if claimed <= first { words_in(TAKEN_AT_ONCE_MS + ASKED_MS, frame_hz) } else { words_in(READY_MS, frame_hz) };
        let block = (frame_hz / BLOCKS_PER_S) as usize * FRAME_WORDS;
        let draft = self.sh.ring.draft();
        if !self.sh.ring.has_room(&draft, ready + 4 * block, 32) {
            return Ok(Turned::Full);
        }

        // Back to there, and the play as it is to be.
        let was = (s.lead, s.waiting, s.marked);
        s.chain.leave(frame, there, Self::lies(&self.sh, s, at, frame));
        s.marked = false;
        let sounded = run.part.kind == Kind::Track;
        let ends = s.leaving;
        let to_silence = s.paused || ends;
        let mut whole = false;
        let goto = s.goto.clone().filter(|_| !ends).and_then(|g| {
            let r = &mut s.reading;
            if r.track.is_none() {
                // Read to its end and let go of. The loader has it for as long as it has not gone on.
                let m = lock(&self.sh.model);
                r.track = match self.sh.loader.current() {
                    SlotView::Ready(t) | SlotView::Streaming(t) if !m.awaiting => Some(t),
                    _ => None,
                };
            }
            r.track.as_ref()?;
            match g {
                Goto::Source(to, _) => Some(s.chain.frame_from(to)),
                Goto::Here if run.part.track == r.meta.serial => Some(s.chain.place_of(run.part.pos + if sounded { into } else { 0 })),
                // The border to the next track lies in the ring: the filter takes over where it has been put, behind it.
                Goto::Here => None,
            }
        });
        match goto {
            Some(to) => {
                s.reading.pos = s.chain.restart_at(s.reading.meta.serial, to);
                whole = to == 0 && matches!(s.goto, Some(Goto::Source(..)));
            }
            None => s.chain.wind(s.chain.music_in(&run.part, into)),
        }
        s.lead = if run.part.kind == Kind::Idle && !s.paused { s.lead_all.saturating_sub(s.chain.place_of(run.frame + into) as usize) } else { 0 };
        if let Some(level) = s.level {
            s.chain.level_from_here(level);
        }
        Self::come_ahead(&self.sh, s, &self.designer, &mut self.samples, &mut self.next_serial, helper)?;
        let there = s.chain.skip_ahead();
        let meets = matches!(s.goto, Some(Goto::Source(..)));
        // With a way into it the other music may still sound under that.
        let leads = s.chain.leads() > 0;
        whole &= !leads;
        // The beginning of a track is heard whole, behind what was there before.
        // Behind the silence in which other music was turned down: it still begins at its beginning.
        whole |= !to_silence && s.lead == 0 && run.part.kind == Kind::Idle && s.chain.begins() && !leads;
        let len = s.chain.arrive(to_silence || whole || !there || s.lead > 0, meets, helper)?;
        s.arriving = !there || s.lead > 0;
        s.waiting = false;
        self.turning = Some(Turning { from: at, draft, ready, hist: std::mem::take(&mut self.spare) });

        if whole || !there || to_silence && goto.is_some() {
            s.chain.silence(Kind::Idle, len, &mut self.made, helper)?;
            s.chain.let_through();
            self.push(Kind::Idle)?;
        } else if to_silence && sounded {
            s.chain.play_unheard(len.min(s.chain.pending()), &mut self.made, helper)?;
            self.push(Kind::Track)?;
        }
        if ends {
            let Mode::Running(s) = &mut self.mode else { return Ok(Turned::Done) };
            s.chain.silence(Kind::Idle, (s.chain.rate_hz / 1000) as usize, &mut self.made, self.helper.as_ref())?;
            self.push(Kind::Idle)?;
            let Mode::Running(s) = &mut self.mode else { return Ok(Turned::Done) };
            s.chain.tail(&mut self.made, self.helper.as_ref())?;
            s.marked = true;
            self.push(Kind::Idle)?;
            self.made.words.clear();
            self.push(Kind::End)?;
        }
        while self.turning.as_ref().is_some_and(|t| t.draft.words() < t.ready && self.sh.ring.has_room(&t.draft, 2 * block, 4)) && matches!(&self.mode, Mode::Running(s) if !s.marked) {
            if !self.produce()? {
                break;
            }
        }
        if self.commit() {
            return Ok(Turned::Done);
        }
        let Mode::Running(s) = &mut self.mode else { return Ok(Turned::Done) };
        s.chain.undo(frame);
        (s.lead, s.waiting, s.marked) = was;
        Self::tell_coming(&self.sh, s);
        Ok(Turned::Late)
    }

    /// Sends the callback to the draft. `false`: it has gone past the place already.
    fn commit(&mut self) -> bool {
        let Some(mut t) = self.turning.take() else { return true };
        let done = self.send_to(&mut t);
        t.hist.clear();
        self.spare = t.hist;
        done
    }
    fn send_to(&self, t: &mut Turning) -> bool {
        let Mode::Running(s) = &self.mode else { return true };
        {
            let _g = self.sh.ring.lock();
            // Given up meanwhile: nothing of it reaches the ring, and there is nothing to be late for.
            if self.sh.epoch.load(Acquire) != s.epoch {
                return true;
            }
            // The record of what it is goes first: whoever sees the words taken finds it.
            let mut hist = lock(&self.sh.hist);
            let before = hist.len();
            hist.extend(t.hist.drain(..));
            if !self.sh.ring.detour(t.from, &t.draft) {
                hist.truncate(before);
                return false;
            }
        }
        lock(&self.sh.model).marked = s.marked;
        true
    }

    /// The music has run out for now: the last of it that waits in the ring is turned down, and silence follows.
    fn turn_down_the_end(&mut self) -> Result<bool, String> {
        let helper = self.helper.as_ref();
        let Mode::Running(s) = &mut self.mode else { return Ok(true) };
        let span = (s.chain.wire.frame_hz as f64 * dsp_change::LONGEST_S) as u64;
        let (Some((claimed, way)), tail) = (self.sh.ring.claimed(), self.sh.ring.written()) else { return Ok(true) };
        if way.is_some() {
            // A change waits, and only what lies ahead of it could be changed. The callback comes to it soon.
            return Ok(false);
        }
        s.chain.hush();
        // Not into what the callback takes next, and not ahead of a change that it has not come to.
        let at = tail.saturating_sub(span * FRAME_WORDS as u64).max(claimed);
        let Some(Spot { at, frame, there, run, into }) = Spot::find(&self.sh, &s.chain, at, tail).filter(|p| p.at < tail && p.run.part.kind == Kind::Track) else { return Ok(true) };
        let music = s.chain.music_in(&run.part, into);
        s.chain.leave(frame, there, Self::lies(&self.sh, s, at, frame));
        let end = s.chain.wind_to(music);
        s.chain.arrive(true, false, helper)?;
        s.chain.end_the_way(end);
        self.turning = Some(Turning { from: at, draft: self.sh.ring.draft(), ready: 0, hist: std::mem::take(&mut self.spare) });
        s.chain.play_unheard(end, &mut self.made, helper)?;
        self.push(Kind::Track)?;
        if !self.commit() {
            // It has taken that already. What is left stays as it was.
            let Mode::Running(s) = &mut self.mode else { return Ok(true) };
            s.chain.undo(frame);
            Self::tell_coming(&self.sh, s);
        }
        Ok(true)
    }

    /// How loud that is what a change at the word `at` of the ring, the stream's frame `frame`, crosses over from: without what is thrown away.
    fn lies(sh: &Shared, s: &Sess, at: u64, frame: u64) -> Loud {
        let end = s.chain.replaces(frame).map_or(u64::MAX, |from| at + (from - frame) * FRAME_WORDS as u64);
        sh.ring.loudest_in(s.epoch, at..end)
    }

    /// The chain is not where it was when it made its last block.
    fn tell_coming(sh: &Shared, s: &Sess) {
        let mut m = lock(&sh.model);
        if sh.epoch.load(Acquire) == s.epoch {
            m.coming = m.coming.map(|_| coming(&m, s));
        }
    }

    /// The stream is over: played out (`None`), or for a reason. When it was played out and there is a next track, that one
    /// starts with a stream of its own.
    fn over(&mut self, why: Option<Why>) {
        let Mode::Running(s) = &self.mode else { return };
        let (epoch, jumping) = (s.epoch, s.jump.is_some());
        let why = match (&s.failed, why) {
            (_, Some((code, detail))) => Some((code, detail, None)),
            (Some((e, item)), None) => Some((error_code(*e), format!("the track broke off: {e}"), Some(*item))),
            (None, None) => None,
        };
        // Who asks for the status or the level at this moment may hold the endpoint, and there is no later look: this one waits for it.
        self.sh.look(lock(&self.sh.endpoint).as_ref());
        self.sh.follow(&mut lock(&self.sh.model));
        {
            let mut ep = lock(&self.sh.endpoint);
            if self.sh.epoch.load(Acquire) == epoch {
                if let Some(e) = ep.as_mut() {
                    e.end(&self.sh);
                    e.streaming = false;
                }
                let _g = self.sh.ring.lock();
                self.sh.ring.reset();
            }
        }
        self.drop_session();
        let mut m = lock(&self.sh.model);
        if self.sh.epoch.load(Acquire) != epoch {
            return;
        }
        (m.in_buffer, m.coming) = (false, None);
        if m.jump || jumping {
            // The listener was faster: another row is selected, and its play begins by itself.
            self.load_alone(&m);
            self.mode = Mode::Loading { epoch };
            return;
        }
        if let Some((code, detail, item)) = why {
            dlog!("play ended: {detail}");
            m.last_error = Some(PlayError { code, detail, item_id: item.or(m.current), play_serial: m.play_serial });
        } else if if m.awaiting { self.sh.loader.snapshot().active } else { self.sh.loader.advance().is_ok() } {
            if let Some(id) = m.loader_row(&self.sh).map(|i| i.item_id) {
                self.sh.epoch.store(epoch + 1, Release);
                let paused = m.state == Transport::Paused;
                begin(&mut m, id, 0.0, paused);
                m.play_serial += 1;
                self.mode = Mode::Loading { epoch: epoch + 1 };
                return;
            }
        }
        stopped(&mut m);
        self.sh.loader.stop();
    }
}

/// Frames with the right markers in a row that make a file DoP.
// SOURCE: own | the same number as dsp_from_dsd::dop::DopReader. Music has them by chance once in 2^256 tries
const DOP_FRAMES: usize = 32;

/// What a track brings. `None`: too little of it is here to tell.
pub(crate) fn music_of(track: &Track, o: &OutputConfig) -> Option<Music> {
    let f = track.format();
    if !o.dop_input || f.bits != 24 || !DOP_RATES.contains(&f.rate) || track.frames() < DOP_FRAMES as u64 {
        return Some(Music::pcm(f.rate));
    }
    let (channels, mut head) = (f.channels as usize, [0; 2 * DOP_FRAMES]);
    let head = &mut head[..DOP_FRAMES * channels];
    if track.read(0, head) < DOP_FRAMES {
        return track.failure().map(|_| Music::pcm(f.rate));
    }
    Some(Music { hz: f.rate, dop: dop_marker(head, channels, None).is_some() })
}

/// The source frame at `position_s`, at most the end.
fn frame_at(position_s: f64, rate_hz: u32, frames: u64) -> u64 {
    ((position_s * rate_hz as f64).round() as u64).min(frames)
}

/// The loudest of the blocks to come: what makes them says so of its own, and a level may wait among the commands. What bass and treble add to
/// that one is under the ceiling the maker knows.
fn coming(m: &Model, s: &Sess) -> Loud {
    let own = s.stage.as_ref().map_or_else(|| s.chain.coming(), |stage| stage.now());
    waiting(m, s.level.map_or(own, |level| own.or(Loud::plain(level.volume_db as f32))))
}
fn waiting(m: &Model, own: Loud) -> Loud {
    m.cmds.iter().fold(own, |loud, c| if let Cmd::Volume(v) = c { loud.or(Loud::plain(*v)) } else { loud })
}

/// The model of a play that is over. The row stays.
pub(crate) fn stopped(m: &mut Model) {
    m.state = Transport::Stopped;
    m.tracks.clear();
    (m.made_db, m.coming) = (None, None);
    m.output_rate_hz = None;
    (m.awaiting, m.marked) = (false, false);
    m.start_s = None;
    m.known = None;
    m.far = None;
    m.playing = None;
    (m.show, m.sounds) = (None, None);
    m.apply_now = false;
}

/// The same while the stream before it goes on until the music is here: what is still made for that one counts.
pub(crate) fn begin_beside(m: &mut Model, id: ItemId, position_s: f64, paused: bool) {
    let coming = m.coming;
    begin(m, id, position_s, paused);
    m.coming = coming;
}

/// The model of a play that begins to load.
pub(crate) fn begin(m: &mut Model, id: ItemId, position_s: f64, paused: bool) {
    stopped(m);
    m.state = Transport::Loading;
    m.current = Some(id);
    m.start_s = Some(position_s);
    m.start_paused = paused;
}
