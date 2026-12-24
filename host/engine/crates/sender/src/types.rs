// SPDX-License-Identifier: MIT
//! The safe types of the interface: errors, the output's options, events and the status.

use crate::ffi;
use core::ffi::CStr;
use std::fmt;

/// A failed call (`zf_result`). Nothing is thrown across the boundary: every failure is one of these.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    /// An endpoint that does not parse, or an argument the header forbids.
    Arg,
    /// Not allowed in the handle's state (a new rate while started, a second start, an endpoint that is already open).
    State,
    /// Called from a callback, or while another control call was running.
    Thread,
    /// A format or rate we do not send, or one the receiver refused.
    Format,
    /// The receiver did not take the stream, or the stream thread did not get its priority or CPU.
    Connect,
    NoMem,
    Internal,
    /// The linked library's `zf_api_version` is not the header's: its layouts may differ, so no other call was made.
    AbiMismatch { library: u32 },
    Unknown(i32),
}

impl Error {
    pub fn from_code(code: i32) -> Error {
        match code {
            ffi::ZF_E_ARG => Error::Arg,
            ffi::ZF_E_STATE => Error::State,
            ffi::ZF_E_THREAD => Error::Thread,
            ffi::ZF_E_FORMAT => Error::Format,
            ffi::ZF_E_CONNECT => Error::Connect,
            ffi::ZF_E_NOMEM => Error::NoMem,
            ffi::ZF_E_INTERNAL => Error::Internal,
            other => Error::Unknown(other),
        }
    }

    fn code(self) -> i32 {
        match self {
            Error::Arg => ffi::ZF_E_ARG,
            Error::State => ffi::ZF_E_STATE,
            Error::Thread => ffi::ZF_E_THREAD,
            Error::Format => ffi::ZF_E_FORMAT,
            Error::Connect => ffi::ZF_E_CONNECT,
            Error::NoMem => ffi::ZF_E_NOMEM,
            Error::Internal | Error::AbiMismatch { .. } => ffi::ZF_E_INTERNAL,
            Error::Unknown(c) => c,
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Error::AbiMismatch { library } = self {
            return write!(f, "the sender library has API version {library}, this binding is for {}", ffi::ZF_SENDER_API_VERSION);
        }
        // SAFETY: zf_result_name returns a static NUL-terminated string for every code.
        let name = unsafe { CStr::from_ptr(ffi::zf_result_name(self.code())) };
        write!(f, "sender error {} ({})", self.code(), name.to_string_lossy())
    }
}

impl std::error::Error for Error {}

pub type Result<T> = std::result::Result<T, Error>;

/// Is a library of this API version the one the header's layouts are for?
pub fn check_abi_version(library: u32) -> Result<()> {
    if library == ffi::ZF_SENDER_API_VERSION { Ok(()) } else { Err(Error::AbiMismatch { library }) }
}

pub(crate) fn check(code: i32) -> Result<()> {
    if code == ffi::ZF_OK { Ok(()) } else { Err(Error::from_code(code)) }
}

/// What the 8 bytes of a frame hold (`zf_format`). The rate beside it is always the frame rate.
///
/// Silence in DSD is a pattern, not zero: zeros are the loudest possible level. Fill every gap with `fill_silence`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Format {
    /// Signed 32 bit little-endian: 44,100 or 48,000 times 1, 2, 4, 8 or 16.
    #[default]
    PcmS32,
    /// Native DSD, 32 bits a channel and frame, DSD64 to DSD1024. The receiver may refuse it.
    DsdU32,
    /// DSD in marked 24-bit PCM samples, 16 bits a channel and frame, DSD64 to DSD256. The sender writes the markers.
    Dop,
}

impl Format {
    pub fn code(self) -> u32 {
        match self {
            Format::PcmS32 => ffi::ZF_FORMAT_PCM_S32,
            Format::DsdU32 => ffi::ZF_FORMAT_DSD_U32,
            Format::Dop => ffi::ZF_FORMAT_DOP,
        }
    }

    pub fn from_code(code: u32) -> Option<Format> {
        [Format::PcmS32, Format::DsdU32, Format::Dop].into_iter().find(|f| f.code() == code)
    }

    /// DSD bytes of one channel in a frame; 0 for PCM.
    pub fn dsd_bytes(self) -> usize {
        match self {
            Format::PcmS32 => 0,
            Format::DsdU32 => 4,
            Format::Dop => 2,
        }
    }

    /// The frame rate that carries this DSD rate (2,822,400 for DSD64), if the format can.
    pub fn frame_rate(self, dsd_hz: u32) -> Option<u32> {
        let steps: &[u32] = match self {
            Format::PcmS32 => &[],
            Format::DsdU32 => &[64, 128, 256, 512, 1024],
            Format::Dop => &[64, 128, 256],
        };
        let ours = steps.iter().any(|s| dsd_hz == 44_100 * s || dsd_hz == 48_000 * s);
        ours.then(|| dsd_hz / (8 * self.dsd_bytes() as u32))
    }

    /// Silence in every whole frame of `out`. No allocation, no lock.
    pub fn fill_silence(self, out: &mut [u8]) {
        // SAFETY: `out` holds that many frames.
        unsafe { ffi::zf_fill_silence(self.code(), out.as_mut_ptr().cast(), out.len() / ffi::ZF_FRAME_BYTES) }
    }

    /// Frames from DSD bytes, 8 bits a byte, the first bit in time highest: `dsd_bytes()` of each channel for each frame of `out`.
    /// No allocation, no lock. Panics when the lengths do not belong together, and for PCM.
    pub fn pack_dsd(self, left: &[u8], right: &[u8], out: &mut [u8]) {
        let (frames, n) = (out.len() / ffi::ZF_FRAME_BYTES, self.dsd_bytes());
        assert!(n > 0 && out.len() % ffi::ZF_FRAME_BYTES == 0, "whole frames of a DSD format");
        assert!(left.len() == frames * n && right.len() == frames * n, "{n} bytes of each channel a frame");
        // SAFETY: the lengths were checked, and `out` is borrowed for writing alone.
        unsafe { ffi::zf_pack_dsd(self.code(), left.as_ptr(), right.as_ptr(), out.as_mut_ptr().cast(), frames) }
    }
}

/// How an output's threads run (`zf_output_options`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OutputOptions {
    /// The stream thread runs SCHED_FIFO 99; a start that cannot get it fails with `Error::Connect`. The default: only a test turns it off.
    pub realtime: bool,
    /// The CPU the stream thread is pinned to (a start that cannot fails).
    pub stream_cpu: Option<u32>,
    /// The CPU the event thread is pinned to, as far as it can be.
    pub event_cpu: Option<u32>,
}

impl Default for OutputOptions {
    fn default() -> Self {
        OutputOptions { realtime: true, stream_cpu: None, event_cpu: None }
    }
}

impl OutputOptions {
    pub(crate) fn to_raw(self) -> ffi::ZfOutputOptions {
        // A CPU number beyond i32 is none the kernel has: the pin fails as for any other CPU that is not there.
        let cpu = |c: Option<u32>| c.map_or(-1, |c| i32::try_from(c).unwrap_or(i32::MAX));
        ffi::ZfOutputOptions {
            struct_size: core::mem::size_of::<ffi::ZfOutputOptions>() as u32,
            realtime: u32::from(self.realtime),
            stream_cpu: cpu(self.stream_cpu),
            event_cpu: cpu(self.event_cpu),
        }
    }
}

/// Why a stream ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    None,
    LocalStop,
    SourceEnd,
    /// The receiver fell silent or asked wrongly.
    ReceiverLost,
    ReceiverClosed,
    SendError,
    /// `Source::pull` handed out something that is not a block.
    BadBlock,
    Unknown(i32),
}

impl Reason {
    pub fn from_code(code: i32) -> Reason {
        match code {
            ffi::ZF_REASON_NONE => Reason::None,
            ffi::ZF_REASON_LOCAL_STOP => Reason::LocalStop,
            ffi::ZF_REASON_SOURCE_END => Reason::SourceEnd,
            ffi::ZF_REASON_RECEIVER_LOST => Reason::ReceiverLost,
            ffi::ZF_REASON_RECEIVER_CLOSED => Reason::ReceiverClosed,
            ffi::ZF_REASON_SEND_ERROR => Reason::SendError,
            ffi::ZF_REASON_BAD_BLOCK => Reason::BadBlock,
            other => Reason::Unknown(other),
        }
    }

    pub fn code(self) -> i32 {
        match self {
            Reason::None => ffi::ZF_REASON_NONE,
            Reason::LocalStop => ffi::ZF_REASON_LOCAL_STOP,
            Reason::SourceEnd => ffi::ZF_REASON_SOURCE_END,
            Reason::ReceiverLost => ffi::ZF_REASON_RECEIVER_LOST,
            Reason::ReceiverClosed => ffi::ZF_REASON_RECEIVER_CLOSED,
            Reason::SendError => ffi::ZF_REASON_SEND_ERROR,
            Reason::BadBlock => ffi::ZF_REASON_BAD_BLOCK,
            Reason::Unknown(c) => c,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventKind {
    Connected,
    Disconnected,
    Underrun,
    Unknown(u32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Event {
    pub kind: EventKind,
    pub reason: Reason,
    pub count: u64,
}

impl Event {
    pub(crate) fn from_raw(r: &ffi::ZfEvent) -> Event {
        Event {
            kind: match r.kind {
                ffi::ZF_EVENT_CONNECTED => EventKind::Connected,
                ffi::ZF_EVENT_DISCONNECTED => EventKind::Disconnected,
                ffi::ZF_EVENT_UNDERRUN => EventKind::Underrun,
                other => EventKind::Unknown(other),
            },
            reason: Reason::from_code(r.reason),
            count: r.count,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Open,
    Configured,
    Started,
    /// The stream ended without a stop: `stop` returns to `Configured`.
    Lost,
    Unknown(u32),
}

/// A read-only snapshot of the output's counters. There is nothing to write through it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Status {
    pub state: State,
    pub last_reason: Reason,
    pub blocks: u64,
    pub bytes: u64,
    pub underruns: u64,
    pub connects: u64,
    pub disconnects: u64,
    /// While started: frames that `pull` handed out and that are not heard yet; `bytes / 8 - queued_frames` is the place that is heard. From the
    /// target's own queue level, about every 100 ms, carried on in between: it can jump by some ms. Meaningless for a target that preloads.
    pub queued_frames: u64,
}

impl Status {
    pub(crate) fn from_raw(r: &ffi::ZfOutputStatus) -> Status {
        Status {
            state: match r.state {
                ffi::ZF_STATE_OPEN => State::Open,
                ffi::ZF_STATE_CONFIGURED => State::Configured,
                ffi::ZF_STATE_STARTED => State::Started,
                ffi::ZF_STATE_LOST => State::Lost,
                other => State::Unknown(other),
            },
            last_reason: Reason::from_code(r.last_reason),
            blocks: r.blocks,
            bytes: r.bytes,
            underruns: r.underruns,
            connects: r.connects,
            disconnects: r.disconnects,
            queued_frames: r.queued_frames,
        }
    }
}
