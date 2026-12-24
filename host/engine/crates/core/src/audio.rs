// SPDX-License-Identifier: MIT
//! The output's two callbacks.
//!
//! `PullSource::pull` runs on the sender's stream thread. It takes no lock, allocates nothing and calls nothing of the
//! sender (`tests/alloc.rs` counts). It copies the next words out of the ring into a buffer made before the stream started.
//! When the ring is short it makes up the rest with silence (in DSD a pattern, not zeros) and counts that, except for a target that preloads.

use crate::line::step;
use crate::ring::{Block, Kind};
use crate::shared::{Shared, leaving};
use engine_sender::{Event, EventKind, Format, Listener, Pull, Reason, Source};
use std::sync::Arc;
use std::sync::atomic::Ordering::*;
use std::time::Duration;

/// Bytes the callback's buffer holds: the interface's largest block (4 MiB).
const SCRATCH_BYTES: usize = engine_sender::ffi::ZF_MAX_BLOCK_BYTES;
/// Words of one frame: the output is stereo, 32-bit words.
pub(crate) const FRAME_WORDS: usize = 2;
const FRAME_BYTES: usize = FRAME_WORDS * 4;
/// Longest wait for the DSP towards a target that preloads: a target gives a stream up after 2 s without an answer.
const PRELOAD_WAIT_MS: u32 = 1500;

pub(crate) struct PullSource {
    sh: Arc<Shared>,
    /// The target asks as fast as it can and plays later: a hole would be stored for good, so wait instead.
    preload: bool,
    scratch: Vec<u8>,
    cur: Option<Block>,
    pos: u64,
    ended: bool,
    resets: u64,
    /// Bytes handed out, silence too: what the sender counts.
    total: u64,
}

impl PullSource {
    pub fn new(sh: Arc<Shared>, preload: bool) -> PullSource {
        PullSource { sh, preload, scratch: vec![0u8; SCRATCH_BYTES], cur: None, pos: 0, ended: false, resets: 0, total: 0 }
    }

    fn is_stale(&self, b: &Block) -> bool {
        b.meta.epoch != self.sh.epoch.load(Acquire)
    }

    /// The next block, entered, or `None` when the ring has none. A block of an older epoch is let go of (its words are
    /// skipped and counted) and the next one looked at.
    fn enter_next(&mut self) -> Option<Block> {
        let ring = &self.sh.ring;
        loop {
            let b = ring.next_block()?;
            ring.enter(&b);
            if self.is_stale(&b) {
                ring.consume_to(b.start + b.words as u64);
                self.sh.counters.stale_dropped.fetch_add(1, Relaxed);
                continue;
            }
            // Before the next block is entered, so that no block is missing both here and in `Ring::loudest_db`.
            let sent = &self.sh.counters.sent_db;
            sent.store(f32::from_bits(sent.load(Relaxed)).max(b.meta.applied_db).to_bits(), Relaxed);
            return Some(b);
        }
    }

    /// Copies up to `want` words into the buffer; how many there were.
    fn take(&mut self, want: usize) -> usize {
        let mut got = 0;
        while got < want && !self.ended {
            // A block of a play that was given up is let go of where it stands: after a stop not even the rest of it goes out.
            if let Some(b) = self.cur {
                if self.pos < b.start + b.words as u64 && self.is_stale(&b) {
                    self.sh.ring.consume_to(b.start + b.words as u64);
                    self.sh.counters.stale_dropped.fetch_add(1, Relaxed);
                    self.cur = None;
                }
            }
            let inside = self.cur.filter(|b| self.pos < b.start + b.words as u64);
            let Some(b) = inside.or_else(|| {
                let b = self.enter_next()?;
                self.pos = b.start;
                self.cur = Some(b);
                Some(b)
            }) else {
                break;
            };
            if b.meta.kind == Kind::End {
                self.ended = true;
                break;
            }
            let n = (want - got).min((b.start + b.words as u64 - self.pos) as usize);
            self.sh.ring.read_le(self.pos, n, &mut self.scratch[got * 4..]);
            self.pos += n as u64;
            got += n;
            self.sh.ring.consume_to(self.pos);
        }
        got
    }

    fn wake_worker(&self) {
        if self.sh.ring.len_words() < self.sh.target_words.load(Relaxed) && self.sh.wants_wake.swap(false, AcqRel) {
            self.sh.wake();
        }
    }
}

impl PullSource {
    /// The next moment of the music, turned down to nothing. No more than that is taken, so that the place is right from which it goes on.
    fn fade_out(&mut self, want: usize) -> usize {
        // SOURCE: own | docs/dsp/README.md "Changes while music plays": what a stop leaves
        let words = want.min(self.sh.fade_words.load(Relaxed) as usize);
        let got = self.take(words);
        for (i, w) in self.scratch[..got * 4].chunks_exact_mut(4).enumerate() {
            let gain = 1.0 - step((i / FRAME_WORDS * FRAME_WORDS + FRAME_WORDS) as f64 / words as f64);
            let x = i32::from_le_bytes([w[0], w[1], w[2], w[3]]) as f64 * gain;
            w.copy_from_slice(&(x.round() as i32).to_le_bytes());
        }
        self.scratch[got * 4..words * 4].fill(0);
        self.sh.leaving.store(leaving::DONE, Release);
        words * 4
    }

    /// Fills the buffer; how many bytes of it, `None` at the end.
    fn fill(&mut self, hint_bytes: usize) -> Option<usize> {
        let resets = self.sh.ring.resets();
        if resets != self.resets {
            // The ring was emptied while no stream ran: the block this callback was in is gone.
            self.resets = resets;
            self.cur = None;
            self.ended = false;
        }
        let bytes = (hint_bytes / FRAME_BYTES).clamp(1, SCRATCH_BYTES / FRAME_BYTES) * FRAME_BYTES;
        let want = bytes / 4;
        match self.sh.leaving.load(Acquire) {
            leaving::ASKED => return Some(self.fade_out(want)),
            leaving::DONE => return None,
            _ => {}
        }
        let mut got = self.take(want);
        self.wake_worker();
        if got == want || self.ended && got > 0 {
            return Some(got * 4);
        }
        if self.ended {
            return None;
        }
        if self.preload {
            let epoch = self.sh.epoch.load(Acquire);
            let mut left = PRELOAD_WAIT_MS;
            while got == 0 && !self.ended && left > 0 && self.sh.epoch.load(Acquire) == epoch && !self.sh.cut.load(Acquire) {
                std::thread::sleep(Duration::from_millis(1));
                left -= 1;
                got = self.take(want);
                self.wake_worker();
            }
            if got > 0 {
                return Some(got * 4);
            }
            if self.ended || self.sh.cut.load(Acquire) {
                return None;
            }
        }
        // The ring ran dry: silence, and a count of it.
        Format::from_code(self.sh.format.load(Relaxed)).unwrap_or_default().fill_silence(&mut self.scratch[got * 4..bytes]);
        self.sh.counters.underruns.fetch_add(1, Relaxed);
        self.sh.counters.underrun_frames.fetch_add(((want - got) / FRAME_WORDS) as u64, Relaxed);
        Some(bytes)
    }
}

impl Source for PullSource {
    fn pull(&mut self, hint_bytes: usize) -> Pull<'_> {
        // The sender is done with the buffer before this one. A block from before a reset belongs to another stream.
        if let Some(b) = self.cur.filter(|_| self.resets == self.sh.ring.resets()) {
            self.sh.counters.sent_db.store(b.meta.applied_db.to_bits(), Relaxed);
        }
        let filled = if self.sh.cut.load(Acquire) { None } else { self.fill(hint_bytes) };
        if self.sh.cut.load(Acquire) {
            // Not a block: the sender closes the connection, and without the end mark the target drops what it has.
            return Pull::Block(&[]);
        }
        let Some(bytes) = filled else { return Pull::End };
        self.total += bytes as u64;
        self.sh.handed.store(self.pos, Release);
        self.sh.ahead.store(self.pos.wrapping_sub(self.total / 4), Release);
        Pull::Block(&self.scratch[..bytes])
    }
}

/// The notifications, on the sender's event thread. A stream that ended without our stop has either played out (the ring's
/// end mark) or was lost; the worker acts on both.
pub(crate) struct Events {
    pub sh: Arc<Shared>,
}

impl Listener for Events {
    fn event(&mut self, event: Event) {
        if event.kind != EventKind::Disconnected {
            return;
        }
        let c = &self.sh.counters;
        match event.reason {
            Reason::LocalStop => {}
            // Turned down for a stop, which comes next.
            Reason::SourceEnd if self.sh.leaving.load(Acquire) != leaving::NO => {}
            Reason::SourceEnd => c.played_out.store(event.count, Release),
            reason => {
                // The reason first: the worker reads it last.
                c.lost_reason.store(reason.code(), Release);
                c.lost.store(event.count, Release);
            }
        }
        c.ended.store(event.count, Release);
        self.sh.wake();
    }
}

/// What a lost stream's reason means, for people.
pub(crate) fn lost_text(reason: Reason) -> &'static str {
    match reason {
        Reason::ReceiverLost => "the target fell silent",
        Reason::ReceiverClosed => "the target closed the stream",
        Reason::SendError => "the network refused to send",
        _ => "the stream to the target was lost",
    }
}
