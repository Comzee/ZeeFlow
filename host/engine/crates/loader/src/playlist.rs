// SPDX-License-Identifier: MIT
//! The list, the worker thread and the preload of the next track.
//!
//! - [`Loader::set_list`] replaces the whole list. Rows are named by an id; a row whose id and address stay keeps what is loaded of
//!   it. While a track is selected (the loader is "active") the current row must be in the new list and goes on untouched. A URI
//!   that can never be fetched (malformed, an origin that is not allowed) and a list that is too long are refused before
//!   anything is touched. A URI that is fetchable in form but fails on the network (404, a dead server) is accepted: it fails when
//!   it is loaded (read it with [`Loader::wait_current`]).
//! - [`Loader::select`] starts loading a row and makes the loader active.
//! - The row after the current one is fetched and decoded by the worker while the current one plays, once the current one is in
//!   RAM. [`Loader::advance`] makes it the current track.
//! - [`Loader::stop`] gives up every load, drops every loaded track (the RAM goes back), keeps the list and the current row.
//!
//! One worker thread does all loads, one at a time, the current track before the next. Every load carries the generation
//! it started in and an id; a result is kept only if both still match ([`Stats::stale_dropped`] counts the others).
//! The generation moves on `stop` and on every selection: a consumer stamps what it makes from a track with the
//! generation it saw and drops what carries an older one.

use crate::{Budget, Cancel, Config, HttpSource, LoadError, Source, Track, UriError};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// What one playlist entry's track is.
#[derive(Debug, Clone)]
pub enum SlotView {
    /// There is no such row (empty list, nothing selected, past the end).
    Absent,
    /// Not loaded and nothing is loading it now (not selected yet, stopped, or deferred for RAM).
    Empty,
    Loading,
    /// Loading, and playable already (README "The progressive load"): the format is known, `Config::lead` of it is
    /// decoded and the rest is arriving ([`Track::available`]). It becomes `Ready` (the same track) or `Failed` (and the
    /// track says so: [`Track::failure`]). Only [`Loader::current`], [`Loader::next`] and [`Loader::wait_current_playable`]
    /// return it; the other waits wait on through it.
    Streaming(Arc<Track>),
    Ready(Arc<Track>),
    Failed(LoadError),
    /// Only from a wait: the entry being waited for was retired (a stop, another select, a new list without it) while the caller waited.
    /// Nothing else changed hands; look again.
    Retired,
}

impl SlotView {
    pub fn ready(&self) -> Option<&Arc<Track>> {
        match self {
            SlotView::Ready(t) => Some(t),
            _ => None,
        }
    }
    /// The track, if it can be played from: `Ready`, or `Streaming`.
    pub fn playable(&self) -> Option<&Arc<Track>> {
        match self {
            SlotView::Ready(t) | SlotView::Streaming(t) => Some(t),
            _ => None,
        }
    }
}

/// One row of the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// Names the row, not the track: the same track twice has two ids.
    pub id: String,
    pub uri: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListError {
    /// The URI of this row (from 0) is not one the loader may ever fetch.
    Refused(usize, UriError),
    /// More than `max_entries` rows.
    Full,
    /// No start was given and the current row, which is in use, is not in the list.
    CurrentMissing,
    /// The row to start with is not in the list.
    NoSuchTrack,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SelectError {
    NoSuchTrack,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdvanceError {
    /// Nothing is selected.
    NotActive,
    /// The current track is the last one.
    EndOfPlaylist,
}

/// Counters, for tests and the status page; nothing here is ever acted on.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Stats {
    pub started: u64,
    pub loaded: u64,
    pub failed: u64,
    /// Loads that ended in [`LoadError::Cancelled`].
    pub cancelled: u64,
    /// Finished loads whose generation or entry was retired meanwhile: the track is dropped, never stored.
    pub stale_dropped: u64,
    /// Preloads that did not fit the RAM budget and wait for the advance.
    pub deferred: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Snapshot {
    pub generation: u64,
    pub active: bool,
    /// 1-based place of the current row, 0 when there is none.
    pub current: u32,
    pub total: u32,
    /// Bytes of RAM the loader holds now (tracks, a body and samples in the making).
    pub held_bytes: u64,
    /// Callers blocked in a wait right now.
    pub waiting: u32,
}

enum Slot {
    Empty,
    Loading(u64),
    /// Still loading (job id), handed out as playable.
    Streaming(u64, Arc<Track>),
    Ready(Arc<Track>),
    Failed(LoadError),
}

struct Row {
    /// The row's name in the list.
    name: String,
    /// The loader's own number for it, never used twice.
    id: u64,
    uri: String,
    slot: Slot,
    /// A preload that did not fit: not tried again until the next select or advance.
    deferred: bool,
}

struct Inflight {
    job: u64,
    cancel: Cancel,
}

struct State {
    entries: Vec<Row>,
    current: usize,
    active: bool,
    generation: u64,
    next_entry: u64,
    next_job: u64,
    inflight: Option<Inflight>,
    shutdown: bool,
    stats: Stats,
    waiting: u32,
}

struct Job {
    id: u64,
    entry: u64,
    generation: u64,
    uri: String,
    cancel: Cancel,
    /// It started as the next track's preload (the entry was not the current one).
    preload: bool,
}

struct Shared {
    state: Mutex<State>,
    /// The worker waits here for something to load.
    work: Condvar,
    /// Consumers wait here for a slot to change.
    changed: Condvar,
    budget: Arc<Budget>,
    source: Arc<dyn Source>,
    config: Config,
}

pub struct Loader {
    shared: Arc<Shared>,
    worker: Option<JoinHandle<()>>,
}

impl Loader {
    /// The host's loader: HTTP from the allowed origins.
    pub fn start(config: Config) -> Loader {
        let source = Arc::new(HttpSource { config: config.clone() });
        Loader::with_source(config, source)
    }

    /// A loader over another [`Source`]; `config` still decides what may be listed and how much RAM there is.
    pub fn with_source(config: Config, source: Arc<dyn Source>) -> Loader {
        let shared = Arc::new(Shared {
            state: Mutex::new(State {
                entries: Vec::new(),
                current: 0,
                active: false,
                generation: 1,
                next_entry: 1,
                next_job: 1,
                inflight: None,
                shutdown: false,
                stats: Stats::default(),
                waiting: 0,
            }),
            work: Condvar::new(),
            changed: Condvar::new(),
            budget: Budget::new(config.ram_budget_bytes),
            source,
            config,
        });
        let worker = {
            let shared = shared.clone();
            std::thread::Builder::new().name("loader".into()).spawn(move || shared.run()).expect("spawn the loader thread")
        };
        Loader { shared, worker: Some(worker) }
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.shared.lock()
    }

    /// Replaces the list; with `start`, selects that row in the same step (as [`Loader::select`]). An error changes nothing.
    pub fn set_list(&self, list: &[Entry], start: Option<&str>) -> Result<(), ListError> {
        if list.len() > self.shared.config.max_entries {
            return Err(ListError::Full);
        }
        for (i, e) in list.iter().enumerate() {
            self.shared.config.check(&e.uri).map_err(|why| ListError::Refused(i, why))?;
        }
        let place = |name: &str| list.iter().position(|e| e.id == name).map(|i| i + 1);
        let mut st = self.lock();
        let current = match start {
            Some(name) => place(name).ok_or(ListError::NoSuchTrack)?,
            None => match st.current.checked_sub(1).map(|i| &st.entries[i]).and_then(|r| list.iter().position(|e| e.id == r.name && e.uri == r.uri)).map(|i| i + 1) {
                Some(i) => i,
                None if st.active => return Err(ListError::CurrentMissing),
                None => 0,
            },
        };
        let mut old: Vec<Option<Row>> = std::mem::take(&mut st.entries).into_iter().map(Some).collect();
        for e in list {
            let kept = old.iter_mut().find(|r| r.as_ref().is_some_and(|r| r.name == e.id && r.uri == e.uri)).and_then(Option::take);
            let row = kept.unwrap_or_else(|| {
                let id = st.next_entry;
                st.next_entry += 1;
                Row { name: e.id.clone(), id, uri: e.uri.clone(), slot: Slot::Empty, deferred: false }
            });
            st.entries.push(row);
        }
        st.cancel_orphan();
        st.current = current;
        if start.is_some() {
            st.select(current);
        }
        st.trim();
        self.shared.wake(&st);
        Ok(())
    }

    /// Starts loading this row and makes the loader active.
    pub fn select(&self, id: &str) -> Result<(), SelectError> {
        let mut st = self.lock();
        let i = st.entries.iter().position(|e| e.name == id).ok_or(SelectError::NoSuchTrack)?;
        st.select(i + 1);
        st.trim();
        self.shared.wake(&st);
        Ok(())
    }

    /// The current track's turn is over and the next one starts (a gapless change). The finished track's RAM is dropped
    /// here (a consumer that still holds its `Arc` keeps it until it lets go; the budget counts it until then).
    pub fn advance(&self) -> Result<SlotView, AdvanceError> {
        let mut st = self.lock();
        if !st.active || st.current == 0 {
            return Err(AdvanceError::NotActive);
        }
        if st.current >= st.entries.len() {
            return Err(AdvanceError::EndOfPlaylist);
        }
        st.current += 1;
        for e in &mut st.entries {
            e.deferred = false;
        }
        st.trim();
        self.shared.wake(&st);
        Ok(st.view(st.current))
    }

    /// Gives up every load, drops every loaded track, keeps the list and the current row. Never an error.
    pub fn stop(&self) {
        let mut st = self.lock();
        st.generation += 1;
        st.active = false;
        st.retire_loads();
        for e in &mut st.entries {
            e.slot = Slot::Empty;
            e.deferred = false;
        }
        self.shared.wake(&st);
    }

    /// The current entry's track.
    pub fn current(&self) -> SlotView {
        let st = self.lock();
        st.view(st.current)
    }

    /// The entry after the current one.
    pub fn next(&self) -> SlotView {
        let st = self.lock();
        if st.current == 0 { SlotView::Absent } else { st.view(st.current + 1) }
    }

    /// Every row's track, in the order of the list: one picture, for a status.
    pub fn slots(&self) -> Vec<SlotView> {
        let st = self.lock();
        (1..=st.entries.len()).map(|i| st.view(i)).collect()
    }

    /// Blocks until the current track is no longer loading (ready or failed), nothing is selected, or `timeout`; returns
    /// what it is then. A cancel (stop, a select elsewhere) ends the wait too.
    pub fn wait_current(&self, timeout: Duration) -> SlotView {
        self.wait(timeout, false, |st| st.current)
    }

    /// As [`Loader::wait_current`], returning as soon as the track is playable ([`SlotView::Streaming`]): the engine's
    /// start, which does not wait for the whole track.
    pub fn wait_current_playable(&self, timeout: Duration) -> SlotView {
        self.wait(timeout, true, |st| st.current)
    }

    /// As [`Loader::wait_current`], for the next entry (the preload). `Empty` returns at once when nothing will load it.
    pub fn wait_next(&self, timeout: Duration) -> SlotView {
        self.wait(timeout, false, |st| if st.current == 0 { 0 } else { st.current + 1 })
    }

    fn wait(&self, timeout: Duration, playable: bool, which: impl Fn(&State) -> usize) -> SlotView {
        let deadline = Instant::now() + timeout;
        let mut st = self.lock();
        // What is waited for is this entry in this generation: another select, a stop or a list without it retires the wait instead of
        // handing the caller whatever track the list holds by then.
        let (id, generation) = (st.entries.get(which(&st).wrapping_sub(1)).map(|e| e.id), st.generation);
        let mut waited = false;
        loop {
            let Some(i) = id.and_then(|id| st.entries.iter().position(|e| e.id == id)) else {
                return if id.is_none() { SlotView::Absent } else { SlotView::Retired };
            };
            if st.generation != generation {
                return SlotView::Retired;
            }
            let view = st.view(i + 1);
            let wanted = st.wanted().contains(&Some(i));
            let pending = match view {
                SlotView::Loading => true,
                SlotView::Streaming(_) => !playable,
                SlotView::Empty => wanted && !st.entries[i].deferred,
                _ => false,
            };
            if !pending && waited && matches!(view, SlotView::Empty) && !wanted && !st.entries[i].deferred {
                return SlotView::Retired;
            }
            let now = Instant::now();
            if !pending || now >= deadline {
                return view;
            }
            waited = true;
            st.waiting += 1;
            st = self.shared.changed.wait_timeout(st, deadline - now).unwrap_or_else(|e| e.into_inner()).0;
            st.waiting -= 1;
        }
    }

    /// Blocks until the worker has nothing to do (no load in flight and none wanted that is not deferred), or `timeout`.
    /// Returns whether it is idle. For tests and for a consumer that wants "everything loadable is loaded".
    pub fn wait_idle(&self, timeout: Duration) -> bool {
        let deadline = Instant::now() + timeout;
        let mut st = self.lock();
        loop {
            let busy = st.inflight.is_some() || st.wanted().into_iter().flatten().any(|i| matches!(st.entries[i].slot, Slot::Empty) && !st.entries[i].deferred);
            let now = Instant::now();
            if !busy {
                return true;
            }
            if now >= deadline {
                return false;
            }
            st = self.shared.changed.wait_timeout(st, deadline - now).unwrap_or_else(|e| e.into_inner()).0;
        }
    }

    pub fn snapshot(&self) -> Snapshot {
        let st = self.lock();
        Snapshot {
            generation: st.generation,
            active: st.active,
            current: st.current as u32,
            total: st.entries.len() as u32,
            held_bytes: self.shared.budget.used(),
            waiting: st.waiting,
        }
    }

    pub fn generation(&self) -> u64 {
        self.lock().generation
    }

    pub fn stats(&self) -> Stats {
        self.lock().stats
    }

    /// The URI of entry `index` (1-based), for status.
    pub fn uri(&self, index: u32) -> Option<String> {
        let st = self.lock();
        st.entries.get((index as usize).checked_sub(1)?).map(|e| e.uri.clone())
    }
}

impl Drop for Loader {
    fn drop(&mut self) {
        {
            let mut st = self.shared.lock();
            st.shutdown = true;
            if let Some(f) = &st.inflight {
                f.cancel.cancel();
            }
            self.shared.work.notify_all();
        }
        if let Some(w) = self.worker.take() {
            let _ = w.join();
        }
    }
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn wake(&self, _st: &State) {
        self.work.notify_all();
        self.changed.notify_all();
    }

    fn run(&self) {
        let _alive = crate::WorkerGuard::enter();
        loop {
            let job = {
                let mut st = self.lock();
                loop {
                    if st.shutdown {
                        return;
                    }
                    if let Some(job) = st.pick() {
                        break job;
                    }
                    st = self.work.wait(st).unwrap_or_else(|e| e.into_inner());
                }
            };
            let result = self.source.load_progressive(&job.uri, &job.cancel, &self.budget, &mut |track| {
                let mut st = self.lock();
                st.stream(&job, track);
                self.wake(&st);
            });
            let mut st = self.lock();
            st.finish(&job, result);
            self.wake(&st);
        }
    }
}

impl State {
    /// The 0-based entries the loader wants in RAM: the current one, and the next.
    fn wanted(&self) -> [Option<usize>; 2] {
        if !self.active || self.current == 0 || self.current > self.entries.len() {
            return [None, None];
        }
        let cur = self.current - 1;
        let next = (cur + 1 < self.entries.len()).then_some(cur + 1);
        [Some(cur), next]
    }

    fn view(&self, index: usize) -> SlotView {
        match index.checked_sub(1).and_then(|i| self.entries.get(i)) {
            None => SlotView::Absent,
            Some(e) => match &e.slot {
                Slot::Empty => SlotView::Empty,
                Slot::Loading(_) => SlotView::Loading,
                Slot::Streaming(_, t) => SlotView::Streaming(t.clone()),
                Slot::Ready(t) => SlotView::Ready(t.clone()),
                Slot::Failed(e) => SlotView::Failed(*e),
            },
        }
    }

    /// Cancels the load in flight and forgets that any entry is loading (the worker's result, when it comes, finds no
    /// entry waiting for it and is dropped).
    fn retire_loads(&mut self) {
        if let Some(f) = &self.inflight {
            f.cancel.cancel();
        }
        for e in &mut self.entries {
            if matches!(e.slot, Slot::Loading(_) | Slot::Streaming(..)) {
                e.slot = Slot::Empty;
            }
        }
    }

    /// Drops what is outside the wanted window: loads in flight are cancelled, loaded tracks let go.
    fn trim(&mut self) {
        let wanted = self.wanted();
        let mut cancel = None;
        for (i, e) in self.entries.iter_mut().enumerate() {
            if wanted.contains(&Some(i)) {
                continue;
            }
            match e.slot {
                Slot::Loading(job) | Slot::Streaming(job, _) => cancel = Some(job),
                Slot::Ready(_) => {}
                _ => continue,
            }
            e.slot = Slot::Empty;
        }
        if let (Some(job), Some(f)) = (cancel, &self.inflight) {
            if f.job == job {
                f.cancel.cancel();
            }
        }
    }

    /// Row `i` (from 1) becomes the current one in a new generation: whatever was loading is given up, a failed track is tried again.
    fn select(&mut self, i: usize) {
        self.generation += 1;
        self.retire_loads();
        self.active = true;
        self.current = i;
        for e in &mut self.entries {
            e.deferred = false;
        }
        if matches!(self.entries[i - 1].slot, Slot::Failed(_)) {
            self.entries[i - 1].slot = Slot::Empty;
        }
    }

    /// Cancels the load in flight if the row it was for is gone: it has no slot to finish into.
    fn cancel_orphan(&mut self) {
        if let Some(f) = &self.inflight {
            if !self.entries.iter().any(|e| matches!(e.slot, Slot::Loading(j) | Slot::Streaming(j, _) if j == f.job)) {
                f.cancel.cancel();
            }
        }
    }

    /// The next load the worker should start, marked as started.
    fn pick(&mut self) -> Option<Job> {
        if self.inflight.is_some() {
            return None;
        }
        let idx = self.wanted().into_iter().flatten().find(|i| {
            let e = &self.entries[*i];
            matches!(e.slot, Slot::Empty) && !e.deferred
        })?;
        let preload = idx + 1 != self.current;
        let id = self.next_job;
        self.next_job += 1;
        let cancel = Cancel::new();
        let e = &mut self.entries[idx];
        e.slot = Slot::Loading(id);
        self.inflight = Some(Inflight { job: id, cancel: cancel.clone() });
        self.stats.started += 1;
        Some(Job { id, entry: e.id, generation: self.generation, uri: e.uri.clone(), cancel, preload })
    }

    /// The entry `job` loads, if it still waits for that job in the job's generation.
    fn waiting_for(&self, job: &Job) -> Option<usize> {
        let i = self.entries.iter().position(|e| e.id == job.entry && matches!(e.slot, Slot::Loading(j) | Slot::Streaming(j, _) if j == job.id))?;
        (job.generation == self.generation).then_some(i)
    }

    /// A load in flight has made its track playable: the entry shows it (`Streaming`) if it still waits for this job.
    fn stream(&mut self, job: &Job, track: &Arc<Track>) {
        if let Some(i) = self.waiting_for(job) {
            self.entries[i].slot = Slot::Streaming(job.id, track.clone());
        }
    }

    /// A load ended. Kept only if its generation is still the current one and its entry still waits for it.
    fn finish(&mut self, job: &Job, result: Result<Arc<Track>, LoadError>) {
        self.inflight = None;
        let current_idx = self.current;
        let waiting = self.waiting_for(job);
        let idx = match waiting {
            Some(i) => i,
            _ => {
                match result {
                    Ok(_) => self.stats.stale_dropped += 1,
                    Err(LoadError::Cancelled) => self.stats.cancelled += 1,
                    Err(_) => {}
                }
                return;
            }
        };
        match result {
            Ok(track) => {
                self.stats.loaded += 1;
                self.entries[idx].slot = Slot::Ready(track);
            }
            Err(LoadError::OverBudget) => {
                if idx + 1 != current_idx {
                    // an optional preload that does not fit: waits for the advance
                    self.stats.deferred += 1;
                    self.entries[idx].slot = Slot::Empty;
                    self.entries[idx].deferred = true;
                } else if job.preload || self.evict_optional(idx) {
                    // The track is the current one and the RAM it needs is held by something optional: a preload it was
                    // promoted from (it met the budget while another track was still held), or tracks kept for later
                    // (the next one, an earlier selection's). Let go of those and load it again, once: the retry is not a
                    // preload and finds nothing left to evict.
                    self.entries[idx].slot = Slot::Empty;
                } else {
                    self.stats.failed += 1;
                    self.entries[idx].slot = Slot::Failed(LoadError::OverBudget);
                }
            }
            Err(err) => {
                if err == LoadError::Cancelled {
                    self.stats.cancelled += 1;
                } else {
                    self.stats.failed += 1;
                }
                self.entries[idx].slot = Slot::Failed(err);
            }
        }
    }

    /// Drops every loaded track but entry `keep`'s (they are all optional: the current track is `keep`); true if any was.
    fn evict_optional(&mut self, keep: usize) -> bool {
        let mut any = false;
        for (i, e) in self.entries.iter_mut().enumerate() {
            if i != keep && matches!(e.slot, Slot::Ready(_)) {
                e.slot = Slot::Empty;
                e.deferred = true;
                any = true;
            }
        }
        any
    }
}
