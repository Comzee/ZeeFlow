// SPDX-License-Identifier: MIT
//! The thread that talks to a card, and the slots through which the audio threads talk to it.
//!
//! Calls into a graphics driver may take locks and block for unbounded times, so an audio thread never makes one. It
//! writes a cycle of input into a slot, marks the slot, and looks at the mark later. Each slot belongs to one side at a
//! time; one atomic number says to which.
// SOURCE: public | Yang, Otterness, Amert, Bakita, Anderson, Smith, "Avoiding Pitfalls when Using NVIDIA GPUs for Real-Time Tasks in Autonomous Systems", ECRTS 2018, §3
// SOURCE: public | Liu, Wagle, Anderson, Yang, Zhang, Li, "Autonomy Today: Many Delay-Prone Black Boxes", ECRTS 2024

use crate::{board::*, host::Stage};
use std::{
    cell::UnsafeCell,
    sync::{atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::*}, mpsc, Arc, Mutex},
    thread,
    time::{Duration, Instant},
};

/// Cycles a channel can have under way. Two are needed; the others carry on while the card is late.
// SOURCE: own | docs/dsp/graphics-card-notes.md "The audio side"
pub const SLOTS: usize = 4;

/// The states of a slot. The audio side moves FREE -> READY and DONE -> FREE, the worker READY -> RUNNING -> DONE.
pub const FREE: u32 = 0;
pub const READY: u32 = 1;
const RUNNING: u32 = 2;
pub const DONE: u32 = 3;

/// f64 memory on page borders, so that a card can lock whole pages of it.
struct Buffer(Vec<f64>, usize, usize);
impl Buffer {
    fn new(len: usize) -> Buffer {
        const PAGE: usize = 4096 / 8;
        let mut v = vec![0.0; len + PAGE];
        v.fill(0.0);                                          // touch every page now, not while playing
        let skip = v.as_ptr().align_offset(4096);
        Buffer(v, skip, len)
    }
    fn at(&self) -> *mut f64 { self.0[self.1..].as_ptr().cast_mut() }
}

pub struct Slot {
    pub state: AtomicU32,
    /// Time from marking to finishing, in ns. Written before DONE.
    pub took: AtomicU64,
    /// (fresh, wanted, moment of marking)
    job: UnsafeCell<(bool, bool, Instant)>,
    input: Buffer,
    output: Buffer,
}

/// One channel's slots.
pub struct Lane { pub slots: [Slot; SLOTS], input: usize, output: usize, pub lost: Arc<AtomicBool> }

// SAFETY: `job` and the buffers are only touched by the side that `state` names; `state` changes hands with
// Release/Acquire ordering, so the other side sees everything written before.
unsafe impl Sync for Lane {}
unsafe impl Send for Lane {}

impl Lane {
    fn new(input: usize, output: usize, lost: Arc<AtomicBool>) -> Lane {
        let slot = || Slot {
            state: AtomicU32::new(FREE), took: AtomicU64::new(0),
            job: UnsafeCell::new((false, false, Instant::now())), input: Buffer::new(input), output: Buffer::new(output),
        };
        Lane { slots: [slot(), slot(), slot(), slot()], input, output, lost }
    }

    /// Audio side: hands over a cycle. False if the slot is still in use.
    pub fn submit(&self, slot: usize, input: &[f64], fresh: bool, wanted: bool, now: Instant) -> bool {
        let s = &self.slots[slot];
        if s.state.load(Acquire) != FREE { return false; }
        assert_eq!(input.len(), self.input);
        // SAFETY: the slot is FREE, so it is ours until READY is stored; the buffer has `self.input` values.
        unsafe {
            *s.job.get() = (fresh, wanted, now);
            std::ptr::copy_nonoverlapping(input.as_ptr(), s.input.at(), input.len());
        }
        s.state.store(READY, Release);
        true
    }

    /// Audio side: the result of a slot that is DONE.
    pub fn result(&self, slot: usize) -> &[f64] {
        assert_eq!(self.slots[slot].state.load(Acquire), DONE);
        // SAFETY: DONE slots belong to the audio side, which is the only one that ends this state.
        unsafe { std::slice::from_raw_parts(self.slots[slot].output.at(), self.output) }
    }

    pub fn free(&self, slot: usize) { if self.slots[slot].state.load(Acquire) == DONE { self.slots[slot].state.store(FREE, Release); } }
}

enum Command {
    Open { stages: Vec<Arc<Stage>>, channels: usize, reply: mpsc::Sender<Result<Vec<Arc<Lane>>, CardError>> },
    Close(Arc<Lane>),
    Drill(Drill),
}

/// Handle of a worker thread. The thread ends with its last handle.
#[derive(Clone)]
pub struct Worker(Arc<Shared>);

struct Shared {
    commands: Option<mpsc::Sender<Command>>,
    thread: Option<thread::JoinHandle<()>>,
    lost: Arc<AtomicBool>,
    why: Arc<Mutex<Option<CardError>>>,
    taken: Arc<AtomicU64>,
}

impl Drop for Shared {
    /// Waits until the card is closed: a program that ends while its driver is still cleaning up can crash. A driver
    /// that hangs is left behind after 3 seconds.
    // SOURCE: own | docs/dsp/graphics-card-notes.md "Trouble" (6 of 120 short programs crashed on exit without this, 0 of 200 with it)
    fn drop(&mut self) {
        self.commands = None;
        let Some(thread) = self.thread.take() else { return };
        let end = Instant::now() + Duration::from_secs(3);
        while !thread.is_finished() && Instant::now() < end { thread::sleep(Duration::from_millis(1)); }
        if thread.is_finished() { let _ = thread.join(); }
    }
}

/// Opens a card on the thread that will use it.
pub type OpenBoard = Box<dyn FnOnce() -> Result<Box<dyn Board>, CardError> + Send>;

impl Worker {
    /// Starts a worker. `memory_limit`: card memory all its filters together may take.
    pub fn spawn(open: OpenBoard, memory_limit: u64) -> Result<Worker, CardError> {
        let (commands, inbox) = mpsc::channel();
        let (ready, opened) = mpsc::channel();
        let mut shared = Shared { commands: Some(commands), thread: None, lost: Arc::default(), why: Arc::default(), taken: Arc::default() };
        let (lost, why, taken) = (shared.lost.clone(), shared.why.clone(), shared.taken.clone());
        let thread = thread::Builder::new().name("card".into()).spawn(move || match open() {
            Ok(board) => { let _ = ready.send(Ok(())); Loop { board, chains: Vec::new(), inbox, lost, why, taken, memory_limit }.run() }
            Err(e) => { let _ = ready.send(Err(e)); }
        }).map_err(|e| CardError(format!("no thread for the card: {e}")))?;
        shared.thread = Some(thread);
        opened.recv().unwrap_or_else(|_| Err(CardError("the card's thread ended while opening it".into())))?;
        Ok(Worker(Arc::new(shared)))
    }

    fn send(&self, command: Command) -> Result<(), CardError> {
        let gone = || CardError("the card's thread has ended".into());
        self.0.commands.as_ref().ok_or_else(gone)?.send(command).map_err(|_| gone())
    }

    pub fn open(&self, stages: Vec<Arc<Stage>>, channels: usize) -> Result<Vec<Arc<Lane>>, CardError> {
        let (reply, answer) = mpsc::channel();
        self.send(Command::Open { stages, channels, reply })?;
        answer.recv().unwrap_or_else(|_| Err(CardError("the card's thread ended while loading the filter".into())))
    }
    // If the thread is gone there is nothing left to close or to rehearse.
    pub fn close(&self, lane: Arc<Lane>) { let _ = self.send(Command::Close(lane)); }
    pub fn drill(&self, drill: Drill) { let _ = self.send(Command::Drill(drill)); }
    /// Why the card was given up, if it was.
    pub fn lost(&self) -> Option<CardError> {
        if self.0.lost.load(Acquire) { self.0.why.lock().map_or(None, |w| w.clone()) } else { None }
    }
    /// Card memory taken by open filters, in bytes.
    pub fn memory(&self) -> u64 { self.0.taken.load(Relaxed) }
}

struct Open { lanes: Vec<Option<Arc<Lane>>>, next: Vec<usize>, running: Vec<usize>, chain: Box<dyn BoardChain>, bytes: u64, pinned: Vec<Vec<*mut f64>> }

struct Loop {
    // `chains` before `board`: filters must be unloaded before the card is closed.
    chains: Vec<Open>,
    board: Box<dyn Board>,
    inbox: mpsc::Receiver<Command>,
    lost: Arc<AtomicBool>,
    why: Arc<Mutex<Option<CardError>>>,
    taken: Arc<AtomicU64>,
    memory_limit: u64,
}

impl Loop {
    fn run(mut self) {
        let mut last_work = Instant::now();
        loop {
            match self.inbox.try_recv() {
                Ok(command) => { self.obey(command); last_work = Instant::now(); }
                Err(mpsc::TryRecvError::Disconnected) if self.chains.is_empty() => return,
                Err(_) => {}
            }
            let (moved, waiting) = if self.lost.load(Relaxed) { (false, false) } else {
                self.serve().unwrap_or_else(|e| { self.give_up(e); (false, false) })
            };
            if moved { last_work = Instant::now(); continue; }
            // Look often while something is under way, seldom while the music needs nothing. Nobody has to wake this
            // thread, so the audio side makes no system call.
            // SOURCE: own | docs/dsp/graphics-card-notes.md "The audio side"
            let pause = if waiting || last_work.elapsed() < Duration::from_millis(3) { 20 } else if self.chains.is_empty() { 10_000 } else { 1000 };
            thread::sleep(Duration::from_micros(pause));
        }
    }

    fn obey(&mut self, command: Command) {
        match command {
            Command::Open { stages, channels, reply } => { let _ = reply.send(self.open(&stages, channels)); }
            Command::Close(lane) => self.close(&lane),
            Command::Drill(drill) => if let Err(e) = self.board.drill(drill) { self.give_up(e) },
        }
    }

    fn open(&mut self, stages: &[Arc<Stage>], channels: usize) -> Result<Vec<Arc<Lane>>, CardError> {
        if let Some(e) = self.why.lock().map_or(None, |w| w.clone()) { return Err(e); }
        let bytes = self.board.bytes(stages, channels);
        let (taken, free) = (self.taken.load(Relaxed), self.board.free_bytes()?);
        let mb = |b: u64| b.div_ceil(1 << 20);
        if taken + bytes > self.memory_limit { return Err(CardError(format!("the filter needs {} MB on the card, the limit leaves {} MB", mb(bytes), mb(self.memory_limit.saturating_sub(taken))))); }
        if bytes > free { return Err(CardError(format!("the filter needs {} MB on the card, {} MB are free", mb(bytes), mb(free)))); }
        let chain = self.board.open(stages, channels, SLOTS)?;
        let (first, last) = (stages[0].layout, stages[stages.len() - 1].layout);
        let input = first.block * first.down + first.cycle_in();
        let lanes: Vec<Arc<Lane>> = (0..channels).map(|_| Arc::new(Lane::new(input, last.cycle_out(), self.lost.clone()))).collect();
        let board = &mut self.board;
        let pinned = lanes.iter().map(|l| l.slots.iter().flat_map(|s| [&s.input, &s.output]).filter(|b| board.pin(b.at(), b.2)).map(Buffer::at).collect()).collect();
        self.taken.fetch_add(bytes, Relaxed);
        self.chains.push(Open { lanes: lanes.iter().cloned().map(Some).collect(), next: vec![0; channels], running: vec![0; channels], chain, bytes, pinned });
        Ok(lanes)
    }

    /// Forgets a channel; the filter goes with its last one.
    fn close(&mut self, lane: &Arc<Lane>) {
        for c in &mut self.chains {
            for (channel, l) in c.lanes.iter_mut().enumerate() {
                if !l.as_ref().is_some_and(|l| Arc::ptr_eq(l, lane)) { continue; }
                // The card may still write into the buffers: wait for it, but not for ever.
                let end = Instant::now() + Duration::from_secs(2);
                while (0..SLOTS).any(|s| lane.slots[s].state.load(Acquire) == RUNNING && matches!(c.chain.poll(channel, s), Ok(false))) {
                    if Instant::now() > end { std::mem::forget(lane.clone()); break; }
                    thread::sleep(Duration::from_micros(100));
                }
                for p in c.pinned[channel].drain(..) { self.board.unpin(p); }
                *l = None;
            }
        }
        let taken = &self.taken;
        self.chains.retain(|c| {
            let used = c.lanes.iter().any(Option::is_some);
            if !used { taken.fetch_sub(c.bytes, Relaxed); }
            used
        });
    }

    /// One look at every slot: (something changed, something is under way).
    fn serve(&mut self) -> Result<(bool, bool), CardError> {
        let (mut moved, mut waiting) = (false, false);
        for c in &mut self.chains {
            for (channel, lane) in c.lanes.iter().enumerate() {
                let Some(lane) = lane else { continue };
                // Slots are used in turn, so one position tells which is next to start and one which is next to finish.
                let slot = &lane.slots[c.next[channel]];
                if slot.state.load(Acquire) == READY {
                    // SAFETY: a READY slot belongs to the worker; the lane is alive until `close`, which waits.
                    unsafe {
                        let (fresh, wanted, _) = *slot.job.get();
                        let out = if wanted { slot.output.at() } else { std::ptr::null_mut() };
                        c.chain.start(channel, c.next[channel], slot.input.at(), out, fresh)?;
                    }
                    slot.state.store(RUNNING, Relaxed);
                    c.next[channel] = (c.next[channel] + 1) % SLOTS;
                    moved = true;
                }
                let slot = &lane.slots[c.running[channel]];
                if slot.state.load(Relaxed) == RUNNING {
                    if c.chain.poll(channel, c.running[channel])? {
                        // SAFETY: still the worker's slot.
                        let marked = unsafe { (*slot.job.get()).2 };
                        slot.took.store(marked.elapsed().as_nanos() as u64, Relaxed);
                        slot.state.store(DONE, Release);
                        c.running[channel] = (c.running[channel] + 1) % SLOTS;
                        moved = true;
                    } else { waiting = true; }
                }
            }
        }
        Ok((moved, waiting))
    }

    /// The card is not used again. CUDA itself allows nothing else after most errors until the program is restarted.
    // SOURCE: public | NVIDIA, CUDA Runtime API, error codes 700-719 ("the process must be terminated and relaunched")
    fn give_up(&mut self, e: CardError) {
        if let Ok(mut why) = self.why.lock() { why.get_or_insert(e); }
        self.lost.store(true, Release);
    }
}
