// SPDX-License-Identifier: MIT
//! The host's player core: what stands behind the control server's `Engine` trait.
//!
//! ```text
//! control calls ──> model, commands ──> worker thread ──> ring ──> pull callback ──> sender
//!                                       loader's track in RAM, DSP chain    (real-time thread)
//! ```
//!
//! - **The control side** (every `Engine` call) changes the model and hands the worker commands. It never waits for a
//!   fetch, a filter's design or a connection.
//! - **The worker** (`worker.rs`) owns the DSP chain (`chain.rs`) and keeps the ring filled.
//! - **The callback** (`audio.rs`) takes finished words out of the ring (`ring.rs`) when the target asks. It takes no lock
//!   and allocates nothing.
//! - **An output is opened by the three steps of `engine_control::engine::activate`** and in no other way. After
//!   `mute_and_retire` nothing can be sent.
//!
//! Which DSP parts there are is the caller's choice: it fills a `dsp_api::Registry`, and [`OutputConfig`] names them.

mod audio;
mod chain;
mod choice;
mod design;
mod level;
mod line;
mod listening;
mod ring;
mod shared;
pub mod speed;
mod worker;

use audio::{Events, PullSource};
use choice::{Choice, Parts};
use dsp_api::Registry;
use engine_control::engine::{Apply, Capabilities, Compare, Dsp, DspKind, DspOption, EndpointPermit, Engine, EngineError, Gain, Id, Item, ItemId, Level, Listening, ListeningParts, ListeningStage, Load, Output, OutputLimits, PlaysOn, Start, State, Status};
use engine_loader::{ListError, Loader, SlotView};
use engine_sender::{OutputOptions, Sender};
use level::Loud;
use ring::Kind;
use shared::*;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering::*};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// The highest rate the sender sends.
pub const HIGHEST_RATE_HZ: u32 = 768_000;
/// The name in the config for "no part here".
pub const NONE: &str = "none";

/// PCM beside DSD that is not touched.
// SOURCE: public | Signalyst, HQPlayer Desktop User Manual 6.3.0 (2026), p. 9, https://signalyst.com/hqplayer-desktop/
const DIRECT_DB: f32 = -3.0;

/// The filters for DSD inside FLAC to begin with.
// SOURCE: own | docs/dsp/from-dsd.md, the pair for everything; docs/dsp/dsd-to-dsd.md, the noise filter and the width to start with
pub const DSD_TO_PCM: &str = "dsd-matched";
pub const DSD_TO_DSD: &str = "dsd-dsd-matched";

const TOO_LONG: &str = "the list is longer than max_queue_items";

/// One output: where it is and what is done to its music.
#[derive(Debug, Clone, PartialEq)]
pub struct OutputConfig {
    /// For messages.
    pub id: String,
    /// `zeeflow:<IPv4>:<port>[?pace=<bytes/s>]`.
    pub endpoint: String,
    /// The highest rate its DAC takes. Nothing above it is ever sent; a source above it is converted down, if its filter can do that.
    pub max_rate_hz: u32,
    /// The rates its DAC takes, when some up to the highest are missing. Empty: all of both families.
    pub rates_hz: Vec<u32>,
    /// Which of the rates that fit is sent, by its id for the listener. `None`: `own-family`.
    pub rate: Option<String>,
    /// The DAC's word length, 16 to 32.
    pub bits: u32,
    /// Names from the registry, or [`NONE`]: the choice until the listener makes another. With a filter, music goes out at the
    /// highest rate up to `max_rate_hz`. The first is for music of 44.1 and 48 kHz, the second for higher rates.
    pub filter: String,
    pub filter_hires: String,
    pub dither: String,
    /// In this order, after the volume.
    pub processes: Vec<String>,
    /// In this order, ahead of the filter: at the music's own rate, before the volume.
    pub source_processes: Vec<String>,
    /// `None`: the DAC takes no DSD.
    pub dsd: Option<DsdOutput>,
    /// Look for DSD inside FLAC files (DoP) of 24 bits and 176.4 or 192 kHz. Otherwise such a file is PCM like any other.
    pub dop_input: bool,
    /// The filter that makes PCM of such a file, by its name in `dsp_from_dsd`, and the one that makes DSD of another rate, by its name in
    /// `dsp_dsd_to_dsd`: [`DSD_TO_PCM`] and [`DSD_TO_DSD`] to begin with.
    pub dsd_to_pcm: String,
    pub dsd_to_dsd: String,
    /// The format to begin with, by its id for the listener ("pcm384", "source", "dsd256"). `None`: the highest PCM.
    pub format: Option<String>,
    pub limits: OutputLimits,
    /// The target takes the whole track into its memory first (`protocol/design.md`).
    pub preload: bool,
    /// Takes so many dB off PCM, where a DAC plays PCM louder than DSD: 0 or below.
    pub pcm_trim_db: f32,
    /// Silence at the start of every stream, for a DAC that is mute until it has found the rate: up to 5000.
    pub start_silence_ms: u32,
    /// In a pause the DSP rests and a fixed pattern goes out. Otherwise it makes silence like music.
    pub quick_pause: bool,
}

/// Where a change is made that the listener asks for while music runs: level, pause, place, filter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Changes {
    /// In the finished audio that waits in the ring: what the target has not asked for yet is made anew, and the old goes over into the new along
    /// a curve that lasts 6 to 90 ms, as the music needs it to stay unheard.
    InBuffer,
    /// Behind it, `buffer_ms` later: the level in a straight line of 20 ms, everything else through 10 ms of silence.
    #[default]
    BehindBuffer,
}

impl Changes {
    pub const ALL: [Changes; 2] = [Changes::InBuffer, Changes::BehindBuffer];
    /// The name in the config.
    pub fn name(self) -> &'static str {
        match self {
            Changes::InBuffer => "in-buffer",
            Changes::BehindBuffer => "behind-buffer",
        }
    }
    pub fn of(name: &str) -> Option<Changes> {
        Changes::ALL.into_iter().find(|c| c.name() == name)
    }
}

/// What a DAC takes of DSD.
#[derive(Debug, Clone, PartialEq)]
pub struct DsdOutput {
    /// `Format::DsdU32` (native) or `Format::Dop`.
    pub wire: engine_sender::Format,
    /// 64 to 1024, for DSD64 to DSD1024.
    pub highest: u32,
    /// It takes multiples of 48 kHz too. Most DACs take DSD at multiples of 44.1 kHz only.
    pub both_families: bool,
    /// The name of the modulator, until the listener chooses another.
    pub modulator: String,
    /// DSD that comes inside FLAC goes out bit for bit, at its own rate: no volume, no fade, no process. Needs `dop_input`, and limits that fix the
    /// volume of PCM at -3 dB: the level is the business of a control behind the DAC.
    pub direct: bool,
}

/// What the engine is made from.
pub struct Config {
    /// In the order of the control server's list.
    pub outputs: Vec<OutputConfig>,
    pub registry: Registry,
    pub loader: engine_loader::Config,
    /// The sender's thread asks for `SCHED_FIFO` 99; a start that does not get it fails.
    pub realtime: bool,
    /// The processors the sender's stream thread and its event thread are pinned to.
    pub output_cpu: Option<u32>,
    pub event_cpu: Option<u32>,
    /// Each channel's DSP on a thread of its own.
    pub two_threads: bool,
    /// Milliseconds of finished audio kept ready, 100 to 500. A pause or a volume change is heard this much later.
    pub buffer_ms: u32,
}

/// The player core.
pub struct CoreEngine {
    sh: Arc<Shared>,
    worker: Option<JoinHandle<()>>,
    sender: Sender,
    outputs: Vec<OutputConfig>,
    registry: Registry,
    speeds: speed::Speeds,
    refuse_slow: bool,
    two_threads: bool,
    options: OutputOptions,
    /// The output `enable_endpoint` enabled. Its endpoint is opened at the first play, so the host starts and switches
    /// outputs with the target switched off.
    enabled: Option<Output>,
    capabilities: Capabilities,
    track_check: engine_loader::Config,
    /// The command that told the worker of the last lower ceiling.
    ceiling_told: u64,
    /// What a listening test is made of, from the first wish for one to its end, and what makes its thread give way to the music.
    prep: Option<Arc<listening::Prep>>,
    spare: Option<fn()>,
}

/// Looks an output's parts up and tries them at every rate this output can have, so that a setup that cannot work stops the
/// host at its start and not the music later. Filters are not designed for it.
fn parts_of(registry: &Registry, o: &OutputConfig) -> Result<Arc<Parts>, String> {
    let at = |e: String| format!("output {}: {e}", o.id);
    if !(44_100..=HIGHEST_RATE_HZ).contains(&o.max_rate_hz) {
        return Err(at(format!("the highest rate is {} Hz; it can be 44100 to {HIGHEST_RATE_HZ}", o.max_rate_hz)));
    }
    if let Some(hz) = o.rates_hz.iter().find(|hz| !choice::multiples().any(|r| r == **hz)) {
        return Err(at(format!("a DAC rate of {hz} Hz: it can be 44100 or 48000 times 1, 2, 4, 8 or 16")));
    }
    if !(-20.0..=0.0).contains(&o.pcm_trim_db) || o.start_silence_ms > 5000 {
        return Err(at("PCM can be trimmed by 0 to -20 dB, and the silence at the start last up to 5000 ms".into()));
    }
    if o.dsd.as_ref().is_some_and(|d| d.direct) && !(o.dop_input && [o.limits.min_db(), o.limits.max_db()] == [DIRECT_DB; 2]) {
        return Err(at(format!("DSD passes untouched (direct_dsd) only with dop_input, and with the lowest and the highest volume at {DIRECT_DB} dB: use a volume control behind the DAC")));
    }
    Parts::new(registry, o, Choice::of(o).map_err(at)?).map(Arc::new).map_err(at)
}

impl CoreEngine {
    /// The engine, muted: `engine_control::engine::activate` brings it to an output.
    pub fn new(config: Config, sender: Sender) -> Result<CoreEngine, String> {
        if config.outputs.is_empty() {
            return Err("there is no output".into());
        }
        if !(100..=500).contains(&config.buffer_ms) {
            return Err(format!("a buffer of {} ms: it can be 100 to 500", config.buffer_ms));
        }
        let parts = config.outputs.iter().map(|o| parts_of(&config.registry, o)).collect::<Result<Vec<_>, _>>()?;
        let level = config.outputs[0].limits.start_db();
        let counters = Counters::default();
        counters.set_sent(Loud::plain(level));
        let sh = Arc::new(Shared {
            generation: AtomicU64::new(0),
            epoch: AtomicU64::new(1),
            ring: ring::Ring::new(),
            format: AtomicU32::new(engine_sender::Format::PcmS32.code()),
            counters,
            handed: AtomicU64::new(0),
            runs: shared::Runs::default(),
            heard: AtomicU64::new(0),
            cut: AtomicBool::new(false),
            leaving: AtomicU32::new(shared::leaving::NO),
            fade_words: AtomicU32::new(0),
            model: Mutex::new(Model {
                cmds: VecDeque::new(),
                issued: 0,
                done: 0,
                state: Transport::Stopped,
                items: Vec::new(),
                current: None,
                play_serial: 0,
                last_error: None,
                start_paused: false,
                start_s: None,
                known: None,
                far: None,
                memory: vec![None; parts.len()],
                first: 0,
                loudest: Loud::plain(level),
                ceiling_db: config.outputs.iter().map(|o| o.limits.max_db()).collect(),
                shown: (0, 0.0),
                begun_s: 0.0,
                changes: vec![Changes::default(); parts.len()],
                soft_edges: vec![false; parts.len()],
                in_buffer: false,
                jump: false,
                parts,
                playing: None,
                apply_now: false,
                show: None,
                version: 0,
                press: 0,
                sounds: None,
                profile: 0,
                target_db: level,
                made_db: None,
                coming: None,
                tracks: Vec::new(),
                awaiting: false,
                marked: false,
                output_rate_hz: None,
                frame_hz: 0,
            }),
            hist: Mutex::new(VecDeque::with_capacity(512)),
            changed: Condvar::new(),
            endpoint: Mutex::new(None),
            loader: Loader::start(config.loader.clone()),
            worker: OnceLock::new(),
            shutdown: AtomicBool::new(false),
            idle: Mutex::new(0),
            idle_cv: Condvar::new(),
            wants_wake: AtomicBool::new(false),
            target_words: AtomicUsize::new(0),
        });
        let settings = worker::Settings { two_threads: config.two_threads, buffer_ms: config.buffer_ms };
        let threads = |e: std::io::Error| format!("a DSP thread: {e}");
        let w = worker::Worker::new(sh.clone(), settings).map_err(threads)?;
        let join = chain::start_thread("dsp-0", move || w.run()).map_err(threads)?;
        let _ = sh.worker.set(join.thread().clone());
        Ok(CoreEngine {
            sh,
            worker: Some(join),
            sender,
            outputs: config.outputs,
            registry: config.registry,
            speeds: speed::Speeds::default(),
            refuse_slow: false,
            two_threads: config.two_threads,
            options: OutputOptions { realtime: config.realtime, stream_cpu: config.output_cpu, event_cpu: config.event_cpu },
            enabled: None,
            capabilities: Capabilities {
                formats: vec!["audio/flac".into()],
                max_queue_items: config.loader.max_entries,
                max_track_bytes: Some(config.loader.max_body_bytes),
                features: vec!["trim".into(), "whole_track_in_ram".into(), "listening_test".into()],
            },
            track_check: config.loader,
            ceiling_told: 0,
            prep: None,
            spare: None,
        })
    }

    /// What the parts cost on this computer: from now on it is in the options. With `refuse` a choice that is too much for it is
    /// refused; say so only if it was measured on the processor the DSP runs on.
    pub fn set_speeds(&mut self, speeds: speed::Speeds, refuse: bool) {
        self.speeds = speeds;
        self.refuse_slow = refuse;
    }
    /// What a thread calls first that is to use only the time nobody else needs.
    pub fn set_spare(&mut self, spare: fn()) {
        self.spare = Some(spare);
    }
    /// How changes are made on an output, from its next play on; [`Changes::BehindBuffer`] unless told otherwise. A target that preloads cannot be reached, and
    /// has them behind the buffer whatever is said here.
    pub fn set_changes(&mut self, output: Output, changes: Changes) {
        if let Some(c) = lock(&self.sh.model).changes.get_mut(output.index()) {
            *c = changes;
        }
    }
    /// Whether a play that begins or ends in the middle of a sound, a track of a live album chosen by itself say, gets a way of 80 ms through the silence beside it,
    /// from the next play on. No sample of the music changes, but the stream is longer by the way. Off unless told otherwise; DSD in a file has none.
    pub fn set_soft_edges(&mut self, output: Output, soft: bool) {
        if let Some(s) = lock(&self.sh.model).soft_edges.get_mut(output.index()) {
            *s = soft;
        }
    }
    fn host(&self) -> choice::Host<'_> {
        choice::Host { speeds: &self.speeds, refuse_slow: self.refuse_slow, two_threads: self.two_threads }
    }

    // ---- for tests and diagnostics ----

    /// Waits until every load that is wanted has ended, the end of a stream is known and the worker has nothing left to do: every
    /// command run, the ring at its target. `false` after `timeout`.
    pub fn settle(&self, timeout: Duration) -> bool {
        let deadline = Instant::now() + timeout;
        if !self.sh.loader.wait_idle(timeout) {
            return false;
        }
        // The sender tells of a stream's end a little later, on a thread of its own.
        while lock(&self.sh.endpoint).as_ref().and_then(|e| e.out.status().ok()).is_some_and(|s| s.disconnects > self.sh.counters.ended.load(Acquire)) {
            if Instant::now() >= deadline {
                return false;
            }
            std::thread::sleep(Duration::from_micros(100));
        }
        let mut idle = lock(&self.sh.idle);
        // The turn that is under way may have begun before the last change: wait for one that began after it.
        let start = *idle;
        while *idle < start + 2 {
            if Instant::now() >= deadline {
                return false;
            }
            self.sh.wake();
            idle = self.sh.idle_cv.wait_timeout(idle, Duration::from_millis(5)).unwrap_or_else(|e| e.into_inner()).0;
        }
        true
    }
    /// The sender this engine opens its outputs on.
    pub fn sender(&self) -> &Sender {
        &self.sender
    }
    /// Frames of silence made up because the ring was short.
    pub fn underrun_frames(&self) -> u64 {
        self.sh.counters.underrun_frames.load(Relaxed)
    }
    /// Times the stream carried silence because the next samples had not arrived.
    pub fn waits(&self) -> u64 {
        self.sh.counters.waits.load(Relaxed)
    }
    /// Bytes of RAM the loader's tracks take now.
    pub fn held_bytes(&self) -> u64 {
        self.sh.loader.snapshot().held_bytes
    }

    // ---- the control side's pieces ----

    /// Everything that plays or loads is given up, now: the epoch moves on (work of the old one is dropped wherever it
    /// is), the stream ends, the ring is emptied. Returns the new epoch, and the first frame that did not go out.
    fn silence(&self) -> (u64, Option<shared::Heard>) {
        self.turn_down();
        let epoch = {
            let mut m = lock(&self.sh.model);
            self.sh.follow(&mut m);
            m.in_buffer = false;
            self.sh.epoch.fetch_add(1, AcqRel) + 1
        };
        let mut ep = lock(&self.sh.endpoint);
        if let Some(e) = ep.as_mut() {
            e.end(&self.sh);
        }
        self.sh.leaving.store(shared::leaving::NO, Release);
        let left = self.sh.left();
        if !ep.as_ref().is_some_and(|e| e.streaming) {
            let _g = self.sh.ring.lock();
            self.sh.ring.reset();
        }
        (epoch, left)
    }

    /// Before a stream is ended: what the listener hears last goes down to nothing.
    fn turn_down(&self) {
        let m = lock(&self.sh.model);
        if !m.in_buffer {
            let playing = m.state == Transport::Playing;
            drop(m);
            if let Some(e) = lock(&self.sh.endpoint).as_ref().filter(|_| playing) {
                e.fade_out(&self.sh);
            }
            return;
        }
        if self.sh.left().is_none_or(|l| matches!(l.kind, Kind::Paused | Kind::Waiting)) {
            return;
        }
        let epoch = self.sh.epoch.load(Acquire);
        self.sh.leaving.store(shared::leaving::QUIET, Release);
        self.sh.command(m, Cmd::Leave { epoch });
        if let Some(e) = lock(&self.sh.endpoint).as_ref().filter(|e| e.streaming) {
            e.wait_quiet(&self.sh);
        }
    }

    /// Opens the enabled output's endpoint unless it is open. Nothing is sent before a stream starts.
    fn open_endpoint(&self) -> Result<(), EngineError> {
        let Some(output) = self.enabled else { return Err(EngineError::OutputUnavailable("no output is active")) };
        let mut ep = lock(&self.sh.endpoint);
        if ep.is_none() {
            let o = &self.outputs[output.index()];
            let source = PullSource::new(self.sh.clone(), o.preload);
            let out = self
                .sender
                .open_output(&o.endpoint, &self.options, source, Events { sh: self.sh.clone() })
                .map_err(|_| EngineError::OutputUnavailable("the output did not open"))?;
            // The callbacks of the one before are gone, and this one counts from 0.
            let c = &self.sh.counters;
            for n in [&c.ended, &c.played_out, &c.lost] {
                n.store(0, Release);
            }
            *ep = Some(Endpoint { out, streaming: false, preload: o.preload });
        }
        Ok(())
    }

    /// Loads row `id`, of the new list if there is one, and plays it from there. The addresses have been checked.
    fn play_row(&self, items: Option<&[Item]>, id: ItemId, position_s: f64, paused: bool, new_play: bool) -> Result<(), EngineError> {
        let mut m = lock(&self.sh.model);
        if m.in_buffer {
            // The stream goes on, and with it what is heard, until the other music is here.
            self.sh.follow(&mut m);
            m.jump = true;
            let epoch = self.sh.epoch.load(Acquire);
            return self.play_silenced(m, Cmd::Jump { epoch }, items, id, position_s, paused, new_play, None);
        }
        drop(m);
        let (epoch, _) = self.silence();
        self.play_silenced(lock(&self.sh.model), Cmd::Play { epoch }, items, id, position_s, paused, new_play, None)
    }

    /// The same, once everything is silent, or can be left to the worker.
    #[allow(clippy::too_many_arguments)]
    fn play_silenced(&self, mut m: MutexGuard<'_, Model>, cmd: Cmd, items: Option<&[Item]>, id: ItemId, position_s: f64, paused: bool, new_play: bool, show: Option<Arc<listening::Show>>) -> Result<(), EngineError> {
        if let Some(items) = items {
            self.set_list(&mut m, items, Some(id))?;
        } else {
            self.sh.loader.select(id.as_str()).map_err(|_| EngineError::NoSuchItem)?;
        }
        let known = m.tracks.first().or(m.known.as_ref()).filter(|t| !new_play && t.item_id == id).cloned();
        let begin = if matches!(cmd, Cmd::Jump { .. }) { worker::begin_beside } else { worker::begin };
        begin(&mut m, id, position_s, paused);
        (m.known, m.show) = (known, show);
        if new_play {
            m.play_serial += 1;
            m.last_error = None;
        }
        self.sh.command(m, cmd);
        Ok(())
    }

    /// Something else plays: what a listening test is made of is let go of.
    fn let_go(&self) {
        if let Some(prep) = &self.prep {
            prep.let_go();
        }
    }

    /// Makes the versions of a listening test beside everything else.
    fn make_versions(&self, prep: Arc<listening::Prep>, find: impl FnMut() -> Result<Option<Arc<engine_loader::Track>>, String> + Send + 'static) -> Result<(), EngineError> {
        let (job, spare) = (prep.job(), self.spare);
        std::thread::Builder::new()
            .name("listening".into())
            .spawn(move || {
                if let Some(spare) = spare {
                    spare();
                }
                let made = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| job.work(find)));
                job.done(made.unwrap_or_else(|_| Err("a DSP part failed".into())));
            })
            .map(|_| ())
            .map_err(|_| EngineError::Busy("no thread for the preparation"))
    }

    fn check_items(&self, items: &[Item]) -> Result<(), EngineError> {
        if items.len() > self.capabilities.max_queue_items {
            return Err(EngineError::Busy(TOO_LONG));
        }
        match items.iter().find(|i| self.track_check.check(&i.url).is_err()) {
            Some(i) => Err(EngineError::UrlNotAllowed(i.item_id)),
            None => Ok(()),
        }
    }

    /// Puts the new list into the loader and the model; with `start`, the loader goes to that row.
    fn set_list(&self, m: &mut Model, items: &[Item], start: Option<ItemId>) -> Result<(), EngineError> {
        let list: Vec<_> = items.iter().map(|i| engine_loader::Entry { id: i.item_id.as_str().into(), uri: i.url.clone() }).collect();
        self.sh.loader.set_list(&list, start.as_ref().map(|s| s.as_str())).map_err(|e| match e {
            ListError::Refused(i, _) => EngineError::UrlNotAllowed(items[i].item_id),
            ListError::NoSuchTrack => EngineError::NoSuchItem,
            ListError::CurrentMissing => EngineError::CurrentMissing,
            ListError::Full => EngineError::Busy(TOO_LONG),
        })?;
        m.items = items.to_vec();
        Ok(())
    }

    /// Changes the list around the row that is heard.
    fn replace_around_current(&self, items: &[Item]) -> Result<(), EngineError> {
        let mut m = lock(&self.sh.model);
        self.sh.follow(&mut m);
        if m.state == Transport::Stopped {
            self.set_list(&mut m, items, None)?;
            m.current = m.current.filter(|c| items.iter().any(|i| i.item_id == *c));
            return Ok(());
        }
        let at = items.iter().position(|i| Some(i.item_id) == m.current).ok_or(EngineError::CurrentMissing)?;
        let next = items.get(at + 1).map(|i| i.item_id);
        // A track behind the one heard has samples in the ring.
        if m.tracks.iter().find(|t| Some(t.item_id) != m.current).is_some_and(|fed| next != Some(fed.item_id)) {
            return Err(EngineError::TooLate);
        }
        if m.awaiting && m.loader_row(&self.sh).map(|i| i.item_id) != next {
            // The loader had gone on to the old next row, but nothing of it was used yet: it goes to the new one, or to none.
            if next.is_none() {
                self.sh.loader.stop();
            }
            self.set_list(&mut m, items, next)?;
        } else {
            self.set_list(&mut m, items, None)?;
        }
        drop(m);
        self.sh.wake();
        Ok(())
    }

    fn state_of(m: &Model, heard: Option<Kind>) -> State {
        match m.state {
            Transport::Stopped => State::Stopped,
            Transport::Loading => State::Loading,
            Transport::Paused => State::Paused,
            Transport::Playing if heard == Some(Kind::Waiting) => State::Waiting,
            Transport::Playing => State::Playing,
        }
    }

    /// One entry for each row of the queue.
    fn loads(&self, m: &Model, heard: Option<&TrackMeta>) -> Vec<Load> {
        let of = |v: &SlotView| match v {
            SlotView::Loading | SlotView::Streaming(_) => Load::Loading,
            SlotView::Ready(_) => Load::Ready,
            SlotView::Failed(_) => Load::Failed,
            SlotView::Absent | SlotView::Empty | SlotView::Retired => Load::None,
        };
        m.items
            .iter()
            .zip(self.sh.loader.slots())
            .map(|(i, slot)| match heard.filter(|t| t.item_id == i.item_id) {
                // The loader may have let go of it already, for the track after it.
                Some(t) if t.progress.is_complete() => Load::Ready,
                Some(t) if t.progress.failure().is_some() => Load::Failed,
                Some(_) => Load::Loading,
                None => of(&slot),
            })
            .collect()
    }

    /// The loudest that can still leave, unless a higher level is asked for: of what is made, and of what is to be made.
    fn loudest(&self) -> Loud {
        // Held to the end: no stream begins between these looks.
        let ep = lock(&self.sh.endpoint);
        // The way of a block backwards, or one that moves on meanwhile could be missed. The ring's lock holds the worker off.
        let _g = self.sh.ring.lock();
        let m = lock(&self.sh.model);
        let waiting = self.sh.ring.loudest(self.sh.epoch.load(Acquire));
        let sent = if ep.as_ref().is_some_and(|e| e.streaming) { self.sh.counters.sent() } else { Loud::SILENT };
        // A target that loads the stream will play all of it, what has long left the host too.
        let loaded = if m.far == Some(Far::Loading) { m.loudest } else { Loud::SILENT };
        m.coming.unwrap_or(Loud::plain(m.target_db)).or(waiting).or(sent).or(loaded)
    }

    /// The level of the output in use. No other has one here.
    fn volume_of(&self, output: Output) -> Option<f32> {
        let m = lock(&self.sh.model);
        (m.profile == output.index()).then_some(m.target_db)
    }

    fn pause_command(&self, m: MutexGuard<'_, Model>, on: bool) {
        let epoch = self.sh.epoch.load(Acquire);
        self.sh.command(m, Cmd::Pause { on, epoch });
    }
}

/// What a target that preloads makes impossible, for people.
const NO_PAUSE: &str = "this output's target loads the music into its memory and plays it from there: it cannot be paused";
const NO_SEEK: &str = "the target plays from its memory now and cannot be reached: no seek before it has finished";
const NO_VOLUME: &str = "this output's target has music in its memory, at the level it was made with: stop, set the level, and play again";
const NO_SWITCH: &str = "the target plays from its memory now and cannot be reached: ask for the next track (when: next_track)";

const IN_TEST: &str = "a listening test runs: end it first";
const NO_LOUDER: &str = "a listening test runs at the level it was prepared with: it can be turned down, but not up. End the test to go louder";
const NO_TEST: &str = "no listening test is prepared";
const MADE_AGAIN: &str = "something else was played, so the two versions are being made again";
const NO_VERSION: &str = "there is no such version";

/// A process that keeps peaks under full scale. Every one of them has a name that begins so.
fn is_limiter(name: &str) -> bool {
    name.starts_with("limiter")
}

impl Drop for CoreEngine {
    fn drop(&mut self) {
        if let Some(prep) = &self.prep {
            prep.stop();
        }
        self.sh.shutdown.store(true, Release);
        {
            let _m = lock(&self.sh.model);
            self.sh.epoch.fetch_add(1, AcqRel);
        }
        self.sh.wake();
        // The stream first: the callback must not run while the worker and the ring go away.
        if let Some(mut e) = lock(&self.sh.endpoint).take() {
            e.end(&self.sh);
            let _ = e.out.close();
        }
        if let Some(w) = self.worker.take() {
            let _ = w.join();
        }
    }
}

impl Engine for CoreEngine {
    fn capabilities(&self) -> Capabilities {
        self.capabilities.clone()
    }

    fn status(&self) -> Status {
        let mut m = lock(&self.sh.model);
        let heard = if matches!(m.state, Transport::Playing | Transport::Paused) { self.sh.follow(&mut m) } else { None };
        // Between the start of the stream and its first frame the first track stands at its beginning.
        let track = heard.as_ref().map(|(_, _, t)| t).or(m.tracks.first()).or(m.known.as_ref());
        let position_s = match (&heard, m.state) {
            (Some((_, s, _)), _) => *s,
            (None, Transport::Stopped) => 0.0,
            // Where it will go on, or begin.
            (None, _) => m.start_s.unwrap_or(m.begun_s).min(track.map_or(f64::INFINITY, |t| t.duration_s)),
        };
        Status {
            state: Self::state_of(&m, heard.as_ref().map(|(k, _, _)| *k)),
            play_serial: m.play_serial,
            current: m.current,
            position_s,
            duration_s: track.map(|t| t.duration_s),
            source: track.map(|t| t.format),
            output_rate_hz: m.output_rate_hz,
            underruns: self.sh.counters.underruns.load(Relaxed),
            loads: self.loads(&m, track),
            last_error: m.last_error.clone(),
        }
    }

    fn set_queue(&mut self, items: &[Item], start: Option<Start>) -> Result<(), EngineError> {
        self.check_items(items)?;
        let Some(start) = start else { return self.replace_around_current(items) };
        if !items.iter().any(|i| i.item_id == start.item_id) {
            return Err(EngineError::NoSuchItem);
        }
        self.open_endpoint()?;
        self.play_row(Some(items), start.item_id, start.position_s, !start.play, true)?;
        self.let_go();
        Ok(())
    }

    fn start(&mut self, start: Start) -> Result<(), EngineError> {
        if !lock(&self.sh.model).items.iter().any(|i| i.item_id == start.item_id) {
            return Err(EngineError::NoSuchItem);
        }
        self.open_endpoint()?;
        self.play_row(None, start.item_id, start.position_s, !start.play, true)?;
        self.let_go();
        Ok(())
    }

    fn resume(&mut self) -> Result<(), EngineError> {
        let mut m = lock(&self.sh.model);
        match m.state {
            Transport::Playing => Ok(()),
            Transport::Loading => {
                m.start_paused = false;
                Ok(())
            }
            Transport::Paused => {
                m.state = Transport::Playing;
                self.pause_command(m, false);
                Ok(())
            }
            Transport::Stopped => {
                let item_id = m.current.ok_or(EngineError::NoSuchItem)?;
                drop(m);
                self.start(Start { item_id, position_s: 0.0, play: true })
            }
        }
    }

    fn pause(&mut self) -> Result<(), EngineError> {
        let mut m = lock(&self.sh.model);
        match m.state {
            Transport::Playing if m.far.is_some() => return Err(EngineError::OutOfReach(NO_PAUSE)),
            Transport::Playing => {
                m.state = Transport::Paused;
                self.pause_command(m, true);
            }
            // Nothing has reached the target yet, or nothing reaches it any more.
            Transport::Loading if m.far.is_some() => return Err(EngineError::OutOfReach(NO_PAUSE)),
            Transport::Loading => m.start_paused = true,
            Transport::Paused | Transport::Stopped => {}
        }
        Ok(())
    }

    fn seek(&mut self, item_id: ItemId, position_s: f64) -> Result<(), EngineError> {
        let mut m = lock(&self.sh.model);
        self.sh.follow(&mut m);
        if m.state == Transport::Stopped || m.current != Some(item_id) {
            return Err(EngineError::NotCurrent);
        }
        if m.show.is_some() {
            return Err(EngineError::OutOfReach(IN_TEST));
        }
        let position_s = position_s.max(0.0);
        match m.far {
            Some(Far::PlaysUntil(_)) => return Err(EngineError::OutOfReach(NO_SEEK)),
            Some(Far::Loading) => {
                // What it has loaded begins elsewhere: it loads again.
                drop(m);
                return self.play_row(None, item_id, position_s, false, false);
            }
            None => {}
        }
        if m.state == Transport::Loading {
            m.start_s = Some(position_s);
            return Ok(());
        }
        // The worker reads this track still, or it has gone on: then the track is loaded again and played from there.
        let reading = m.tracks.last().filter(|t| t.item_id == item_id && !m.awaiting && !m.marked).map(|t| t.serial);
        match reading {
            Some(serial) => {
                let epoch = self.sh.epoch.load(Acquire);
                self.sh.command(m, Cmd::Seek { serial, position_s, epoch });
                Ok(())
            }
            None => {
                let paused = m.state == Transport::Paused;
                drop(m);
                self.play_row(None, item_id, position_s, paused, false)
            }
        }
    }

    fn preloads(&self, output: Output) -> bool {
        self.outputs.get(output.index()).is_some_and(|o| o.preload)
    }

    fn plays_on(&self, output: Output) -> Option<PlaysOn> {
        let (until, level_db) = (*lock(&self.sh.model).memory.get(output.index())?)?;
        Some(PlaysOn { left_s: left_s(until)?, level_db })
    }

    fn stop(&mut self) {
        self.silence();
        let mut m = lock(&self.sh.model);
        self.sh.loader.stop();
        worker::stopped(&mut m);
        self.sh.command(m, Cmd::Stop);
    }

    fn gain(&self) -> Gain {
        let streaming = lock(&self.sh.endpoint).as_ref().is_some_and(|e| e.streaming);
        let m = lock(&self.sh.model);
        // While a stream runs, the gain of what is leaving: the ring holds some that were made at a newer one.
        let applied_db = match m.made_db {
            Some(_) if streaming => self.sh.counters.sent().gain_db,
            Some(made) => made,
            None => m.target_db,
        };
        Gain { applied_db, target_db: m.target_db }
    }

    fn loudest_db(&self) -> f32 {
        self.loudest().gain_db
    }

    fn set_volume(&mut self, level: Level) -> Result<(), EngineError> {
        let mut m = lock(&self.sh.model);
        let limits = self.outputs[m.profile].limits;
        if level.db() > limits.max_db() || level.db() < limits.min_db() {
            return Err(EngineError::OutputUnavailable("the level is outside the active output's range"));
        }
        if m.far.is_some() {
            return Err(EngineError::OutOfReach(NO_VOLUME));
        }
        if m.show.as_ref().is_some_and(|s| level.db() > s.level_db) {
            return Err(EngineError::OutOfReach(NO_LOUDER));
        }
        m.target_db = level.db();
        m.coming = m.coming.map(|loud| loud.or(Loud::plain(level.db())));
        self.sh.command(m, Cmd::Volume(level.db()));
        Ok(())
    }

    fn set_ceiling(&mut self, output: Output, ceiling_db: f32) -> bool {
        let mut m = lock(&self.sh.model);
        let Some(now) = m.ceiling_db.get_mut(output.index()) else { return true };
        let before = std::mem::replace(now, ceiling_db);
        if m.profile != output.index() {
            return true;
        }
        if ceiling_db != before {
            let n = self.sh.command(m, Cmd::Loudness);
            if ceiling_db < before {
                self.ceiling_told = n;
            }
            m = lock(&self.sh.model);
        }
        // Until the worker has heard of it, bass and treble may still go up to the ceiling before. Without them there is nothing to hear.
        let told = m.done >= self.ceiling_told || m.coming.is_none() || m.level().reference_db.is_none() && m.show.is_none();
        drop(m);
        let loud = self.loudest();
        told && loud.gain_db <= ceiling_db && loud.most_db <= ceiling_db + ROUNDING_DB
    }

    fn output(&self) -> Option<Output> {
        self.enabled
    }

    fn work_generation(&self) -> u64 {
        self.sh.generation.load(Acquire)
    }

    fn dsp_options(&self, output: Output) -> Vec<(DspKind, Vec<DspOption>)> {
        let Some(o) = self.outputs.get(output.index()) else { return Vec::new() };
        let now = lock(&self.sh.model).parts[output.index()].clone();
        choice::options(&self.registry, &self.host(), o, &now.choice, self.volume_of(output))
    }

    fn dsp(&self, output: Output) -> Dsp {
        if output.index() >= self.outputs.len() {
            return Dsp::default();
        }
        let mut m = lock(&self.sh.model);
        self.sh.follow(&mut m);
        Dsp { chosen: m.parts[output.index()].chosen(), pending: m.profile == output.index() && m.outdated() }
    }

    fn dsp_today(&self, kind: DspKind, id: Id) -> Id {
        choice::today(&self.registry, kind, id)
    }

    fn set_dsp(&mut self, output: Output, choose: &[(DspKind, Id)], when: Apply) -> Result<(), EngineError> {
        let Some(o) = self.outputs.get(output.index()) else { return Err(EngineError::OutputUnavailable("there is no such output")) };
        if lock(&self.sh.model).show.is_some() {
            return Err(EngineError::OutOfReach(IN_TEST));
        }
        // Only this call changes the choice, and calls never overlap.
        let now = lock(&self.sh.model).parts[output.index()].clone();
        let new = choice::change(&self.registry, &self.host(), o, &now.choice, self.volume_of(output), choose)?;
        let other_loudness = new.choice.loudness != now.choice.loudness;
        let mut m = lock(&self.sh.model);
        let differs = |m: &Model| m.tracks.first().is_some_and(|t| m.playing.as_ref().is_some_and(|p| !p.same_for(&new, t.music())));
        if when == Apply::Now && m.profile == output.index() && matches!(m.far, Some(Far::PlaysUntil(_))) && (differs(&m) || other_loudness) {
            return Err(EngineError::OutOfReach(NO_SWITCH));
        }
        m.parts[output.index()] = Arc::new(new);
        if other_loudness && m.profile == output.index() {
            // Like the volume, whatever `when` says: nothing is designed for it and no stream ends.
            self.sh.command(m, Cmd::Loudness);
            m = lock(&self.sh.model);
        }
        if when == Apply::NextTrack || m.profile != output.index() {
            return Ok(());
        }
        self.sh.follow(&mut m);
        // A play whose chain is not made yet takes the new choice by itself. One that a target loads was not heard yet: it loads again, so that
        // the whole of it has the new loudness.
        let load_again = other_loudness && o.preload && m.coming.is_some();
        if !m.outdated() && !load_again {
            return Ok(());
        }
        // The stream can go on when nothing behind the filter and the dither changes. The worker reads the last of the tracks.
        let stream = |p: &Parts, m: &Model| m.tracks.last().and_then(|t| p.stream_for(t.music()));
        let goes_on = matches!(m.state, Transport::Playing | Transport::Paused) && m.far.is_none() && !m.marked;
        if goes_on && m.playing.as_ref().is_some_and(|p| stream(p, &m).is_some_and(|s| Some(s) == stream(&m.parts[m.profile], &m))) {
            m.apply_now = true;
            drop(m);
            self.sh.wake();
            return Ok(());
        }
        let Some(id) = m.current else { return Ok(()) };
        let paused = match m.state {
            Transport::Stopped => return Ok(()),
            Transport::Loading => {
                let (position_s, paused) = (m.start_s.unwrap_or(m.begun_s), m.start_paused);
                drop(m);
                return self.play_row(None, id, position_s, paused, false);
            }
            state => state == Transport::Paused,
        };
        drop(m);
        // The target plays out what it has. So it goes on with the first frame that did not go out, which may be in the next track already.
        let (epoch, left) = self.silence();
        let mut m = lock(&self.sh.model);
        if m.state == Transport::Stopped {
            return Ok(()); // It came to its end by itself.
        }
        let next = left.and_then(|l| Some((m.tracks.iter().find(|t| t.serial == l.track)?.clone(), l.pos as f64 / m.frame_hz.max(1) as f64)));
        let (id, position_s) = match next {
            Some((t, s)) => {
                m.play_serial = t.play_serial;
                m.tracks.retain(|o| o.serial >= t.serial);
                (t.item_id, s.min(t.duration_s))
            }
            None => (m.current.unwrap_or(id), m.start_s.unwrap_or(m.begun_s)),
        };
        self.play_silenced(m, Cmd::Play { epoch }, None, id, position_s, paused, false, None)
    }

    fn listening_parts(&self) -> ListeningParts {
        let Some(o) = self.enabled.and_then(|o| self.outputs.get(o.index())) else { return ListeningParts::default() };
        let titled = |n: &String| (n.clone(), self.registry.about(dsp_api::Kind::Process, n).map_or(n.clone(), |a| a.title.clone()));
        let own = || o.processes.iter().chain(&o.source_processes);
        // One that is described is one that is meant to be chosen.
        let known = self.registry.names(dsp_api::Kind::Process).into_iter().filter(|n| is_limiter(n) && !own().any(|o| o == n) && self.registry.about(dsp_api::Kind::Process, n).is_some());
        ListeningParts {
            leave_out: own().filter(|n| !is_limiter(n)).map(titled).collect(),
            limiters: if o.processes.iter().any(|n| is_limiter(n)) { known.map(|n| titled(&n)).collect() } else { Vec::new() },
        }
    }

    fn listening_prepare(&mut self, ask: Compare) -> Result<(), EngineError> {
        self.listening_end();
        let refused = |why: &str| Err(EngineError::OptionRefused(why.into()));
        let mut m = lock(&self.sh.model);
        self.sh.follow(&mut m);
        let (profile, o) = (m.profile, &self.outputs[m.profile]);
        if m.outdated() {
            return Err(EngineError::OutOfReach("a choice you made waits for the next track, and A is to be what plays now: use it at once or take it back, then compare"));
        }
        if o.preload {
            return Err(EngineError::OutOfReach("this output's target loads the music into its memory and plays it from there: nothing can be switched while it plays"));
        }
        let sound = |x: f64| x.is_finite();
        if !sound(ask.length_s) || !(listening::PASSAGE_S.0..=listening::PASSAGE_S.1).contains(&ask.length_s) || !(60.0..=120.0).contains(&ask.loud_spl) || !(-20.0..=0.0).contains(&ask.volume_db) {
            return refused("a passage lasts 2 to 30 seconds, the music is 60 to 120 dB loud, and B is softer by 0 to 20 dB");
        }
        if ask.passage.is_some_and(|(from, to)| !sound(from) || !sound(to) || from < 0.0 || to <= from) {
            return refused("the passage ends before it begins");
        }
        if ask.check.as_deref().is_some_and(|c| dsp_hearing::check::Kind::of(c).is_none()) {
            return refused("the check is one of level, low-pass and noise");
        }
        let item = m.current.filter(|_| m.state != Transport::Stopped);
        let row = item.and_then(|id| m.items.iter().position(|i| i.item_id == id));
        let track = row.and_then(|r| self.sh.loader.slots().get(r).cloned()).and_then(|s| match s {
            SlotView::Ready(t) | SlotView::Streaming(t) => Some(t),
            _ => None,
        });
        let (Some(item), Some(row), Some(track)) = (item, row, track) else {
            return Err(EngineError::OutOfReach("play the track that the test is to be made with first, from any place but its last seconds"));
        };
        let a = m.parts[profile].clone();
        if worker::music_of(&track, &a.output).is_none_or(|music| music.dop) {
            return refused("this track carries DSD: the test takes PCM only");
        }
        let mut with = o.clone();
        for name in &ask.leave_out {
            if is_limiter(name) {
                return refused("a limiter cannot be left out: it keeps the peaks under full scale. It can be compared with another one");
            }
            let before = with.processes.len() + with.source_processes.len();
            with.processes.retain(|n| n != name);
            with.source_processes.retain(|n| n != name);
            if before == with.processes.len() + with.source_processes.len() {
                return refused(&format!("there is no process \"{name}\" to leave out"));
            }
        }
        if let Some(name) = &ask.limiter {
            if !self.listening_parts().limiters.iter().any(|l| l.0 == *name) {
                return refused(&format!("\"{name}\" is not a limiter that can take the place of the present one"));
            }
            with.processes.iter_mut().filter(|n| is_limiter(n)).for_each(|n| *n = name.clone());
        }
        // How long it takes does not matter: nothing is computed while it plays.
        let host = choice::Host { speeds: &self.speeds, refuse_slow: false, two_threads: self.two_threads };
        let b = Arc::new(choice::change(&self.registry, &host, &with, &a.choice, Some(m.target_db), &ask.choose)?);
        let order = listening::Order { ask, a, b, level: m.level(), trim_db: m.items[row].trim_db, item, profile };
        drop(m);
        let prep = listening::Prep::new(order);
        self.make_versions(prep.clone(), move || Ok(Some(track.clone())))?;
        self.prep = Some(prep);
        Ok(())
    }

    fn listening(&self) -> Listening {
        let Some(prep) = &self.prep else { return Listening::default() };
        let plays = lock(&self.sh.model).show.is_some();
        let s = lock(&prep.state);
        Listening { stage: if plays { ListeningStage::Playing } else { s.stage.clone() }, report: s.report.clone() }
    }

    fn listening_play(&mut self, version: usize) -> Result<(), EngineError> {
        let prep = self.prep.clone().ok_or(EngineError::OutOfReach(NO_TEST))?;
        let (show, stage) = { let s = lock(&prep.state); (s.show.clone(), s.stage.clone()) };
        let first = lock(&prep.state).report.is_none();
        if show.is_none() && first {
            return Err(EngineError::OutOfReach(NO_TEST));
        }
        if show.as_ref().is_some_and(|s| version >= s.versions()) {
            return Err(EngineError::OutOfReach(NO_VERSION));
        }
        let order = &prep.order;
        let mut m = lock(&self.sh.model);
        if m.profile != order.profile || self.enabled.is_none() {
            return Err(EngineError::OutOfReach("the test was prepared for another output"));
        }
        if m.target_db as f64 > order.level.volume_db {
            return Err(EngineError::OutOfReach("the volume was turned up since the test was prepared: prepare it again, or turn it down"));
        }
        if !m.items.iter().any(|i| i.item_id == order.item) {
            return Err(EngineError::OutOfReach("the track of the test is over and has left the queue: play it again, and prepare the test again"));
        }
        let new_play = m.state == Transport::Stopped || m.current != Some(order.item);
        let Some(show) = show else {
            drop(m);
            if matches!(stage, ListeningStage::Preparing(..)) {
                return Err(EngineError::OutOfReach(MADE_AGAIN));
            }
            // The track is loaded, and waits at the passage.
            let (item, from_s) = (order.item, lock(&prep.state).report.as_ref().map_or(0.0, |r| r.from_s));
            self.open_endpoint()?;
            self.play_row(None, item, from_s, true, new_play)?;
            let (sh, waits) = (self.sh.clone(), prep.clone());
            self.make_versions(prep, move || {
                let m = lock(&sh.model);
                let row = m.items.iter().position(|i| i.item_id == item).ok_or("the track of the test has left the queue")?;
                match sh.loader.slots().get(row) {
                    Some(SlotView::Ready(t) | SlotView::Streaming(t)) => return Ok(Some(t.clone())),
                    Some(SlotView::Failed(_)) => return Err("the track did not load".into()),
                    _ => {}
                }
                if m.state == Transport::Stopped || m.current != Some(item) {
                    if m.last_error.is_some() {
                        return Err("the track did not load".into());
                    }
                    // A stop, or another output: nobody loads it any more. The next press begins again.
                    drop(m);
                    waits.let_go();
                }
                Ok(None)
            })?;
            return Err(EngineError::OutOfReach(MADE_AGAIN));
        };
        m.version = version;
        m.press += 1;
        drop(m);
        self.open_endpoint()?;
        let (epoch, _) = self.silence();
        self.play_silenced(lock(&self.sh.model), Cmd::Play { epoch }, None, show.item, show.from_s, false, new_play, Some(show.clone()))
    }

    fn listening_sound(&mut self, version: usize) -> Result<(), EngineError> {
        let mut m = lock(&self.sh.model);
        match &m.show {
            None => Err(EngineError::OutOfReach("no listening test runs")),
            Some(s) if version >= s.versions() => Err(EngineError::OutOfReach(NO_VERSION)),
            Some(_) => {
                // While the play still loads there is nobody to take the command: it begins with this one.
                m.version = version;
                m.press += 1;
                let (press, epoch) = (m.press, self.sh.epoch.load(Acquire));
                self.sh.command(m, Cmd::Sound { version, press, epoch });
                Ok(())
            }
        }
    }

    fn listening_heard(&self) -> bool {
        let m = lock(&self.sh.model);
        m.show.is_some() && m.sounds.is_some_and(|(press, from)| press == m.press && self.sh.heard(&m) >= from)
    }

    fn listening_end(&mut self) {
        let Some(prep) = self.prep.take() else { return };
        prep.stop();
        let Some(show) = lock(&self.sh.model).show.clone() else { return };
        // Cannot fail: the row plays now. If it does, there is silence.
        let _ = self.play_row(None, show.item, show.from_s, true, false);
    }

    fn mute_and_retire(&mut self) -> Result<(), EngineError> {
        // 0. What is heard is turned down, if that can be done soon.
        if lock(&self.sh.model).in_buffer {
            self.turn_down();
        }
        // 1. Work of every epoch so far is dropped from here on, wherever it is.
        {
            let mut m = lock(&self.sh.model);
            self.sh.follow(&mut m);
            m.in_buffer = false;
            self.sh.epoch.fetch_add(1, AcqRel);
        }
        // 2. The endpoint is closed before anything else: when this returns Ok, nothing can be sent. A close that fails
        //    leaves the endpoint as it was, stopped at least, and the call fails.
        let closed = {
            let mut ep = lock(&self.sh.endpoint);
            if let Some(e) = ep.as_mut() {
                e.end(&self.sh);
            }
            match ep.take().map(|e| (e.streaming, e.preload, e.out.close())) {
                None | Some((_, _, Ok(()))) => {
                    self.enabled = None;
                    // The callback is gone, and the ring's lock holds the worker off.
                    let _g = self.sh.ring.lock();
                    self.sh.ring.reset();
                    true
                }
                Some((streaming, preload, Err(failed))) => {
                    *ep = Some(Endpoint { out: failed.output, streaming, preload });
                    false
                }
            }
        };
        // 3. Loads are given up and the transport stopped. The worker has let go of the old play when this returns.
        let mut m = lock(&self.sh.model);
        self.sh.loader.stop();
        worker::stopped(&mut m);
        let n = self.sh.command(m, Cmd::Stop);
        if !closed {
            return Err(EngineError::Busy("the output did not close"));
        }
        self.sh.wait_done(n);
        self.sh.generation.fetch_add(1, AcqRel);
        Ok(())
    }

    fn load_profile(&mut self, output: Output, level: Level) -> Result<(), EngineError> {
        let Some(o) = self.outputs.get(output.index()) else { return Err(EngineError::OutputUnavailable("there is no such output")) };
        if self.enabled.is_some() || lock(&self.sh.endpoint).is_some() {
            return Err(EngineError::Busy("an output is active"));
        }
        if level.db() > o.limits.max_db() || level.db() < o.limits.min_db() {
            return Err(EngineError::OutputUnavailable("the level is outside the output's range"));
        }
        let mut m = lock(&self.sh.model);
        if m.state != Transport::Stopped {
            return Err(EngineError::Busy("something plays"));
        }
        // No play runs, so there is no chain: the next one is made for this output with its volume at this level.
        m.profile = output.index();
        m.target_db = level.db();
        (m.made_db, m.coming) = (None, None);
        Ok(())
    }

    fn enable_endpoint(&mut self, permit: EndpointPermit) -> Result<(), EngineError> {
        let gain = self.gain();
        let m = lock(&self.sh.model);
        let level = permit.level().db();
        let fits = permit.generation() == self.work_generation()
            && permit.output().index() == m.profile
            && m.state == Transport::Stopped
            && self.enabled.is_none()
            && gain == Gain { applied_db: level, target_db: level };
        if !fits {
            return Err(EngineError::Busy("the permit is not for this state"));
        }
        drop(m);
        // Enabled, not opened: the first play opens it.
        self.enabled = Some(permit.output());
        Ok(())
    }
}
