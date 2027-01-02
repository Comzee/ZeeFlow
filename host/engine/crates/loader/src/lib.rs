// SPDX-License-Identifier: MIT
//! The host's track loader: everything between a track's URI and its samples in RAM.
//!
//! The player names each track by an address, such as `http://192.168.1.20:8878/t/4711.flac`. This crate fetches it over plain
//! HTTP/1.1 from an allowed origin into one RAM buffer, decodes the FLAC to interleaved integer samples (STREAMINFO's MD5
//! checked), and keeps the list: the current track, and the next one, fetched and decoded while the current one plays. The
//! whole track is in RAM ahead of the output, so neither disk nor network can disturb the music.
//!
//! - [`http`]: the fetch. `std::net` only: no TLS, no async runtime, no redirect followed, three deadlines, a body
//!   that is not exactly `Content-Length` bytes is an error of its own kind.
//! - [`url`]: the URI parse and the origin allow-list.
//! - [`decode`]: FLAC to a [`Track`], with the size bounds and the MD5 check; [`md5`] is the checksum.
//! - [`Loader`]: the list, the worker thread, the preload, the generations, cancellation.
//!
//! README.md has the contract and the memory numbers. The crate writes nothing: only the `debug-log` feature logs to stderr.

pub mod decode;
pub mod http;
pub mod md5;
mod playlist;
mod sys;
mod track;
pub mod url;

pub use playlist::{AdvanceError, Entry, ListError, Loader, SelectError, SlotView, Snapshot, Stats};
pub use track::{Format, Progress, Track};
pub use url::{Origin, Target, UriError};

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

/// Longest URI the loader takes: the control server's own cap (`engine_control::engine::URL_MAX`).
pub const URI_MAX: usize = 1024;

/// Log to stderr with `--features debug-log` only.
#[allow(unused_macros)]
macro_rules! dlog {
    ($($t:tt)*) => {
        #[cfg(feature = "debug-log")]
        eprintln!("loader: {}", format_args!($($t)*));
    };
}

/// The sample rates the loader passes on: the 44.1 kHz and 48 kHz families up to 192 kHz. Any other rate is [`LoadError::UnsupportedRate`].
pub const SUPPORTED_RATES: [u32; 6] = [44_100, 48_000, 88_200, 96_000, 176_400, 192_000];

/// The loader's settings. [`Config::new`] gives the defaults for a list of allowed origins.
#[derive(Debug, Clone)]
pub struct Config {
    /// The only origins ever connected to (the player's file listener).
    pub origins: Vec<Origin>,
    /// Connect, to the response's last header byte, and the whole body: each its own deadline.
    pub connect_timeout: Duration,
    pub header_timeout: Duration,
    pub body_timeout: Duration,
    /// The largest body (FLAC bytes) fetched, and the largest decoded track (PCM bytes held), each per track.
    pub max_body_bytes: u64,
    pub max_pcm_bytes: u64,
    /// Everything the loader holds at once: tracks in RAM, plus a body being fetched and the PCM being made from it.
    /// A preload that would not fit is deferred to the advance; a current track that does not fit fails.
    pub ram_budget_bytes: u64,
    /// A stream whose STREAMINFO has no MD5 (all zero) is refused. (A stream with one is always checked.)
    pub require_md5: bool,
    /// Entries the list may hold.
    pub max_entries: usize,
    /// Audio decoded before a track is handed out as playable while the rest still loads ([`SlotView::Streaming`],
    /// README "The progressive load"); a track shorter than this is handed out when all of it is decoded.
    pub lead: Duration,
}

const MIB: u64 = 1 << 20;

impl Config {
    /// Defaults for `allow`, a list of origins written as `http://192.168.1.20:8878`.
    ///
    /// The budget is what limits a track's length (README.md, "Memory"): its samples and its FLAC body must fit it together,
    /// about 20 minutes of 192 kHz / 24-bit stereo. A next track that does not fit beside the current one waits for the advance.
    pub fn new(allow: &[&str]) -> Result<Config, ConfigError> {
        if allow.is_empty() {
            return Err(ConfigError::NoOrigins);
        }
        let origins = allow.iter().map(|o| Origin::parse(o).map_err(ConfigError::BadOrigin)).collect::<Result<Vec<_>, _>>()?;
        Ok(Config {
            origins,
            connect_timeout: Duration::from_secs(3),
            header_timeout: Duration::from_secs(5),
            body_timeout: Duration::from_secs(120),
            max_body_bytes: 1024 * MIB,
            max_pcm_bytes: 2560 * MIB,
            ram_budget_bytes: 2560 * MIB,
            require_md5: true,
            max_entries: 256,
            lead: Duration::from_secs(3),
        })
    }

    /// Whether `uri` may be fetched: parsed, and its address and port one of the allowed origins.
    pub fn check(&self, uri: &str) -> Result<Target, UriError> {
        let target = Target::parse(uri)?;
        if self.origins.contains(&target.origin) { Ok(target) } else { Err(UriError::NotAllowed) }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfigError {
    NoOrigins,
    BadOrigin(UriError),
}

/// Why a track did not load. Fieldless but for the status code; no OS error text, no URI, no body byte is in one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoadError {
    /// The URI is not one the loader may fetch (malformed, or an origin that is not allowed): no socket was opened.
    OriginRefused,
    Connect,
    ConnectTimeout,
    /// A socket error mid-exchange.
    Io,
    HeaderTimeout,
    HeaderTooLarge,
    /// A response that is not a well-formed HTTP/1.x answer, or has a header the loader does not take.
    BadResponse,
    /// 3xx: never followed.
    Redirect(u16),
    /// Any status but 200, 3xx aside.
    Status(u16),
    NoContentLength,
    /// `Transfer-Encoding` (chunked or any other): the loader takes a body of a declared length only.
    TransferEncoding,
    /// The body (or the decoded track) is over its cap.
    TooLarge,
    /// The body, or the track in it, does not fit the RAM budget now.
    OverBudget,
    /// The allocator refused.
    OutOfMemory,
    BodyTimeout,
    /// The connection ended before `Content-Length` bytes.
    ShortBody,
    /// More bytes after `Content-Length`.
    LongBody,
    NotFlac,
    /// The stream is damaged: a frame that does not decode or fails its CRC, a cut-off frame, a sample outside its bit width.
    Corrupt,
    /// A bit depth other than 16 or 24 (8, 12 and 20 bit are refused, never converted).
    UnsupportedBitDepth,
    /// A sample rate outside [`SUPPORTED_RATES`]: the rate STREAMINFO gives.
    UnsupportedRate(u32),
    /// More than two channels.
    UnsupportedChannels,
    /// STREAMINFO does not say how long the track is (a stream made on a pipe).
    NoTotalSamples,
    /// The frames hold more or fewer samples than STREAMINFO says.
    SampleCount,
    /// STREAMINFO has no MD5 and `require_md5` is on.
    Md5Missing,
    /// The decoded samples do not hash to STREAMINFO's MD5.
    Md5Mismatch,
    /// The load was given up (stop, a retired generation). Never the cause of a track's failure.
    Cancelled,
}

impl std::fmt::Display for LoadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LoadError::Redirect(c) => write!(f, "redirect {c} not followed"),
            LoadError::Status(c) => write!(f, "HTTP status {c}"),
            LoadError::UnsupportedRate(r) => write!(f, "unsupported sample rate {r} Hz"),
            other => f.write_str(match other {
                LoadError::OriginRefused => "origin refused",
                LoadError::Connect => "connect failed",
                LoadError::ConnectTimeout => "connect deadline",
                LoadError::Io => "socket error",
                LoadError::HeaderTimeout => "header deadline",
                LoadError::HeaderTooLarge => "response header too large",
                LoadError::BadResponse => "bad response",
                LoadError::NoContentLength => "no Content-Length",
                LoadError::TransferEncoding => "Transfer-Encoding not taken",
                LoadError::TooLarge => "over the size cap",
                LoadError::OverBudget => "over the RAM budget",
                LoadError::OutOfMemory => "out of memory",
                LoadError::BodyTimeout => "body deadline",
                LoadError::ShortBody => "body shorter than Content-Length",
                LoadError::LongBody => "body longer than Content-Length",
                LoadError::NotFlac => "not FLAC",
                LoadError::Corrupt => "corrupt FLAC",
                LoadError::UnsupportedBitDepth => "unsupported bit depth (16 and 24 only)",
                LoadError::UnsupportedChannels => "unsupported channel count",
                LoadError::NoTotalSamples => "STREAMINFO has no sample count",
                LoadError::SampleCount => "sample count differs from STREAMINFO",
                LoadError::Md5Missing => "STREAMINFO has no MD5",
                LoadError::Md5Mismatch => "MD5 mismatch",
                LoadError::Cancelled => "cancelled",
                LoadError::Redirect(_) | LoadError::Status(_) | LoadError::UnsupportedRate(_) => unreachable!(),
            }),
        }
    }
}

impl std::error::Error for LoadError {}

/// A load's cancel flag. Clones share it. Every wait inside the loader polls it at most [`POLL`] apart, and the decode polls it
/// once per frame and once more before it returns a track.
#[derive(Debug, Clone)]
pub struct Cancel(Arc<CancelState>);

#[derive(Debug)]
struct CancelState {
    flag: AtomicBool,
    polls: AtomicU64,
    /// The flag turns on by itself at the poll after this many (tests: a cancel at every poll point in turn).
    trip_after: AtomicU64,
}

/// The longest the loader sleeps in a socket call before it looks at its cancel flag.
pub const POLL: Duration = Duration::from_millis(20);

impl Default for Cancel {
    fn default() -> Self {
        Cancel(Arc::new(CancelState { flag: AtomicBool::new(false), polls: AtomicU64::new(0), trip_after: AtomicU64::new(u64::MAX) }))
    }
}

impl Cancel {
    pub fn new() -> Cancel {
        Cancel::default()
    }
    /// A flag that is off for `n` polls and on from the next one (for tests: every poll point is a cancel point).
    pub fn trip_after(n: u64) -> Cancel {
        let c = Cancel::new();
        c.0.trip_after.store(n, Ordering::SeqCst);
        c
    }
    pub fn cancel(&self) {
        self.0.flag.store(true, Ordering::SeqCst);
    }
    pub fn is_cancelled(&self) -> bool {
        let n = self.0.polls.fetch_add(1, Ordering::SeqCst);
        if n >= self.0.trip_after.load(Ordering::SeqCst) {
            self.0.flag.store(true, Ordering::SeqCst);
        }
        self.0.flag.load(Ordering::SeqCst)
    }
    /// How many times the flag was looked at.
    pub fn polls(&self) -> u64 {
        self.0.polls.load(Ordering::SeqCst)
    }
}

static LIVE_WORKERS: AtomicU64 = AtomicU64::new(0);

/// Loader worker threads running in this process now (a thread counts from its first instruction to its last, so after
/// `Loader`'s drop, which joins it, this is exact). For tests.
pub fn live_workers() -> u64 {
    LIVE_WORKERS.load(Ordering::SeqCst)
}

pub(crate) struct WorkerGuard;

impl WorkerGuard {
    pub(crate) fn enter() -> WorkerGuard {
        LIVE_WORKERS.fetch_add(1, Ordering::SeqCst);
        WorkerGuard
    }
}

impl Drop for WorkerGuard {
    fn drop(&mut self) {
        LIVE_WORKERS.fetch_sub(1, Ordering::SeqCst);
    }
}

/// The RAM the loader may hold in all: tracks in RAM, a body being fetched, the samples being made from it.
#[derive(Debug)]
pub struct Budget {
    limit: u64,
    used: AtomicU64,
}

impl Budget {
    pub fn new(limit: u64) -> Arc<Budget> {
        Arc::new(Budget { limit, used: AtomicU64::new(0) })
    }
    /// Reserves `bytes`, or `None` when that would pass the limit. The reservation is returned on drop.
    pub fn reserve(self: &Arc<Self>, bytes: u64) -> Option<Reservation> {
        let mut used = self.used.load(Ordering::SeqCst);
        loop {
            let new = used.checked_add(bytes).filter(|n| *n <= self.limit)?;
            match self.used.compare_exchange(used, new, Ordering::SeqCst, Ordering::SeqCst) {
                Ok(_) => return Some(Reservation { budget: self.clone(), bytes }),
                Err(now) => used = now,
            }
        }
    }
    pub fn used(&self) -> u64 {
        self.used.load(Ordering::SeqCst)
    }
    pub fn limit(&self) -> u64 {
        self.limit
    }
}

#[derive(Debug)]
pub struct Reservation {
    budget: Arc<Budget>,
    bytes: u64,
}

impl Drop for Reservation {
    fn drop(&mut self) {
        self.budget.used.fetch_sub(self.bytes, Ordering::SeqCst);
    }
}

/// What turns a URI into a [`Track`]: [`HttpSource`] in the host, anything a test needs otherwise.
pub trait Source: Send + Sync + 'static {
    /// Loads `uri`, giving up (with [`LoadError::Cancelled`]) soon after `cancel` is set.
    fn load(&self, uri: &str, cancel: &Cancel, budget: &Arc<Budget>) -> Result<Track, LoadError>;

    /// As `load`, handing the track to `playable` (once, on the loader's thread) as soon as it can be played from while
    /// the rest still loads: its format known and `Config::lead` of it decoded. On a failure after that the track says so
    /// itself ([`Track::failure`]). The default loads the whole track first and never calls `playable`.
    fn load_progressive(&self, uri: &str, cancel: &Cancel, budget: &Arc<Budget>, playable: &mut dyn FnMut(&Arc<Track>)) -> Result<Arc<Track>, LoadError> {
        let _ = playable;
        self.load(uri, cancel, budget).map(Arc::new)
    }
}

/// The host's source: fetch over HTTP from an allowed origin, decode.
#[derive(Debug, Clone)]
pub struct HttpSource {
    pub config: Config,
}

impl Source for HttpSource {
    fn load(&self, uri: &str, cancel: &Cancel, budget: &Arc<Budget>) -> Result<Track, LoadError> {
        load_track(&self.config, uri, cancel, budget)
    }
    fn load_progressive(&self, uri: &str, cancel: &Cancel, budget: &Arc<Budget>, playable: &mut dyn FnMut(&Arc<Track>)) -> Result<Arc<Track>, LoadError> {
        load_track_progressive(&self.config, uri, cancel, budget, playable)
    }
}

/// One whole load, blocking: allow-list, fetch, decode. The body's bytes are freed before this returns.
pub fn load_track(config: &Config, uri: &str, cancel: &Cancel, budget: &Arc<Budget>) -> Result<Track, LoadError> {
    let track = load_track_progressive(config, uri, cancel, budget, &mut |_| {})?;
    Ok(Arc::try_unwrap(track).expect("a track loaded here was never handed out"))
}

/// One load with the decode run as the body arrives (README "The progressive load"): allow-list, then the fetch, each read
/// of the body decoded at once on this thread; `playable` gets the track as soon as `config.lead` of it is decoded (or all
/// of it, for a shorter track), while the rest still arrives. The result is exactly a whole load's: the same track, and
/// the same error (the fetch's errors first, a gate refused from STREAMINFO only once the body is in, a frame's error once
/// it is final); an error after the track was handed out is also set on the track ([`Track::failure`]).
pub fn load_track_progressive(config: &Config, uri: &str, cancel: &Cancel, budget: &Arc<Budget>, playable: &mut dyn FnMut(&Arc<Track>)) -> Result<Arc<Track>, LoadError> {
    let target = config.check(uri).map_err(|_| LoadError::OriginRefused)?;
    dlog!("fetch {}", target.path);
    let mut decoder: Option<decode::Decoder> = None;
    // A gate STREAMINFO fails (format, size, budget): final, but given only once the fetch has succeeded, as a whole load does.
    let mut refused: Option<LoadError> = None;
    let mut handed: Option<Arc<Track>> = None;
    let result = (|| {
        let body = http::fetch_progressive(config, &target, cancel, budget, &mut |data, len| {
            if refused.is_some() {
                return Ok(());
            }
            if decoder.is_none() {
                match decode::Decoder::start(config, uri, data, len, false, budget) {
                    Ok(d) => decoder = d,
                    Err(e) => {
                        refused = Some(e);
                        return Ok(());
                    }
                }
            }
            if let Some(d) = decoder.as_mut() {
                let lead = ((config.lead.as_secs_f64() * d.track().format().rate as f64) as u64).min(d.track().frames());
                if handed.is_none() {
                    // Up to the lead first, so the track is handed out the moment it is playable, not after the rest of
                    // this read is decoded too.
                    d.advance(data, false, cancel, lead)?;
                    let t = d.track();
                    if t.available() >= lead {
                        dlog!("playable at {} of {} frames, {} of {len} bytes", t.available(), t.frames(), data.len());
                        handed = Some(t.clone());
                        playable(t);
                    }
                }
                d.advance(data, false, cancel, u64::MAX)?;
                d.track().took(data.len() as u64);
            }
            Ok(())
        })?;
        if let Some(e) = refused {
            return Err(e);
        }
        let data = &body.bytes[..];
        let mut d = match decoder.take() {
            Some(d) => d,
            None => decode::Decoder::start(config, uri, data, data.len() as u64, true, budget)?.ok_or(LoadError::NotFlac)?,
        };
        d.advance(data, true, cancel, u64::MAX)?;
        d.finish(cancel)
        // the body's bytes and reservation go here
    })();
    dlog!("decode {:?}", result.as_ref().map(|t| (t.format(), t.frames())).map_err(|e| e.to_string()));
    if let (Err(e), Some(t)) = (&result, &handed) {
        t.mark_failed(*e);
    }
    result
}
