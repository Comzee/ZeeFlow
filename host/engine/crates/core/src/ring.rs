// SPDX-License-Identifier: MIT
//! The ring between the DSP and the output's pull callback.
//!
//! One producer (the worker thread) writes blocks, one consumer (the output's callback) reads them. The callback never
//! locks or allocates: it loads and stores atomics and reads words out of a buffer made once. Every block has a record
//! (`BlockMeta`) in a slot of its own, written before the block is published: the epoch it was made in, what it is a part
//! of and the gain it was made at. So what the engine says about "now" is what has gone out, not what the DSP has made.
//!
//! The producer's writes and `reset` go through [`Ring::lock`], which the callback never takes. `reset` (drop every
//! buffered block) is for the moments the consumer is not running: the output was stopped or closed first.

use crate::level::Loud;
use std::sync::atomic::{AtomicI32, AtomicU32, AtomicU64, Ordering::*};
use std::sync::{Mutex, MutexGuard};

/// Words the ring holds (a power of two): 8 MiB, 0.68 s of native DSD1024.
pub const CAP_WORDS: usize = 1 << 21;
/// Block records in flight (a power of two).
pub const SLOTS: usize = 256;

/// What a block is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum Kind {
    /// Music of a track.
    Track = 0,
    /// Silence: the listener paused. The position holds.
    Paused = 1,
    /// Silence: the next samples have not arrived. The position holds.
    Waiting = 2,
    /// Silence that belongs to nothing.
    Idle = 3,
    /// No words: the stream ends here.
    End = 4,
}

impl Kind {
    fn from(v: u32) -> Kind {
        match v {
            0 => Kind::Track,
            1 => Kind::Paused,
            2 => Kind::Waiting,
            4 => Kind::End,
            _ => Kind::Idle,
        }
    }
}

/// The record of one block.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BlockMeta {
    pub epoch: u64,
    pub kind: Kind,
    /// Of the samples that can be in the block.
    pub loud: Loud,
}

#[derive(Default)]
struct Slot {
    start: AtomicU64,
    words: AtomicU32,
    epoch: AtomicU64,
    kind: AtomicU32,
    gain: AtomicU32,
    most: AtomicU32,
}

impl Slot {
    fn loud(&self) -> Loud {
        Loud { gain_db: f32::from_bits(self.gain.load(Relaxed)), most_db: f32::from_bits(self.most.load(Relaxed)) }
    }
}

/// A block as the consumer sees it.
#[derive(Clone, Copy, Debug)]
pub struct Block {
    pub seq: u64,
    /// Words since the ring was made: where the block starts, and how many words it has.
    pub start: u64,
    pub words: u32,
    pub meta: BlockMeta,
}

pub struct Ring {
    buf: Box<[AtomicI32]>,
    slots: Box<[Slot]>,
    /// Words written / read since the start (never reset: only moved up).
    tail: AtomicU64,
    head: AtomicU64,
    /// Blocks published / entered by the consumer.
    published: AtomicU64,
    entered: AtomicU64,
    /// Counts `reset`s: the consumer drops what it kept of the old contents when this moves.
    resets: AtomicU64,
    /// Blocks published before the last of them.
    dropped: AtomicU64,
    lock: Mutex<()>,
}

impl Ring {
    pub fn new() -> Ring {
        Ring {
            buf: (0..CAP_WORDS).map(|_| AtomicI32::new(0)).collect(),
            slots: (0..SLOTS).map(|_| Slot::default()).collect(),
            tail: AtomicU64::new(0),
            head: AtomicU64::new(0),
            published: AtomicU64::new(0),
            entered: AtomicU64::new(0),
            resets: AtomicU64::new(0),
            dropped: AtomicU64::new(0),
            lock: Mutex::new(()),
        }
    }

    /// The producer's lock (and `reset`'s): the callback never takes it.
    pub fn lock(&self) -> MutexGuard<'_, ()> {
        self.lock.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Words buffered now (written, not yet read).
    pub fn len_words(&self) -> usize {
        (self.tail.load(Acquire) - self.head.load(Acquire)) as usize
    }
    /// Words written since the start.
    pub fn written(&self) -> u64 {
        self.tail.load(Acquire)
    }

    /// Producer: appends one block. `false` (nothing written) when the words or a record do not fit. Call with the lock held.
    pub fn push(&self, words: &[i32], meta: BlockMeta) -> bool {
        let tail = self.tail.load(Relaxed);
        let published = self.published.load(Relaxed);
        if words.len() > CAP_WORDS - (tail - self.head.load(Acquire)) as usize || published - self.entered.load(Acquire) >= SLOTS as u64 || words.is_empty() != (meta.kind == Kind::End) {
            return false;
        }
        for (i, w) in words.iter().enumerate() {
            self.buf[(tail as usize + i) & (CAP_WORDS - 1)].store(*w, Relaxed);
        }
        let s = &self.slots[published as usize & (SLOTS - 1)];
        s.start.store(tail, Relaxed);
        s.words.store(words.len() as u32, Relaxed);
        s.epoch.store(meta.epoch, Relaxed);
        s.kind.store(meta.kind as u32, Relaxed);
        s.gain.store(meta.loud.gain_db.to_bits(), Relaxed);
        s.most.store(meta.loud.most_db.to_bits(), Relaxed);
        // The record first, the words last: a consumer that sees the words sees the record.
        self.published.store(published + 1, Release);
        self.tail.store(tail + words.len() as u64, Release);
        true
    }

    /// Consumer: the next published block it has not entered, if any. Blocks are entered in order; `enter` moves on.
    pub fn next_block(&self) -> Option<Block> {
        let seq = self.entered.load(Relaxed);
        if self.published.load(Acquire) <= seq {
            return None;
        }
        let s = &self.slots[seq as usize & (SLOTS - 1)];
        Some(Block {
            seq,
            start: s.start.load(Relaxed),
            words: s.words.load(Relaxed),
            meta: BlockMeta {
                epoch: s.epoch.load(Relaxed),
                kind: Kind::from(s.kind.load(Relaxed)),
                loud: s.loud(),
            },
        })
    }

    /// The loudest in the records of `epoch`, from the block the consumer entered last on. Call with the lock held: the slots stand still.
    pub fn loudest(&self, epoch: u64) -> Loud {
        let from = self.entered.load(Acquire).saturating_sub(1).max(self.dropped.load(Relaxed));
        let slots = (from..self.published.load(Acquire)).map(|seq| &self.slots[seq as usize & (SLOTS - 1)]);
        slots.filter(|s| s.epoch.load(Relaxed) == epoch).map(Slot::loud).fold(Loud::SILENT, Loud::or)
    }

    /// Consumer: the block returned by `next_block` is the one being read now.
    pub fn enter(&self, b: &Block) {
        self.entered.store(b.seq + 1, Release);
        // Words before the block (a dropped block's) are gone with it.
        if self.head.load(Relaxed) < b.start {
            self.head.store(b.start, Release);
        }
    }

    /// Consumer: copies `n` words starting at word `from` as little-endian bytes into `out` (4 bytes a word).
    pub fn read_le(&self, from: u64, n: usize, out: &mut [u8]) {
        for i in 0..n {
            let w = self.buf[(from as usize + i) & (CAP_WORDS - 1)].load(Relaxed);
            out[i * 4..i * 4 + 4].copy_from_slice(&w.to_le_bytes());
        }
    }

    /// Consumer: words up to `to` have been read.
    pub fn consume_to(&self, to: u64) {
        self.head.store(to, Release);
    }

    /// Drops every buffered block. Call with the lock held and the consumer not running (its output stopped or closed):
    /// the callback is not made to cope with a ring that is emptied under it.
    pub fn reset(&self) {
        let tail = self.tail.load(Acquire);
        self.head.store(tail, Release);
        let published = self.published.load(Acquire);
        self.entered.store(published, Release);
        self.dropped.store(published, Relaxed);
        self.resets.fetch_add(1, Release);
    }

    /// How many times the ring was reset.
    pub fn resets(&self) -> u64 {
        self.resets.load(Acquire)
    }
}

impl Default for Ring {
    fn default() -> Self {
        Self::new()
    }
}
