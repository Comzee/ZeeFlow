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
//!
//! **What waits can be changed.** The producer never writes over words that wait. It writes the new version behind them, as a [`Draft`], and then sets a
//! *detour*: from this word on, go on at that one. The *gate* decides who was first: one number that holds how far the consumer has claimed and how far
//! ahead of that a detour lies. Both sides change it with a compare-and-swap, so a detour is either seen in time or refused, never seen half. The
//! consumer tries again only when the producer has just set a detour, a few times a second at most.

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

/// Words the consumer may read now, or the place where it goes on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Claim {
    Words(usize),
    Detour(Way),
}

/// Where a detour leads, and what is published with it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Way {
    to: u64,
    seq: u64,
    tail: u64,
    published: u64,
}

impl Way {
    pub fn place(&self) -> u64 {
        self.to
    }
}

#[derive(Default)]
struct WaySlot {
    to: AtomicU64,
    seq: AtomicU64,
    tail: AtomicU64,
    published: AtomicU64,
}

/// The gate in one number: the place claimed (its lower 33 bits: 50 minutes of the fastest stream), the words from there to the detour plus one (22 bits, 0:
/// there is none, all ones: the end was read, nothing can be changed any more), and the detour's number (9 bits).
#[derive(Clone, Copy, PartialEq)]
struct Gate {
    place: u64,
    ahead: u64,
    number: u64,
}

const PLACE: u64 = (1 << 33) - 1;
const AHEAD: u64 = (1 << 22) - 1;
/// More than can be set one after the other while the consumer stands still: each takes the record of a block at least, and it frees none. So a consumer that
/// was interrupted in the middle of a claim never finds a number again, nor another way in its slot.
const WAYS: usize = 2 * SLOTS;
const _: () = assert!((CAP_WORDS as u64) + 1 < AHEAD && WAYS == 1 << 9);

impl Gate {
    fn of(v: u64) -> Gate {
        Gate { place: v >> 31, ahead: v >> 9 & AHEAD, number: v & (WAYS as u64 - 1) }
    }
    fn code(self) -> u64 {
        (self.place & PLACE) << 31 | self.ahead << 9 | self.number
    }
}

/// Blocks that are written and that the consumer does not know of yet.
#[derive(Clone, Copy, Debug)]
pub struct Draft {
    from: u64,
    from_seq: u64,
    tail: u64,
    published: u64,
}

impl Draft {
    /// Where the next block begins.
    pub fn place(&self) -> u64 {
        self.tail
    }
    pub fn words(&self) -> usize {
        (self.tail - self.from) as usize
    }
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
    gate: AtomicU64,
    ways: Box<[WaySlot]>,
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
            gate: AtomicU64::new(0),
            ways: (0..WAYS).map(|_| WaySlot::default()).collect(),
            lock: Mutex::new(()),
        }
    }

    /// The producer's lock (and `reset`'s): the callback never takes it.
    pub fn lock(&self) -> MutexGuard<'_, ()> {
        self.lock.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Words buffered now (written, not yet read), without those that a detour leaves out.
    pub fn len_words(&self) -> usize {
        let gate = Gate::of(self.gate.load(Acquire));
        let waiting = (self.tail.load(Acquire) - self.head.load(Acquire)) as usize;
        if gate.ahead == 0 || gate.ahead == AHEAD {
            return waiting;
        }
        let to = self.ways[gate.number as usize].to.load(Acquire);
        // The place claimed is known to 33 bits, and lies behind the detour's end by less than the ring holds.
        let place = to - (to.wrapping_sub(gate.place) & PLACE);
        waiting.saturating_sub((to - (place + gate.ahead - 1)) as usize)
    }
    /// Words written since the start.
    pub fn written(&self) -> u64 {
        self.tail.load(Acquire)
    }

    /// Producer: appends one block. `false` (nothing written) when the words or a record do not fit. Call with the lock held.
    pub fn push(&self, words: &[i32], meta: BlockMeta) -> bool {
        let mut draft = self.draft();
        let done = self.add(&mut draft, words, meta);
        if done {
            self.publish(&draft);
        }
        done
    }

    /// Producer: begins behind everything that is published. A draft that is not used is simply forgotten.
    pub fn draft(&self) -> Draft {
        let (tail, published) = (self.tail.load(Relaxed), self.published.load(Relaxed));
        Draft { from: tail, from_seq: published, tail, published }
    }

    /// Producer: writes a block behind the draft's others. `false` (nothing written) when the words or a record do not fit. Call with the lock held.
    pub fn add(&self, draft: &mut Draft, words: &[i32], meta: BlockMeta) -> bool {
        let (tail, published) = (draft.tail, draft.published);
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
        (draft.tail, draft.published) = (tail + words.len() as u64, published + 1);
        true
    }

    /// Producer: whether so many words in so many blocks have room behind the draft.
    pub fn has_room(&self, draft: &Draft, words: usize, blocks: usize) -> bool {
        words <= CAP_WORDS - (draft.tail - self.head.load(Acquire)) as usize && draft.published - self.entered.load(Acquire) + blocks as u64 <= SLOTS as u64
    }

    /// Producer: the draft lies behind what waits.
    pub fn publish(&self, draft: &Draft) {
        // The record first, the words last: a consumer that sees the words sees the record.
        self.published.store(draft.published, Release);
        self.tail.store(draft.tail, Release);
    }

    /// Producer: from the word `from` on the consumer goes on with the draft, and what lies between is never read. `false`: it has claimed that word
    /// already, or the end of the stream, and nothing is changed. A detour that waits is replaced; `from` must not lie behind it.
    pub fn detour(&self, from: u64, draft: &Draft) -> bool {
        loop {
            let now = self.gate.load(Acquire);
            let gate = Gate::of(now);
            let ahead = from.wrapping_sub(gate.place) & PLACE;
            if gate.ahead == AHEAD || ahead > CAP_WORDS as u64 || gate.ahead > 0 && ahead > gate.ahead - 1 {
                return false;
            }
            debug_assert!(draft.published > draft.from_seq || gate.ahead == 0);
            let number = (gate.number + 1) % WAYS as u64;
            // Written before the gate says so. Nobody reads this slot: see `WAYS`.
            let way = &self.ways[number as usize];
            way.to.store(draft.from, Relaxed);
            way.seq.store(draft.from_seq, Relaxed);
            way.tail.store(draft.tail, Relaxed);
            way.published.store(draft.published, Relaxed);
            if self.gate.compare_exchange(now, Gate { ahead: ahead + 1, number, ..gate }.code(), AcqRel, Acquire).is_ok() {
                // Blocks that nobody comes to any more are not loud. The one that `from` lies in is heard up to there.
                for seq in self.entered.load(Acquire).saturating_sub(1)..draft.from_seq {
                    let s = &self.slots[seq as usize & (SLOTS - 1)];
                    if s.start.load(Relaxed) >= from {
                        s.gain.store(f32::NEG_INFINITY.to_bits(), Relaxed);
                        s.most.store(f32::NEG_INFINITY.to_bits(), Relaxed);
                    }
                }
                self.publish(draft);
                return true;
            }
        }
    }

    /// Producer: the first word the consumer has not claimed, and the first one behind which a detour that waits leads away. `None`: the end was read.
    pub fn claimed(&self) -> Option<(u64, Option<u64>)> {
        let (tail, gate) = (self.tail.load(Acquire), Gate::of(self.gate.load(Acquire)));
        if gate.ahead == AHEAD {
            return None;
        }
        let place = tail - (tail.wrapping_sub(gate.place) & PLACE);
        Some((place, (gate.ahead > 0).then(|| place + gate.ahead - 1)))
    }

    /// Consumer: where it stands after a [`Ring::reset`].
    pub fn place(&self) -> u64 {
        self.head.load(Acquire)
    }

    /// Consumer: takes up to `want` words from `at` on, where it stands. Words that are claimed stay as they are until [`Ring::consume_to`].
    pub fn claim(&self, at: u64, want: usize) -> Claim {
        let mut now = self.gate.load(Acquire);
        loop {
            let gate = Gate::of(now);
            debug_assert!(gate.place == at & PLACE);
            let (next, claim) = match gate.ahead {
                1 => {
                    let way = &self.ways[gate.number as usize];
                    let way = Way { to: way.to.load(Relaxed), seq: way.seq.load(Relaxed), tail: way.tail.load(Relaxed), published: way.published.load(Relaxed) };
                    (Gate { place: way.to, ahead: 0, ..gate }, Claim::Detour(way))
                }
                0 | AHEAD => (Gate { place: at + want as u64, ..gate }, Claim::Words(want)),
                ahead => {
                    let n = want.min(ahead as usize - 1);
                    (Gate { place: at + n as u64, ahead: ahead - n as u64, ..gate }, Claim::Words(n))
                }
            };
            match self.gate.compare_exchange(now, next.code(), AcqRel, Acquire) {
                Ok(_) => return claim,
                Err(other) => now = other,
            }
        }
    }

    /// Consumer: goes the way that [`Ring::claim`] gave.
    pub fn follow(&self, way: &Way) {
        // The producer publishes them too, a moment later perhaps.
        self.published.fetch_max(way.published, AcqRel);
        self.tail.fetch_max(way.tail, AcqRel);
        self.entered.store(way.seq, Release);
        self.head.store(way.to, Release);
    }

    /// Consumer: it stands at the end mark. `false`: a detour leads away from there.
    pub fn claim_end(&self) -> bool {
        let mut now = self.gate.load(Acquire);
        loop {
            let gate = Gate::of(now);
            if gate.ahead != 0 {
                return gate.ahead == AHEAD;
            }
            match self.gate.compare_exchange(now, Gate { ahead: AHEAD, ..gate }.code(), AcqRel, Acquire) {
                Ok(_) => return true,
                Err(other) => now = other,
            }
        }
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

    /// The loudest in the records of `epoch`, from the block the consumer entered last on. What a detour leaves out is none of it. Call with the lock
    /// held: the slots stand still.
    pub fn loudest(&self, epoch: u64) -> Loud {
        self.loudest_in(epoch, 0..u64::MAX)
    }

    /// The same of the blocks that have words in `place`.
    pub fn loudest_in(&self, epoch: u64, place: std::ops::Range<u64>) -> Loud {
        let from = self.entered.load(Acquire).saturating_sub(1).max(self.dropped.load(Relaxed));
        let slots = (from..self.published.load(Acquire)).map(|seq| &self.slots[seq as usize & (SLOTS - 1)]);
        let inside = |s: &&Slot| s.start.load(Relaxed).max(place.start) < (s.start.load(Relaxed) + s.words.load(Relaxed) as u64).min(place.end);
        slots.filter(|s| s.epoch.load(Relaxed) == epoch).filter(inside).map(Slot::loud).fold(Loud::SILENT, Loud::or)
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
        let gate = Gate::of(self.gate.load(Acquire));
        self.gate.store(Gate { place: tail & PLACE, ahead: 0, number: (gate.number + 1) % WAYS as u64 }.code(), Release);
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicBool;

    const META: BlockMeta = BlockMeta { epoch: 1, kind: Kind::Track, loud: Loud::plain(0.0) };

    /// Reads as the output's callback does.
    #[derive(Default)]
    struct Reader {
        pos: u64,
        cur: Option<Block>,
        ended: bool,
        got: Vec<i32>,
    }

    impl Reader {
        fn take(&mut self, ring: &Ring, want: usize) {
            let mut left = want;
            while left > 0 && !self.ended {
                let here = self.cur.map_or(0, |b| (b.start + b.words as u64 - self.pos) as usize);
                match ring.claim(self.pos, here.min(left)) {
                    Claim::Detour(way) => {
                        ring.follow(&way);
                        (self.pos, self.cur) = (way.place(), None);
                    }
                    Claim::Words(0) => {
                        let Some(b) = ring.next_block() else { return };
                        if b.meta.kind == Kind::End {
                            if ring.claim_end() {
                                ring.enter(&b);
                                self.ended = true;
                            }
                            continue;
                        }
                        ring.enter(&b);
                        (self.pos, self.cur) = (b.start, Some(b));
                    }
                    Claim::Words(n) => {
                        let mut bytes = vec![0; n * 4];
                        ring.read_le(self.pos, n, &mut bytes);
                        self.got.extend(bytes.as_chunks::<4>().0.iter().map(|b| i32::from_le_bytes(*b)));
                        self.pos += n as u64;
                        ring.consume_to(self.pos);
                        left -= n;
                    }
                }
            }
        }
    }

    fn draft_of(ring: &Ring, blocks: &[Vec<i32>]) -> Draft {
        let mut d = ring.draft();
        blocks.iter().for_each(|b| assert!(ring.add(&mut d, b, META)));
        d
    }

    #[test]
    fn a_detour_leaves_out_what_lies_between() {
        let (ring, mut r) = (Ring::new(), Reader::default());
        assert!(ring.push(&(0..100).collect::<Vec<_>>(), META) && ring.push(&(100..200).collect::<Vec<_>>(), META));
        r.take(&ring, 30);
        assert_eq!(ring.claimed(), Some((30, None)));
        // One that comes too late is refused and changes nothing.
        let late = draft_of(&ring, &[vec![-1; 10]]);
        assert!(!ring.detour(29, &late));
        assert_eq!((ring.written(), ring.len_words()), (200, 170));
        // The last one counts, as long as it does not lie behind one that waits.
        assert!(ring.detour(150, &draft_of(&ring, &[vec![1000; 10]])));
        assert_eq!((ring.claimed(), ring.len_words()), (Some((30, Some(150))), 130));
        assert!(!ring.detour(151, &draft_of(&ring, &[vec![2000; 10]])));
        assert!(ring.detour(130, &draft_of(&ring, &[vec![3000; 10], vec![4000; 10]])));
        assert_eq!(ring.len_words(), 120);
        assert!(ring.push(&[5000; 5], META));
        r.take(&ring, 1000);
        let want: Vec<i32> = (0..130).chain([3000; 10]).chain([4000; 10]).chain([5000; 5]).collect();
        assert_eq!(r.got, want);
        assert_eq!((ring.len_words(), ring.claimed()), (0, Some((235, None))));
        // At the very word that comes next, and in front of the end mark; behind the end nothing can be changed.
        assert!(ring.push(&[-7; 5], META) && ring.push(&[], BlockMeta { kind: Kind::End, ..META }));
        assert!(ring.detour(235, &draft_of(&ring, &[vec![-8; 5]])));
        assert!(ring.push(&[], BlockMeta { kind: Kind::End, ..META }));
        r.take(&ring, 1000);
        assert!(r.ended && r.got.ends_with(&[-8; 5]) && !r.got.contains(&-7));
        assert_eq!(ring.claimed(), None);
        assert!(!ring.detour(ring.written(), &draft_of(&ring, &[vec![9; 5]])));
    }

    #[test]
    fn a_reset_forgets_a_detour() {
        let ring = Ring::new();
        assert!(ring.push(&[1; 100], META) && ring.detour(50, &draft_of(&ring, &[vec![2; 10]])));
        ring.reset();
        assert_eq!((ring.claimed(), ring.len_words()), (Some((110, None)), 0));
        assert!(ring.push(&[3; 10], META));
        let mut r = Reader { pos: ring.place(), ..Reader::default() };
        r.take(&ring, 100);
        assert_eq!(r.got, [3; 10]);
    }

    /// A callback may stand still between its look at the gate and its claim, for as long as the ring has room for one change after the other. What it saw must
    /// never look the same again, or it would go a way that was given up.
    #[test]
    fn a_way_that_was_replaced_is_never_taken_for_a_newer_one() {
        let ring = Ring::new();
        assert!(ring.push(&[1; 100], META));
        let mut seen = vec![ring.gate.load(Relaxed)];
        while ring.has_room(&ring.draft(), 1, 1) {
            assert!(ring.detour(0, &draft_of(&ring, &[vec![2]])));
            seen.push(ring.gate.load(Relaxed));
        }
        let changes = seen.len();
        seen.sort();
        seen.dedup();
        assert_eq!((seen.len(), changes), (changes, SLOTS));
        // The slot of the first is as it was too.
        assert_eq!(ring.ways[1].to.load(Relaxed), 100);
    }

    /// The gate counts in 33 bits; the ring's own numbers go on.
    #[test]
    fn the_places_may_pass_the_gates_highest_number() {
        let ring = Ring::new();
        let near = (1 << 33) - 1000;
        (ring.tail.store(near, Relaxed), ring.head.store(near, Relaxed));
        ring.reset();
        let mut r = Reader { pos: near, ..Reader::default() };
        for round in 0..20 {
            assert!(ring.push(&[round; 200], META));
            let (place, _) = ring.claimed().unwrap();
            assert_eq!(place, r.pos);
            assert!(ring.detour(place + 50, &draft_of(&ring, &[vec![-round; 100]])));
            assert_eq!(ring.len_words(), 150);
            r.take(&ring, 150);
            assert!(r.got.ends_with(&[&[round; 50][..], &[-round; 100][..]].concat()));
        }
        assert!(r.pos > 1 << 33);
    }

    /// Words that count up, and a producer that makes them anew all the time from a place that still waits. Whoever is first, no number is missing or twice,
    /// and each comes from the last version that was accepted ahead of it.
    #[test]
    fn two_threads_and_no_word_lost_or_doubled() {
        let (ring, over) = (Ring::new(), AtomicBool::new(false));
        let word = |version: i32, n: u64| version << 24 | n as i32;
        let (mut accepted, mut refused) = (vec![(0u64, 0i32)], 0);
        let mut r = Reader::default();
        std::thread::scope(|s| {
            s.spawn(|| {
                let mut k = 0usize;
                while !over.load(Relaxed) || ring.len_words() > 0 {
                    k += 1;
                    r.take(&ring, 1 + k * 7919 % 97);
                }
            });
            // Where the word in the ring's place is in the count: pieces of the way the reader goes, newest last.
            let mut way = vec![(0u64, 0u64)];
            let mut version = 0;
            for round in 0..60_000u64 {
                let next = way[way.len() - 1].1 + ring.written() - way[way.len() - 1].0;
                if next > 12_000_000 {
                    break;
                }
                if ring.len_words() < 3000 {
                    let block: Vec<i32> = (next..next + 700).map(|n| word(version, n)).collect();
                    while !ring.push(&block, META) {
                        std::hint::spin_loop();
                    }
                }
                let (claimed, behind) = ring.claimed().unwrap();
                let from = claimed + round * 31 % 200;
                if behind.is_some_and(|b| from > b) || from >= ring.written() || !ring.has_room(&ring.draft(), 700, 2) {
                    continue;
                }
                let i = way.iter().rposition(|w| w.0 <= from).unwrap();
                let n = way[i].1 + from - way[i].0;
                let newer = (version + 1) % 127;
                let mut d = ring.draft();
                for part in [n..n + 300, n + 300..n + 650] {
                    assert!(ring.add(&mut d, &part.map(|n| word(newer, n)).collect::<Vec<_>>(), META));
                }
                if ring.detour(from, &d) {
                    way.truncate(i + 1);
                    way.push((d.from, n));
                    if way.len() > 64 {
                        way.drain(..32);
                    }
                    version = newer;
                    while accepted.last().is_some_and(|a| a.0 >= n) {
                        accepted.pop();
                    }
                    accepted.push((n, version));
                } else {
                    refused += 1;
                }
            }
            over.store(true, Relaxed);
        });
        let mut version = accepted.iter().peekable();
        let mut now = 0;
        for (n, w) in r.got.iter().enumerate() {
            while version.peek().is_some_and(|a| a.0 <= n as u64) {
                now = version.next().unwrap().1;
            }
            assert_eq!(*w, word(now, n as u64), "word {n}");
        }
        println!("{} words, {} changes, {refused} too late", r.got.len(), accepted.len());
        assert!(accepted.len() > 1000);
    }
}
