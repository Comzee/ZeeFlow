// SPDX-License-Identifier: MIT
//! Which work goes to which card, and what became of it.

use crate::{
    board::{CardError, CardInfo, Drill},
    host::Stage,
    layout::{Cut, Layout},
    stream::{Channel, Setup},
    worker::{OpenBoard, Worker},
};
use dsp_api::Fir;
use std::{fmt, sync::Arc, time::Duration};

/// The two kinds of work that can be placed separately.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Work {
    /// Rate conversion: many short blocks, wanted soon.
    Filter,
    /// Convolution and other large operations: much memory, less hurry.
    Convolution,
}

/// Which card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Which {
    /// The one with the most free memory.
    Best,
    /// By its number in [`cards`].
    Number(u32),
}

/// Where a kind of work is done.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place { Processor, Card(Which) }

/// The user's choice.
#[derive(Clone, Copy, Debug)]
pub struct Placement {
    pub filters: Place,
    pub convolutions: Place,
    /// Card memory each kind of work may take, in bytes.
    pub memory_limit: u64,
}

impl Placement {
    pub const OFF: Placement = Placement { filters: Place::Processor, convolutions: Place::Processor, memory_limit: u64::MAX };
    pub const EVERYTHING: Placement = Placement { filters: Place::Card(Which::Best), convolutions: Place::Card(Which::Best), memory_limit: u64::MAX };
    pub const CONVOLUTION_ONLY: Placement = Placement { filters: Place::Processor, ..Placement::EVERYTHING };
}

/// The cards of this computer; the reason if there are none.
pub fn cards() -> Result<Vec<CardInfo>, CardError> {
    #[cfg(feature = "cuda")]
    return crate::cuda::cards();
    #[cfg(not(feature = "cuda"))]
    Err(CardError("this program was built without the `cuda` feature".into()))
}

/// Opens the card that `which` names.
fn cuda_worker(which: Which, urgent: bool, memory_limit: u64) -> Result<Worker, CardError> {
    let cards = cards()?;
    let card = match which {
        Which::Best => cards.iter().max_by_key(|c| c.memory_free).ok_or(CardError("no card found".into()))?,
        Which::Number(n) => cards.iter().find(|c| c.number == n).ok_or(CardError(format!("there is no card number {n}")))?,
    }.clone();
    #[cfg(feature = "cuda")]
    {
        let open: OpenBoard = Box::new(move || Ok(Box::new(crate::cuda::Cuda::open(card.number, urgent)?)));
        Worker::spawn(open, memory_limit)
    }
    #[cfg(not(feature = "cuda"))]
    { let _ = (card, urgent, memory_limit); unreachable!("no cards without the feature") }
}

/// Where the channels of one `open` run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    Card,
    /// On the processor, because the user wants it so.
    Processor,
    /// On the processor, because the card could not take it.
    FellBack(CardError),
}

impl fmt::Display for Outcome {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Outcome::Card => f.write_str("on the card"),
            Outcome::Processor => f.write_str("on the processor"),
            Outcome::FellBack(e) => write!(f, "on the processor: {e}"),
        }
    }
}

/// Patience when the rate of the music is not known: well inside a player's buffer of 400 ms.
const UNKNOWN_RATE: Duration = Duration::from_millis(250);

/// How a filter is opened.
#[derive(Clone, Copy, Debug)]
pub struct Settings {
    /// Rate of the music that goes in, in Hz. Only used to tell what is late. `None`, if the caller does not know it: a
    /// result is waited for only while the calls come faster than `patience` allows, which is when a buffer is filled.
    pub source_hz: Option<u32>,
    pub cut: Cut,
    /// How long a call may wait, beyond one cycle after handing it over, for a card that is late. `None`: half a cycle,
    /// or 250 ms from handing it over if the rate is not known.
    pub patience: Option<Duration>,
}

impl Settings {
    pub fn new(source_hz: u32) -> Settings { Settings { source_hz: Some(source_hz), cut: Cut::default(), patience: None } }
}

/// A filter that has been opened.
pub struct Opened {
    /// One per channel; they may move to different threads.
    pub channels: Vec<Channel>,
    pub outcome: Outcome,
    pub layouts: Vec<Layout>,
    /// Longest time one channel takes on the processor for one cycle, state rebuilt from scratch.
    pub rescue: Duration,
    /// Time one cycle of music lasts; zero if the rate is not known.
    pub cycle: Duration,
}

impl Opened {
    /// Whether the processor could take over all channels in the middle of the music, on `threads` threads, with an
    /// output buffer of one cycle. If not, a lost card can cause a gap.
    pub fn covered(&self, threads: usize) -> bool {
        let rounds = self.channels.len().div_ceil(threads.max(1)) as u32;
        self.cycle / 2 + self.rescue * rounds <= self.cycle
    }
}

/// The cards in use.
pub struct Offload { filters: Result<Worker, Outcome>, convolutions: Result<Worker, Outcome> }

impl Offload {
    /// Opens the cards. Never fails: work that has no card stays on the processor, and `open` says why.
    pub fn new(placement: Placement) -> Offload {
        let place = |place, urgent| match place {
            Place::Processor => Err(Outcome::Processor),
            Place::Card(which) => cuda_worker(which, urgent, placement.memory_limit).map_err(Outcome::FellBack),
        };
        Offload { filters: place(placement.filters, true), convolutions: place(placement.convolutions, false) }
    }

    /// Uses other makers' cards, or a stand-in for tests.
    pub fn with_boards(filters: Option<OpenBoard>, convolutions: Option<OpenBoard>, memory_limit: u64) -> Offload {
        let open = |b: Option<OpenBoard>| b.map_or(Err(Outcome::Processor), |b| Worker::spawn(b, memory_limit).map_err(Outcome::FellBack));
        Offload { filters: open(filters), convolutions: open(convolutions) }
    }

    fn worker(&self, work: Work) -> &Result<Worker, Outcome> { match work { Work::Filter => &self.filters, Work::Convolution => &self.convolutions } }

    /// Loads a filter of one stage or two (`firs`, in the order the music passes them) for `channels` channels.
    pub fn open(&self, work: Work, firs: &[&Fir], channels: usize, settings: Settings) -> Opened {
        assert!(matches!(firs.len(), 1 | 2) && channels > 0, "one or two stages, at least one channel");
        let layouts = layouts(firs, &settings.cut);
        let stages: Vec<Arc<Stage>> = firs.iter().zip(&layouts).map(|(f, l)| Arc::new(Stage::new(f, *l))).collect();
        let (lanes, outcome) = match self.worker(work) {
            Ok(worker) => match worker.open(stages.clone(), channels) {
                Ok(lanes) => (Some(lanes.into_iter().map(|l| (l, worker.clone())).collect::<Vec<_>>()), Outcome::Card),
                Err(e) => (None, Outcome::FellBack(e)),
            },
            Err(why) => (None, why.clone()),
        };
        // Group delay in output samples: each stage's centre, seen from the last rate.
        let centre = firs.iter().fold(0.0, |d, f| (d * f.up as f64 + f.centre) / f.down as f64);
        let cycle = settings.source_hz.map_or(Duration::ZERO, |hz| Duration::from_secs_f64(layouts[0].cycle_in() as f64 / hz.max(1) as f64));
        let mut lanes = lanes.map(Vec::into_iter);
        let mut channels: Vec<Channel> = (0..channels).map(|_| Channel::new(Setup {
            stages: &stages, centre, card: lanes.as_mut().and_then(Iterator::next), period: cycle,
            patience: settings.patience.unwrap_or(if cycle.is_zero() { UNKNOWN_RATE } else { cycle / 2 }),
        })).collect();
        let rescue = channels.iter_mut().map(Channel::rehearse).max().unwrap_or_default();
        Opened { channels, outcome, layouts, rescue, cycle }
    }

    /// Why this kind of work is not on a card at all, if it is not.
    pub fn refuses(&self, work: Work) -> Option<Outcome> {
        match self.worker(work) { Ok(w) => w.lost().map(Outcome::FellBack), Err(why) => Some(why.clone()) }
    }
    /// Whether a card was given up.
    pub fn is_lost(&self) -> bool { self.lost(Work::Filter).is_some() || self.lost(Work::Convolution).is_some() }
    /// Why a card was given up while playing, if it was.
    pub fn lost(&self, work: Work) -> Option<CardError> { self.worker(work).as_ref().ok().and_then(Worker::lost) }
    /// Card memory in use, in bytes.
    pub fn memory(&self, work: Work) -> u64 { self.worker(work).as_ref().map_or(0, Worker::memory) }
    /// Rehearses trouble.
    pub fn drill(&self, work: Work, drill: Drill) { if let Ok(w) = self.worker(work) { w.drill(drill) } }
}

/// The cuts of all stages. The second stage works through whatever the first one gives per cycle.
fn layouts(firs: &[&Fir], cut: &Cut) -> Vec<Layout> {
    let first = cut.layout(firs[0]);
    let mut all = vec![first];
    if let Some(second) = firs.get(1) {
        assert!(first.cycle_out() % second.down as usize == 0, "the second stage's divisor must divide the first stage's cycle");
        let per_cycle = first.cycle_out() / second.down as usize;
        // Every power of two that divides the cycle is possible; take the cheapest.
        let candidates = (6..=20).map(|b| 1usize << b).filter(|b| per_cycle % b == 0);
        let best = candidates.map(|b| Layout::new(second.taps.len(), second.up as usize, second.down as usize, b, per_cycle / b))
            .min_by(|a, b| a.cost().total_cmp(&b.cost()));
        all.push(best.expect("the first stage's cycle is a multiple of 64"));
    }
    all
}
