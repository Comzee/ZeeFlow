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

use crate::audio::{FRAME_WORDS, lost_text};
use crate::chain::{Chain, FADE_S, Front, Helper, Made, Music, dop_marker};
use crate::choice::DOP_RATES;
use crate::design::Designer;
use crate::level::Loud;
use crate::ring::{BlockMeta, CAP_WORDS, Kind};
use crate::OutputConfig;
use crate::shared::*;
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
    /// The end mark is in the ring: nothing follows in this stream.
    marked: bool,
    /// A track broke off. What was decoded of it plays out, then the play ends with this.
    failed: Option<(LoadError, ItemId)>,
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
}

impl Worker {
    pub fn new(sh: Arc<Shared>, settings: Settings) -> std::io::Result<Worker> {
        let helper = if settings.two_threads { Some(Helper::start()?) } else { None };
        Ok(Worker { sh, settings, helper, designer: Designer::start()?, mode: Mode::Idle, made: Made::default(), samples: Vec::new(), next_serial: 0, stalled: None })
    }

    pub fn run(mut self) {
        while !self.sh.shutdown.load(Acquire) {
            self.stalled = None;
            let commands = self.apply_commands();
            if self.step() || commands {
                continue;
            }
            self.sh.wants_wake.store(true, SeqCst);
            // Anything that came since the last look has either been seen here or will unpark the thread.
            if self.has_work() {
                continue;
            }
            *lock(&self.sh.idle) += 1;
            self.sh.idle_cv.notify_all();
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
            || matches!(&self.mode, Mode::Running(s) if c.lost.load(Acquire) == s.stream || c.played_out.load(Acquire) == s.stream || self.stalled.is_none() && !s.marked && self.wants_more())
    }

    /// The play is still wanted and its ring is not full. Of a play that was given up nothing reaches the ring any more: without the
    /// look at the epoch it would never be full.
    fn wants_more(&self) -> bool {
        matches!(&self.mode, Mode::Running(s) if s.epoch == self.sh.epoch.load(Acquire)) && self.sh.ring.len_words() < self.sh.target_words.load(Relaxed)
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
                self.drop_session();
                self.mode = Mode::Loading { epoch };
            }
            Cmd::Volume(db) => {
                if let Mode::Running(s) = &mut self.mode {
                    s.chain.set_volume(db);
                    let mut m = lock(&self.sh.model);
                    m.coming = m.coming.map(|_| coming(&m, &s.chain));
                }
            }
            Cmd::Loudness => {
                if let Mode::Running(s) = &mut self.mode {
                    let mut m = lock(&self.sh.model);
                    let level = m.level();
                    s.chain.set_loudness(level.reference_db, level.ceiling_db);
                    m.coming = m.coming.map(|_| coming(&m, &s.chain));
                }
            }
            Cmd::Pause { on, epoch } => {
                if let Mode::Running(s) = &mut self.mode {
                    if s.epoch == epoch {
                        s.paused = on;
                    }
                }
            }
            Cmd::Seek { serial, position_s, epoch } => {
                if let Mode::Running(s) = &mut self.mode {
                    if s.epoch == epoch && s.reading.meta.serial == serial && !s.marked {
                        let to = frame_at(position_s, s.reading.meta.format.rate_hz, s.reading.frames);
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
        self.mode = Mode::Idle;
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
        let (mut chain, reading, paused, preload) = loop {
            let (parts, level) = {
                let m = lock(&self.sh.model);
                (m.parts[m.profile].clone(), m.level())
            };
            let music = music_of(&track, &parts.output).unwrap_or(Music::pcm(f.rate));
            let front = self.designer.take(&parts, music).unwrap_or_else(|| Front::make(&parts, music));
            let mut chain = front.and_then(|front| Chain::new(front, level)).map_err(|e| {
                (if parts.rate_for(music).is_err() { PlayErrorCode::RateNotSupported } else { PlayErrorCode::DspFailed }, e)
            })?;
            let mut m = lock(&self.sh.model);
            if self.sh.epoch.load(Acquire) != epoch {
                self.mode = Mode::Idle;
                return Ok(());
            }
            if !m.parts[m.profile].same_for(&parts, music) {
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
            m.coming = Some(coming(&m, &chain));
            m.tracks = vec![meta.clone()];
            let preload = parts.output.preload;
            m.playing = Some(parts);
            (m.first, m.loudest) = (self.sh.ring.written(), chain.now());
            break (chain, Reading { meta, frames: track.frames(), track: Some(track), pos, trim_db }, m.start_paused, preload);
        };
        chain.restart(reading.meta.serial, reading.pos);
        let target = words_in(self.settings.buffer_ms, chain.wire.frame_hz);
        self.sh.target_words.store(target.max(words_in(TAKEN_AT_ONCE_MS + ASKED_MS, chain.wire.frame_hz)), Relaxed);
        dlog!("play: {} Hz to {:?}", f.rate, chain.wire);
        let block = (chain.rate_hz / BLOCKS_PER_S) as usize;
        let output = &chain.parts().output;
        // SOURCE: public | "One second pre-playback mute to give slow update rate PLLs time to properly acquire lock": Signalyst, release notes
        // of HQPlayer Desktop 2.8.0beta6, 2012, https://signalyst.com/hqplayer-desktop-2-8-0beta6-and-network-audio-daemon-1-2-0/
        let lead = (chain.rate_hz as u64 * output.start_silence_ms as u64 / 1000) as usize;
        let quick = output.quick_pause;
        self.mode = Mode::Running(Box::new(Sess { epoch, stream: 0, preload, chain, block, reading, starting: true, lead, paused, quick, waiting: false, marked: false, failed: None }));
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
        if let Mode::Running(s) = &mut self.mode {
            s.starting = false;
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
        while matches!(&self.mode, Mode::Running(s) if !s.marked) && self.wants_more() && lock(&self.sh.model).cmds.is_empty() {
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

    /// Another choice for the music that plays, and what the next track will need: both are made while the music goes on.
    fn look_ahead(&mut self) -> Result<(), String> {
        let Mode::Running(s) = &mut self.mode else { return Ok(()) };
        if s.marked {
            return Ok(());
        }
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
                        if !s.chain.fits(&front) {
                            // The filter came to another rate than it offers: this choice is for the next stream.
                            m.apply_now = false;
                            return Ok(());
                        }
                        s.chain.change(front, self.helper.as_ref())?;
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
        let low = self.sh.ring.len_words() < (self.sh.target_words.load(Relaxed) / 4).max(words_in(ASKED_MS, s.chain.wire.frame_hz));
        if s.marked {
            return Ok(false);
        }
        if s.paused {
            s.lead = 0;
            s.chain.play_out(&mut self.made, helper)?;
            // SOURCE: public | the two ways to pause, "Quick pause": Signalyst, HQPlayer Desktop User Manual 6.3.0 (2026), section 4.2, p. 15,
            // https://signalyst.com/hqplayer-desktop/
            if self.made.words.is_empty() && s.quick && !s.chain.rested() {
                match s.chain.ringing_out().max(s.chain.settle()) {
                    0 => s.chain.rest(&mut self.made, helper)?,
                    left => s.chain.silence(Kind::Paused, left.min(s.block), &mut self.made, helper)?,
                }
            }
            if self.made.words.is_empty() {
                if s.quick { s.chain.pattern(s.block, &mut self.made) } else { s.chain.silence(Kind::Paused, s.block, &mut self.made, helper)? }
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
        if end && ringing > 0 {
            s.chain.silence(Kind::Idle, ringing.min(s.block), &mut self.made, helper)?;
            self.push(Kind::Track)?;
            return Ok(true);
        }
        if end {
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
        s.chain.play_out(&mut self.made, helper)?;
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
                s.chain.end(s.chain.source_frames(s.block), helper)?;
            }
            Ok(if s.chain.closed() { Pump::End } else { Pump::Fed })
        };
        if s.failed.is_some() {
            return end(s);
        }
        let r = &mut s.reading;
        if let Some(track) = r.track.as_ref().filter(|_| r.pos < r.frames) {
            let ch = r.meta.format.channels as usize;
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

    /// Puts what the chain made (or the end mark) into the ring.
    fn push(&mut self, kind: Kind) -> Result<(), String> {
        let Mode::Running(s) = &self.mode else { return Ok(()) };
        if self.made.words.is_empty() && kind != Kind::End {
            return Ok(());
        }
        {
            let _g = self.sh.ring.lock();
            // Given up while it was made: nothing of it reaches the ring.
            if self.sh.epoch.load(Acquire) == s.epoch {
                let mut start = self.sh.ring.written();
                // The record of what it is goes first: whoever sees the words taken finds it.
                if kind != Kind::End {
                    let mut hist = lock(&self.sh.hist);
                    for part in &self.made.parts {
                        hist.push_back(Hist { start, part: *part });
                        start += (part.frames * FRAME_WORDS) as u64;
                    }
                }
                if !self.sh.ring.push(&self.made.words, BlockMeta { epoch: s.epoch, kind, loud: self.made.loud }) {
                    return Err("the ring has no room for a block".into());
                }
            }
        }
        let mut m = lock(&self.sh.model);
        // After a stop these are no longer this play's.
        if self.sh.epoch.load(Acquire) == s.epoch {
            m.made_db = Some(s.chain.now().gain_db);
            m.coming = Some(coming(&m, &s.chain));
            m.loudest = m.loudest.or(self.made.loud);
        }
        Ok(())
    }

    /// The stream is over: played out (`None`), or for a reason. When it was played out and there is a next track, that one
    /// starts with a stream of its own.
    fn over(&mut self, why: Option<Why>) {
        let Mode::Running(s) = &self.mode else { return };
        let epoch = s.epoch;
        let why = match (&s.failed, why) {
            (_, Some((code, detail))) => Some((code, detail, None)),
            (Some((e, item)), None) => Some((error_code(*e), format!("the track broke off: {e}"), Some(*item))),
            (None, None) => None,
        };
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
fn music_of(track: &Track, o: &OutputConfig) -> Option<Music> {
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

/// The loudest of the blocks to come: the chain's, or a level that waits among the commands. What bass and treble add to that one is under the
/// ceiling the chain knows.
fn coming(m: &Model, chain: &Chain) -> Loud {
    m.cmds.iter().fold(chain.coming(), |loud, c| if let Cmd::Volume(v) = c { loud.or(Loud::plain(*v)) } else { loud })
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
    m.apply_now = false;
}

/// The model of a play that begins to load.
pub(crate) fn begin(m: &mut Model, id: ItemId, position_s: f64, paused: bool) {
    stopped(m);
    m.state = Transport::Loading;
    m.current = Some(id);
    m.start_s = Some(position_s);
    m.start_paused = paused;
}
