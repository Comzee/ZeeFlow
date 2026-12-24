// SPDX-License-Identifier: MIT
//! A decoded track: the whole of it in RAM, interleaved, in the stream's own rate, width and channel count.
//!
//! **Progressive** (the engine's start, README "The progressive load"): the samples are one buffer the size of the whole
//! track, allocated when STREAMINFO is read, and the decoder fills it from the front while the body still arrives.
//! [`Track::available`] is how many frames are filled; a reader reads only those. The decoder writes each frame's samples
//! and then publishes the new count (release); a reader loads the count (acquire) and reads below it, so every sample it
//! reads was written before it was counted. The samples are atomics read and written relaxed (plain loads and stores on
//! the targets), so the writer and the readers share the buffer with no lock and no `unsafe` beyond the allocation.
//!
//! How far the load is (the count, complete or failed and why) is a [`Progress`] of its own, which the track shares: a
//! holder that only follows the load (the engine's status, its accounting of a track the pipeline is done with) keeps
//! that, not the samples, so the RAM goes when the last reader of the samples lets go (`Track::progress`).

use crate::{LoadError, Reservation};
use std::sync::{Arc, OnceLock};
use std::sync::atomic::{AtomicI16, AtomicI32, AtomicU8, AtomicU64, Ordering};

/// The source's own format, passed on untouched (what happens to it is the DSP's business).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Format {
    pub rate: u32,
    /// 16 or 24.
    pub bits: u32,
    /// 1 or 2.
    pub channels: u32,
}

/// 16-bit tracks are kept as `i16` (half the RAM); 24-bit tracks as `i32` holding the sample value (sign-extended, not shifted).
pub(crate) enum Pcm {
    I16(Box<[AtomicI16]>),
    I32(Box<[AtomicI32]>),
}

impl Pcm {
    /// `samples` zeroed samples of `bits` (16: `i16`, else `i32`), or `None` when the allocator refuses. The zeroed
    /// allocation is the C library's `calloc`: a large one is fresh pages the kernel zeroes as they are first written, so
    /// the buffer costs no time before the decoder fills it and no more RSS than the frames decoded so far.
    pub(crate) fn zeroed(bits: u32, samples: usize) -> Option<Pcm> {
        fn alloc<T>(n: usize) -> Option<Box<[T]>> {
            if n == 0 {
                return Some(Vec::new().into_boxed_slice());
            }
            let layout = std::alloc::Layout::array::<T>(n).ok()?;
            // SAFETY: `layout` has a nonzero size (n > 0, T is 2 or 4 bytes). T is AtomicI16 or AtomicI32, whose all-zero
            // bit pattern is the valid value 0 (they have the in-memory representation of i16 / i32). The box takes the
            // allocation with the layout it was made with (`Layout::array::<T>(n)`, what `Box<[T]>` frees with).
            unsafe {
                let p = std::alloc::alloc_zeroed(layout) as *mut T;
                if p.is_null() {
                    return None;
                }
                Some(Box::from_raw(std::ptr::slice_from_raw_parts_mut(p, n)))
            }
        }
        Some(if bits == 16 { Pcm::I16(alloc::<AtomicI16>(samples)?) } else { Pcm::I32(alloc::<AtomicI32>(samples)?) })
    }
}

const LOADING: u8 = 0;
const COMPLETE: u8 = 1;
const FAILED: u8 = 2;

/// How far a track's load is: the frames decoded, and whether it is complete or failed (and why). Shared by the track
/// and whoever follows its load without reading its samples (`Track::progress`); it holds no sample.
#[derive(Debug)]
pub struct Progress {
    /// STREAMINFO's total.
    frames: u64,
    /// Frames decoded and readable (published by the decoder, release; read acquire).
    ready: AtomicU64,
    /// The body's bytes the decoder has been given (published after it decoded what they hold, release).
    taken: AtomicU64,
    state: AtomicU8,
    error: OnceLock<LoadError>,
}

impl Progress {
    pub(crate) fn new(frames: u64) -> Progress {
        Progress { frames, ready: AtomicU64::new(0), taken: AtomicU64::new(0), state: AtomicU8::new(LOADING), error: OnceLock::new() }
    }
    /// The whole track's frames (STREAMINFO's).
    pub fn frames(&self) -> u64 {
        self.frames
    }
    /// Frames decoded so far, from the start. `frames()` once the track is complete.
    pub fn available(&self) -> u64 {
        self.ready.load(Ordering::Acquire)
    }
    /// The body's bytes in so far, each counted once the frames it completes are decoded (as far as they decode yet):
    /// once it reaches a byte count, `available()` stands still until more of the body arrives.
    pub fn taken_bytes(&self) -> u64 {
        self.taken.load(Ordering::Acquire)
    }
    /// The whole track is decoded and passed every check (frame count, end of stream, MD5).
    pub fn is_complete(&self) -> bool {
        self.state.load(Ordering::Acquire) == COMPLETE
    }
    /// The load failed after the track was handed out as playable ([`crate::SlotView::Streaming`]): the frames below
    /// `available()` are what was decoded (each one CRC-checked), and no more will come.
    pub fn failure(&self) -> Option<LoadError> {
        if self.state.load(Ordering::Acquire) == FAILED { self.error.get().copied() } else { None }
    }
}

pub struct Track {
    pub(crate) uri: Box<str>,
    pub(crate) format: Format,
    /// STREAMINFO's total: the whole track's length, known from the first bytes of the body.
    pub(crate) frames: u64,
    pub(crate) pcm: Pcm,
    /// How far the load is (shared: `progress`).
    pub(crate) progress: Arc<Progress>,
    /// FLAC bytes the track came from (the body's `Content-Length`).
    pub(crate) source_bytes: u64,
    /// The track's claim on the RAM budget: released when the last handle to it is dropped.
    pub(crate) _reserved: Reservation,
}

impl Track {
    pub fn uri(&self) -> &str {
        &self.uri
    }
    pub fn format(&self) -> Format {
        self.format
    }
    /// Frames (one sample per channel) of the whole track, from STREAMINFO: known while the rest still loads.
    pub fn frames(&self) -> u64 {
        self.frames
    }
    pub fn duration_s(&self) -> f64 {
        self.frames as f64 / self.format.rate as f64
    }
    /// Bytes of the FLAC this was decoded from (the source bit rate is this over the duration).
    pub fn source_bytes(&self) -> u64 {
        self.source_bytes
    }
    /// Bytes the samples occupy in RAM (the whole track's, reserved and allocated when the load began).
    pub fn ram_bytes(&self) -> u64 {
        match &self.pcm {
            Pcm::I16(s) => s.len() as u64 * 2,
            Pcm::I32(s) => s.len() as u64 * 4,
        }
    }
    /// The load's progress, without the samples: what a holder that only follows the load keeps (it does not keep the
    /// track's RAM).
    pub fn progress(&self) -> Arc<Progress> {
        self.progress.clone()
    }
    /// Frames decoded so far, from the start: what [`Track::read`] can give now. `frames()` once the track is complete.
    pub fn available(&self) -> u64 {
        self.progress.available()
    }
    /// The whole track is decoded and passed every check (frame count, end of stream, MD5).
    pub fn is_complete(&self) -> bool {
        self.progress.is_complete()
    }
    /// As [`Progress::failure`].
    pub fn failure(&self) -> Option<LoadError> {
        self.progress.failure()
    }

    /// The decoder's: `frames` more are written, from the front.
    pub(crate) fn publish(&self, frames: u64) {
        self.progress.ready.store(frames, Ordering::Release);
    }
    pub(crate) fn took(&self, bytes: u64) {
        self.progress.taken.store(bytes, Ordering::Release);
    }
    pub(crate) fn mark_complete(&self) {
        self.progress.state.store(COMPLETE, Ordering::Release);
    }
    pub(crate) fn mark_failed(&self, e: LoadError) {
        let p = &self.progress;
        if p.state.load(Ordering::Acquire) == LOADING {
            let _ = p.error.set(e);
            p.state.store(FAILED, Ordering::Release);
        }
    }

    /// Copies up to `out.len() / channels` frames starting at frame `start` into `out`, interleaved, and returns how many
    /// frames it copied: 0 at and past `available()` (the end, once the track is complete). The consumer's read path: no
    /// allocation, no lock, no syscall.
    pub fn read(&self, start: u64, out: &mut [i32]) -> usize {
        let ch = self.format.channels as usize;
        let avail = self.available();
        if start >= avail {
            return 0;
        }
        let n = ((avail - start) as usize).min(out.len() / ch);
        let from = start as usize * ch;
        let to = from + n * ch;
        match &self.pcm {
            Pcm::I16(s) => {
                for (o, v) in out[..n * ch].iter_mut().zip(&s[from..to]) {
                    *o = v.load(Ordering::Relaxed) as i32;
                }
            }
            Pcm::I32(s) => {
                for (o, v) in out[..n * ch].iter_mut().zip(&s[from..to]) {
                    *o = v.load(Ordering::Relaxed);
                }
            }
        }
        n
    }
}

impl std::fmt::Debug for Track {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Track")
            .field("format", &self.format)
            .field("frames", &self.frames)
            .field("available", &self.available())
            .field("ram_bytes", &self.ram_bytes())
            .finish()
    }
}
