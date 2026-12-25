// SPDX-License-Identifier: MIT
//! What the control server needs from the player core, and the only way an output is ever switched on.
//!
//! The server ([`crate::server`]) holds the sessions, the queue's revision, the levels, the guards and the memory of
//! commands. The engine loads and plays. [`Engine`] is the line between them; `fake::FakeEngine` is the stand-in the tests
//! use. The words are those of `player/control-api.md`.
//!
//! Safety is in the types. A [`Level`] can only come from an output's own [`OutputLimits`], so nobody can ask the engine for
//! a level that was not checked. An [`EndpointPermit`] can only come from [`activate`], so nobody can open an output before
//! its level is in force.

use std::fmt;

/// Longest track address (URL) taken, in bytes.
pub const URL_MAX: usize = 1024;

/// One of the host's outputs: its place in the configured list ([`crate::server::Config::outputs`]). The engine is
/// configured with the same list in the same order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Output(pub u8);

impl Output {
    pub fn index(self) -> usize {
        self.0 as usize
    }
}

/// The name of an output or of a queue row: 1 to 64 letters, digits, `.`, `_` or `-`. In fixed storage, so it can be copied
/// into a status without allocating.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Id {
    buf: [u8; 64],
    len: u8,
}

/// A row of the queue. It names the row, not the song: the same song twice has two.
pub type ItemId = Id;

impl Id {
    /// `None` unless `s` is a valid id.
    pub fn new(s: &str) -> Option<Id> {
        let ok = (1..=64).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'));
        ok.then(|| {
            let mut buf = [0; 64];
            buf[..s.len()].copy_from_slice(s.as_bytes());
            Id { buf, len: s.len() as u8 }
        })
    }
    pub fn as_str(&self) -> &str {
        // Only ever made from ASCII.
        std::str::from_utf8(&self.buf[..self.len as usize]).unwrap_or("")
    }
}

impl fmt::Debug for Id {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self.as_str(), f)
    }
}

impl fmt::Display for Id {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// The absolute ceiling: 0 dB, the samples unchanged. No configuration can raise it.
pub const CEILING_DB: f32 = 0.0;

/// One output's volume range and start level in dB. `new` is the only way in from a configuration.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OutputLimits {
    min_db: f32,
    max_db: f32,
    start_db: f32,
}

impl OutputLimits {
    /// `None` unless all are finite and `-120 <= min_db <= start_db <= max_db <= 0`.
    pub fn new(min_db: f32, max_db: f32, start_db: f32) -> Option<OutputLimits> {
        let ok = -120.0 <= min_db && min_db <= start_db && start_db <= max_db && max_db <= CEILING_DB;
        // `+ 0.0` turns -0.0 into 0.0.
        ok.then_some(OutputLimits { min_db: min_db + 0.0, max_db: max_db + 0.0, start_db: start_db + 0.0 })
    }
    pub fn min_db(&self) -> f32 {
        self.min_db
    }
    /// The fixed ceiling of this output.
    pub fn max_db(&self) -> f32 {
        self.max_db
    }
    pub fn start_db(&self) -> f32 {
        self.start_db
    }
    /// The level this output has when the host starts, until somebody sets another.
    pub fn start(&self) -> Level {
        Level(self.start_db)
    }
    /// `db` as a level of this output, or why not. Refused, never moved into the range. The number is compared as it was sent,
    /// before it is narrowed; narrowing goes down, so the level held is never above the one asked for.
    pub fn level(&self, db: f64) -> Result<Level, LevelError> {
        if db.is_nan() {
            return Err(LevelError::NotANumber);
        }
        if db > self.max_db as f64 {
            return Err(LevelError::AboveMax);
        }
        if db < self.min_db as f64 {
            return Err(LevelError::BelowMin);
        }
        Ok(Level(narrow_down(db).max(self.min_db) + 0.0))
    }
}

/// The nearest `f32` when it is not above `db` by more than rounding a short decimal does; else the next one down.
///
/// `-14.3` has no exact form in either type. Its `f32` prints as `-14.3` again and that is what a client must read back,
/// so a value that is the `f64` spelling of a short decimal keeps its nearest `f32`.
pub(crate) fn narrow_down(db: f64) -> f32 {
    let near = db as f32;
    if near as f64 <= db || near.to_string().parse::<f64>() == Ok(db) { near } else { near.next_down() }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LevelError {
    NotANumber,
    AboveMax,
    BelowMin,
}

/// A volume in dB that passed an output's limits: finite and never above [`CEILING_DB`]. Only [`OutputLimits`] makes one.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct Level(f32);

impl Level {
    pub fn db(self) -> f32 {
        self.0
    }
}

/// The volume stage's state. `applied_db` is the gain of the samples leaving the host now; `target_db` is where a ramp is
/// heading. They are equal when no ramp runs. A track's own trim is not in either.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Gain {
    pub applied_db: f32,
    pub target_db: f32,
}

/// One row of the queue, as the player sent it. Its content never changes under one id (the server refuses that).
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub item_id: ItemId,
    pub url: String,
    /// Makes this track quieter, exactly from its first sample to its last: -60 to 0 dB.
    pub trim_db: f32,
    pub mime: Option<String>,
    /// What the player believes; the engine checks the real size itself.
    pub size_bytes: Option<u64>,
    pub duration_s: Option<f64>,
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
}

/// Where to begin.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Start {
    pub item_id: ItemId,
    pub position_s: f64,
    /// `false`: load it and stay paused.
    pub play: bool,
}

/// The state machine of `control-api.md`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Stopped,
    /// A start was asked for and no audio runs yet.
    Loading,
    Playing,
    Paused,
    /// The output runs and carries silence because the next samples have not arrived.
    Waiting,
}

/// How far a row's track is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Load {
    None,
    Loading,
    /// The whole track is in RAM and passed its checks.
    Ready,
    Failed,
}

/// The source's own format.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Format {
    pub rate_hz: u32,
    pub bits: u32,
    pub channels: u32,
}

/// Why a play ended or did not begin, after its command was accepted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlayErrorCode {
    FetchFailed,
    BadAudio,
    TrackTooLarge,
    RateNotSupported,
    /// A filter, shaper or modulator failed, when it was made or while it ran.
    DspFailed,
    OutputLost,
    /// A new play did not begin: the target still plays from its memory ([`Engine::plays_on`]) and takes no other stream.
    OutOfReach,
}

/// A target plays from its memory, without a connection: nothing the host does reaches it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlaysOn {
    /// Until it is over, by the host's clock.
    pub left_s: f64,
    /// The level the samples were made at, without a track's trim.
    pub level_db: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlayError {
    pub code: PlayErrorCode,
    /// For people. No address, no token.
    pub detail: String,
    pub item_id: Option<ItemId>,
    /// The play it belongs to ([`Status::play_serial`] at that time).
    pub play_serial: u64,
}

/// What the engine reports. One call is one consistent picture: when a track runs into the next, `play_serial` and
/// `current` change in the same status, and a failed play's `Stopped` never shows without its `last_error`.
#[derive(Debug, Clone, PartialEq)]
pub struct Status {
    pub state: State,
    /// Goes up by one when a start is accepted (`start`, `set_queue` with a start, `resume` from stopped: the status right after
    /// the command has the new number), and when the next track is HEARD after a gapless change. Pause, resume and seek leave it.
    pub play_serial: u64,
    /// The row being heard, or loading to be heard. After the end or a stop the last row stays.
    pub current: Option<ItemId>,
    /// What is heard now: the delay of the filter and what the target still holds are taken off, the DAC's own delay is not. For a target that
    /// plays from its memory, reckoned from the clock. While loading, the place the track will start or go on from. 0 when stopped.
    pub position_s: f64,
    pub duration_s: Option<f64>,
    /// The current track's; `None` until it is known.
    pub source: Option<Format>,
    /// `None` while no stream runs. For DSD, native or as DoP, the DSD rate: 2,822,400 Hz or more.
    pub output_rate_hz: Option<u32>,
    /// Times the output ran dry since the engine started.
    pub underruns: u64,
    /// One for each row of the queue, in its order.
    pub loads: Vec<Load>,
    /// Cleared when the next start is accepted.
    pub last_error: Option<PlayError>,
}

/// Two versions to compare: A is what plays now, B the same with these changes.
#[derive(Debug, Clone, PartialEq)]
pub struct Compare {
    pub choose: Vec<(DspKind, Id)>,
    /// Processes B does without, by name. Never a limiter.
    pub leave_out: Vec<String>,
    /// B has this limiter in the place of its own.
    pub limiter: Option<String>,
    /// B is softer by this much, after both were made equally loud: 0 or below.
    pub volume_db: f32,
    /// Seconds in the track. `None`: the engine looks for the passage in which the two differ most.
    pub passage: Option<(f64, f64)>,
    /// How long the passage is to be that it looks for.
    pub length_s: f64,
    /// `level`, `low-pass` or `noise`. `None`: the kind that is most like the difference.
    pub check: Option<String>,
    /// How loud the loudest seconds of the track reach the ear, in dB SPL.
    pub loud_spl: f64,
}

/// Processes of the active output: name, and what to call it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ListeningParts {
    pub leave_out: Vec<(String, String)>,
    pub limiters: Vec<(String, String)>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub enum ListeningStage {
    #[default]
    None,
    /// How far, 0 to 1, and with what.
    Preparing(f64, &'static str),
    Ready,
    Playing,
    /// Something else was played, and the versions were let go of. [`Engine::listening_play`] makes the same ones again.
    LetGo,
    /// Why there can be no test, for people.
    Failed(String),
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Listening {
    pub stage: ListeningStage,
    pub report: Option<std::sync::Arc<ListeningReport>>,
}

/// What one view of the hearing model found: dB against the threshold, where in the spectrum, and where in the track. `None`: no difference at all.
pub type ListeningSpot = Option<(f64, f64, f64)>;

/// What was found out before the test. None of it depends on what is hidden.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ListeningReport {
    /// What A was made with.
    pub a: Vec<(DspKind, Id)>,
    pub from_s: f64,
    pub to_s: f64,
    /// The share of the track that was looked at, and other places worth a try with their dB. `None`: the listener chose the passage.
    pub looked_at: Option<f64>,
    pub others: Vec<(f64, f64)>,
    /// Both versions are the same, bit for bit.
    pub same: bool,
    pub noise: ListeningSpot,
    pub burst: ListeningSpot,
    pub level: ListeningSpot,
    /// The worst of the three in the music alone, without the short silence before it begins again: there a noise floor is heard that music hides.
    pub music_db: Option<f64>,
    /// What A and B were turned down by to be equally loud, and what is left of the difference: by the hearing model, and by ITU-R BS.1770.
    pub down_db: [f64; 2],
    pub left_db: f64,
    pub left_lu: Option<f64>,
    /// How much later than A B came, and was brought forward.
    pub late_us: f64,
    /// Each switch goes through 40 ms of silence.
    pub dips: bool,
    /// The check: kind, size (dB, Hz or bits), and dB over the threshold by the model.
    pub steps: Vec<(String, f64, f64)>,
    pub loud_spl: f64,
}

/// What the engine can do, for `GET /v1/info`. Fixed for the life of the engine.
#[derive(Debug, Clone, PartialEq)]
pub struct Capabilities {
    /// MIME types, such as `audio/flac`.
    pub formats: Vec<String>,
    /// Rows the queue may have: at least 2.
    pub max_queue_items: usize,
    pub max_track_bytes: Option<u64>,
    /// Words for `features` beside the server's own (`guard`): `trim`, `whole_track_in_ram`.
    pub features: Vec<String>,
}

/// A command the engine did not take. Nothing changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EngineError {
    /// `set_queue` without a start: the row being played is not in the new list. The engine decides this at the moment of the
    /// change, because it moves to the next track by itself.
    CurrentMissing,
    /// `set_queue`: the next row would change, and samples of it are already on their way to the output.
    TooLate,
    /// This row's address may not be fetched (malformed, or not one of the allowed origins).
    UrlNotAllowed(ItemId),
    /// No such row, or nothing to resume.
    NoSuchItem,
    /// `seek`, or `pause` with a row: this row is not the one being played.
    NotCurrent,
    /// `set_dsp`: this kind has no option of that id.
    NoSuchOption(DspKind),
    /// `set_dsp`: this output cannot use it, alone or with the other choices. The reason is for people.
    OptionRefused(String),
    /// No output is enabled, or it does not answer.
    OutputUnavailable(&'static str),
    /// The target plays from its memory, or has begun to load the stream into it, so this cannot be done now. Trying again does not help before
    /// the play is over or stopped. The reason is for people.
    OutOfReach(&'static str),
    /// Try again later: a client may do so by itself.
    Busy(&'static str),
}

/// What a listener can choose for an output.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DspKind {
    /// The filter for sources of 44.1 and 48 kHz.
    Filter1x,
    /// The filter for sources above that.
    FilterHires,
    /// Dither or noise shaper, for PCM.
    Shaper,
    /// What makes DSD.
    Modulator,
    /// Rate and kind of what is sent, such as `pcm768`: up to 768 kHz, in the family that [`DspKind::Rate`] says.
    /// The id begins with `dsd` exactly when DSD is always sent, native or as DoP: players go by that. `rates_hz` then holds the DSD rates
    /// (2,822,400 Hz or more) and is empty only if the option is refused. With `follow` the music decides: DSD inside FLAC goes out as
    /// DSD, all else as PCM, so shaper and modulator both have a say.
    Format,
    /// Which rate is sent for music of another one, up to what [`DspKind::Format`] allows.
    Rate,
    /// Whether bass and treble follow the volume, and from which volume down. `here` is the volume set now; what is chosen by it, kept and shown is
    /// `from-` and that volume, such as `from-14.5` for -14.5 dB. Like the volume it is heard at once, also with [`Apply::NextTrack`].
    Loudness,
}

impl DspKind {
    pub const ALL: [DspKind; 7] = [DspKind::Filter1x, DspKind::FilterHires, DspKind::Shaper, DspKind::Modulator, DspKind::Rate, DspKind::Format, DspKind::Loudness];
    pub fn name(self) -> &'static str {
        match self {
            DspKind::Filter1x => "filter_1x",
            DspKind::FilterHires => "filter_hires",
            DspKind::Shaper => "shaper",
            DspKind::Modulator => "modulator",
            DspKind::Format => "format",
            DspKind::Rate => "rate",
            DspKind::Loudness => "loudness",
        }
    }
    pub fn from_name(s: &str) -> Option<DspKind> {
        DspKind::ALL.into_iter().find(|k| k.name() == s)
    }
}

/// Processor time compared with the other options of the kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cost {
    Low,
    Medium,
    High,
    Extreme,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DspOption {
    pub id: Id,
    /// Short and plain, for a list.
    pub name: String,
    /// One line: what you gain and what you pay.
    pub summary: String,
    /// A heading for people, such as `Long`. The options of one group stand together.
    pub group: String,
    /// The output rates it works at on this output, lowest first. Empty: not known.
    pub rates_hz: Vec<u32>,
    pub cost: Cost,
    /// Share of one processor core at the output's present format. `None`: not measured.
    pub cpu_share: Option<f32>,
    /// `cpu_share` was measured on this host. Else it comes from the time per sample its author measured on another machine, and is no reason
    /// to refuse the option.
    pub cpu_share_here: bool,
    pub recommended: bool,
    /// Why this output cannot use it.
    pub refused: Option<String>,
}

/// An output's present choice.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Dsp {
    /// One for each kind that has options.
    pub chosen: Vec<(DspKind, Id)>,
    /// What plays now was still made with the choice before.
    pub pending: bool,
}

/// When a new choice is heard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Apply {
    NextTrack,
    /// The current track starts again at the place it had reached.
    Now,
}

/// The player core as the control server drives it.
///
/// Every call returns soon and never waits for the network: a start only begins the load, and `Loading` is reported until
/// audio runs. One exception: to cut the stream of a target that preloads takes up to 2.5 s. The server
/// calls under one lock, so the calls never overlap; the engine's own threads go on meanwhile.
pub trait Engine: Send {
    fn capabilities(&self) -> Capabilities;
    fn status(&self) -> Status;

    /// Replaces the whole list. Refuses a bad address before anything changes.
    ///
    /// Without `start`, the row being played (every state but `Stopped`) must be in `items`; it plays on untouched, also when its place in
    /// the list changed, and rows with a known id keep what is loaded of them. When stopped, any list is taken: the current
    /// row stays current if it is in the list, else there is none.
    ///
    /// With `start`, as `set_queue` and `start` in one step.
    fn set_queue(&mut self, items: &[Item], start: Option<Start>) -> Result<(), EngineError>;

    /// Starts a row from `position_s`, whatever was playing, also when it is this row. Begins loading at once.
    fn start(&mut self, start: Start) -> Result<(), EngineError>;

    /// Paused: goes on. Loading with `play: false`: plays when loaded. Playing or waiting: nothing to do. Stopped: starts the current row
    /// from its beginning, `NoSuchItem` when there is none.
    fn resume(&mut self) -> Result<(), EngineError>;

    /// Playing or waiting: pauses. Loading: ends in `Paused`. Paused or stopped: nothing to do. Not a toggle.
    fn pause(&mut self) -> Result<(), EngineError>;

    /// Moves in the current track, playing or paused as before. While loading, the play begins there. `NotCurrent` when `item_id` is not the current
    /// row or the engine is stopped. At or past the end of the track: its end.
    fn seek(&mut self, item_id: ItemId, position_s: f64) -> Result<(), EngineError>;

    /// Whether this output's target takes the whole stream into its memory and plays it from there. Then `pause` and `set_volume` are
    /// `OutOfReach` from the start of the stream on, `seek` and `set_dsp` with `Now` while it plays, and `play: false` stays `Loading`.
    fn preloads(&self, output: Output) -> bool {
        let _ = output;
        false
    }
    /// Some while this output's target plays from its memory: during the play, and after a stop or a switch until it is over. That a stop did
    /// not reach it is told here, not in `last_error`.
    fn plays_on(&self, output: Output) -> Option<PlaysOn> {
        let _ = output;
        None
    }

    /// Stops and gives up every load. Keeps the list and the current row. Cannot fail.
    fn stop(&mut self);

    /// The volume stage as it is now.
    fn gain(&self) -> Gain;
    /// The highest gain, in dB, of anything that leaves the host from now on unless a higher level is asked for: of the samples leaving now, of
    /// those made and still waiting, and of a ramp or a level that is not carried out yet.
    fn loudest_db(&self) -> f32;
    /// Sets the level, by a short ramp. The engine checks it again against the limits of its own active output.
    fn set_volume(&mut self, level: Level) -> Result<(), EngineError>;
    /// The ceiling in force on an output, a guard's or its own. The level is never above it; this is for what is louder than the level, the
    /// bass and treble of [`DspKind::Loudness`]: from now on no sample is made louder than full scale at this level. `false`: some that are
    /// louder, by those or by the level itself, are still on their way out, or in what a target loads: ask again. An engine that plays everything at
    /// the level has nothing to do.
    fn set_ceiling(&mut self, output: Output, ceiling_db: f32) -> bool {
        let _ = (output, ceiling_db);
        true
    }

    /// The output that is enabled; `None` while muted (no audio can leave).
    fn output(&self) -> Option<Output>;
    /// Counts `mute_and_retire` calls. Every load and every buffered block carries the number it was made in, and the audio path
    /// drops work of an older one.
    fn work_generation(&self) -> u64;

    /// The options of an output, by kind; a kind without any is left out. An engine without a choice keeps these three as they are.
    fn dsp_options(&self, output: Output) -> Vec<(DspKind, Vec<DspOption>)> {
        let _ = output;
        Vec::new()
    }
    fn dsp(&self, output: Output) -> Dsp {
        let _ = output;
        Dsp::default()
    }
    /// The option that `id` means: itself, or the one that has replaced it. A choice kept in a file may hold an old name.
    fn dsp_today(&self, kind: DspKind, id: Id) -> Id {
        let _ = kind;
        id
    }
    /// Changes the kinds named, all or none. It checks what can be checked without designing a filter; what fails later ends the play with
    /// `DspFailed`. `Now` keeps `play_serial`, the place, and paused or playing. The level is not touched. For an output that is not
    /// active, or when nothing plays, both ways only store the choice. The server calls this before the first `activate` with what it kept.
    fn set_dsp(&mut self, output: Output, choose: &[(DspKind, Id)], when: Apply) -> Result<(), EngineError> {
        let _ = (output, when);
        Err(choose.first().map_or(EngineError::Busy("nothing to choose"), |(k, _)| EngineError::NoSuchOption(*k)))
    }

    // The blind listening test (docs/dsp/listening-test.md). An engine without it keeps these as they are. The engine makes and plays the versions; who
    // hears which of them, and when, is the business of [`crate::trial`], and the engine tells nobody.

    /// What B may differ in beside the options.
    fn listening_parts(&self) -> ListeningParts {
        ListeningParts::default()
    }
    /// Begins to make both versions, in the background; the music goes on. What was prepared before is given up.
    fn listening_prepare(&mut self, ask: Compare) -> Result<(), EngineError> {
        let _ = ask;
        Err(EngineError::OutOfReach("this host has no listening test"))
    }
    fn listening(&self) -> Listening {
        Listening::default()
    }
    /// Plays the passage over and over, from the first sample in this version ([`listening_sound`](Engine::listening_sound)). Every other start, and a
    /// stop, ends that. Versions that were let go of are made again first, to the same words: then this is refused, and works once they are `Ready`.
    fn listening_play(&mut self, version: usize) -> Result<(), EngineError> {
        let _ = version;
        Err(EngineError::OutOfReach("no listening test is prepared"))
    }
    /// Which version is heard from now on, also while the play is still loading or is paused: 0 is A, 1 is B, 2 and up the steps of the check. It costs the same time for each, also for the one that plays.
    fn listening_sound(&mut self, version: usize) -> Result<(), EngineError> {
        let _ = version;
        Err(EngineError::OutOfReach("no listening test runs"))
    }
    /// The version asked for last has played: a switch to it is over, and some of it has been heard. It takes the same time for each.
    fn listening_heard(&self) -> bool {
        false
    }
    /// Lets go of the versions. If they play, the music stands at the passage, paused.
    fn listening_end(&mut self) {}

    // The three steps of `activate`, which is their only caller.

    /// Closes every output, stops, gives up loads, drops buffered audio, moves `work_generation` on. Keeps the list and the
    /// current row. Afterwards `output()` is `None`.
    fn mute_and_retire(&mut self) -> Result<(), EngineError>;
    /// With every output closed: loads `output`'s whole profile (address, filter, rates, word length), ends any ramp and
    /// puts the applied gain and the ramp's target at `level`, at once. It enables nothing.
    fn load_profile(&mut self, output: Output, level: Level) -> Result<(), EngineError>;
    /// Enables the permit's output. The engine's own gate: it refuses a permit of another work generation, of another output
    /// than the loaded profile's, or whose level is not both the gain its volume stage applies now and the target of
    /// that stage's ramp, read from the stage itself.
    fn enable_endpoint(&mut self, permit: EndpointPermit) -> Result<(), EngineError>;
}

/// The leave to enable one output. Only [`activate`] makes one, after it saw every output closed, all earlier work retired and
/// the applied gain at the level the output is to have.
#[derive(Debug)]
pub struct EndpointPermit {
    output: Output,
    level: Level,
    generation: u64,
}

impl EndpointPermit {
    pub fn output(&self) -> Output {
        self.output
    }
    /// The level the applied gain was read back at.
    pub fn level(&self) -> Level {
        self.level
    }
    /// The work generation this permit is for.
    pub fn generation(&self) -> u64 {
        self.generation
    }
}

/// Why an output was not activated. `GainNotAtLevel` and `EndpointFailed` are only returned after the engine was muted again and
/// that was read back. Whenever silence could not be confirmed the answer is `MuteFailed`, whatever went wrong first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActivateError {
    /// The engine did not confirm that every output is closed and its work retired. An output may still be open.
    MuteFailed,
    /// The profile did not load, or the applied gain is not the output's level. The engine is muted.
    GainNotAtLevel,
    /// The output did not come up as permitted. The engine is muted.
    EndpointFailed,
}

impl ActivateError {
    pub fn text(self) -> &'static str {
        match self {
            ActivateError::MuteFailed => "the engine did not confirm that its outputs are muted",
            ActivateError::GainNotAtLevel => "the applied volume is not the output's level; the outputs stay muted",
            ActivateError::EndpointFailed => "the output did not come up; the outputs stay muted",
        }
    }
}

/// Mutes the engine and reads it back. `true`: no output is enabled.
fn silenced<E: Engine + ?Sized>(engine: &mut E) -> bool {
    engine.mute_and_retire().is_ok() && engine.output().is_none()
}

/// Activates `output` at `level`: the only way an output is ever enabled. Fail-closed, in this order, each step read back before
/// the next:
///
/// 1. every output closed, loads and buffered audio retired (a new work generation: an older load never starts);
/// 2. the output's whole profile loaded with the applied gain and the ramp's target at `level` (not a ramp towards it), still muted;
/// 3. the output enabled, with a permit that names the output, the level and the generation.
///
/// When step 2 or 3 fails in any way, the engine is muted again and that is read back before the failure is reported.
pub fn activate<E: Engine + ?Sized>(engine: &mut E, output: Output, level: Level) -> Result<(), ActivateError> {
    let before = engine.work_generation();
    let muted = engine.mute_and_retire();
    let generation = engine.work_generation();
    if muted.is_err() || engine.output().is_some() || engine.status().state != State::Stopped || generation == before {
        return Err(ActivateError::MuteFailed);
    }
    let loaded = engine.load_profile(output, level);
    let at_level = Gain { applied_db: level.db(), target_db: level.db() };
    if loaded.is_err() || engine.gain() != at_level || engine.output().is_some() || engine.work_generation() != generation {
        // The profile load may have left anything behind, an open output included.
        return Err(if silenced(engine) { ActivateError::GainNotAtLevel } else { ActivateError::MuteFailed });
    }
    let enabled = engine.enable_endpoint(EndpointPermit { output, level, generation });
    if enabled.is_err() || engine.output() != Some(output) || engine.gain() != at_level || engine.status().state != State::Stopped {
        return Err(if silenced(engine) { ActivateError::EndpointFailed } else { ActivateError::MuteFailed });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limits_hold_their_order_and_the_ceiling() {
        assert!(OutputLimits::new(-60.0, 0.0, -16.0).is_some());
        for (min, max, start) in [(-60.0, 0.1, -16.0), (-60.0, -20.0, -16.0), (-10.0, 0.0, -16.0), (-121.0, 0.0, -16.0), (f32::NAN, 0.0, -16.0), (-60.0, 0.0, f32::NAN)] {
            assert_eq!(OutputLimits::new(min, max, start), None, "{min} {max} {start}");
        }
    }

    #[test]
    fn a_level_is_refused_never_moved() {
        let l = OutputLimits::new(-60.0, -10.0, -30.0).unwrap();
        assert_eq!(l.level(-9.999_999_999), Err(LevelError::AboveMax));
        assert_eq!(l.level(-60.000_000_001), Err(LevelError::BelowMin));
        assert_eq!(l.level(f64::NAN), Err(LevelError::NotANumber));
        assert_eq!(l.level(f64::INFINITY), Err(LevelError::AboveMax));
        assert_eq!(l.level(-10.0).unwrap().db(), -10.0);
        assert_eq!(l.level(-14.3).unwrap().db().to_string(), "-14.3");
        // Rounds to -30 as an f32: held just below it instead.
        let held = l.level(-30.000_000_01).unwrap().db();
        assert!(held < -30.0 && held > -30.001, "{held}");
        let zero = OutputLimits::new(-60.0, 0.0, 0.0).unwrap().level(-0.0).unwrap().db();
        assert!(zero == 0.0 && zero.is_sign_positive());
    }

    #[test]
    fn ids() {
        assert_eq!(Id::new("e101").unwrap().as_str(), "e101");
        assert!(Id::new(&"a".repeat(64)).is_some());
        for bad in ["", "a b", "a/b", "\u{e9}", &"a".repeat(65)] {
            assert!(Id::new(bad).is_none(), "{bad}");
        }
    }
}
