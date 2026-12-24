// SPDX-License-Identifier: MIT
//! The card behind the program's ordinary convolution engine: long filters go to the card, all others and everything the
//! card cannot take go to `dsp-convolver`. Any filter design works with it, unchanged.

use crate::{board::CardError, layout::Cut, Channel, Offload, Outcome, Place, Placement, Settings, Which, Work};
use dsp_api::{registry::Convolver, Fir, Process, Resampler};
use std::{sync::{Arc, Mutex}, time::Duration};

/// Shorter filters stay on the processor: there they run at some 30 times real time in stereo up to 705.6 kHz.
// SOURCE: own | docs/dsp/graphics-card.md, table "What it costs"
pub const FROM_TAPS: usize = 1 << 20;
/// Longest cycle in source samples: 0.37 s at 44.1 kHz, so that the processor can take over inside a buffer of 0.4 s.
const LONGEST_CYCLE: usize = 1 << 14;
/// How long the card stays open after its last filter. An open card takes some 50 W more than a closed one, and the next track
/// often wants the same filter.
const LINGER: Duration = Duration::from_secs(10);

/// The user's choices by name, for a settings file: (name, what it does).
pub const CHOICES: [(&str, &str); 4] = [
    ("off", "Everything on the processor: a million taps to 705.6 kHz in stereo take 3 % of one fast core."),
    ("filters", "Long upsampling filters on the card, convolution on the processor."),
    ("convolution", "Long convolutions (room, headphones) on the card, filters on the processor."),
    ("everything", "Both on the card."),
];

/// The placement for a name of [`CHOICES`].
pub fn placement(name: &str) -> Option<Placement> {
    let card = Place::Card(Which::Best);
    Some(match name {
        "off" => Placement::OFF,
        "filters" => Placement { filters: card, ..Placement::OFF },
        "convolution" => Placement::CONVOLUTION_ONLY,
        "everything" => Placement::EVERYTHING,
        _ => return None,
    })
}

/// Told for every filter that was long enough for the card, where it went and why.
pub type Tell = Arc<dyn Fn(&Fir, &Outcome) + Send + Sync>;

/// A card that is opened when the first long filter needs it and closed a while after the last one is gone.
pub struct SharedCard { open_card: Box<dyn Fn() -> Offload + Send + Sync>, from_taps: usize, linger: Duration, tell: Tell, card: Mutex<Option<Arc<Offload>>> }

/// One channel, and its share in keeping the card open.
struct Held { channel: Channel, _share: Share }
struct Share { card: Option<Arc<Offload>>, owner: Arc<SharedCard> }

impl SharedCard {
    pub fn new(placement: Placement, from_taps: usize, tell: Tell) -> Arc<SharedCard> {
        SharedCard::with(Box::new(move || Offload::new(placement)), from_taps, LINGER, tell)
    }

    /// With another way to open a card, for tests.
    pub fn with(open_card: Box<dyn Fn() -> Offload + Send + Sync>, from_taps: usize, linger: Duration, tell: Tell) -> Arc<SharedCard> {
        Arc::new(SharedCard { open_card, from_taps, linger, tell, card: Mutex::new(None) })
    }

    /// Whether the card is open now.
    pub fn is_open(&self) -> bool { self.card.lock().is_ok_and(|c| c.is_some()) }

    fn try_card(self: &Arc<Self>, work: Work, fir: &Fir, channels: usize) -> Option<Vec<Held>> {
        if fir.taps.len() < self.from_taps || channels == 0 { return None; }
        let card = {
            let Ok(mut slot) = self.card.lock() else { return None };
            // A card that was lost is not asked again: after most errors CUDA allows nothing until the program restarts.
            slot.get_or_insert_with(|| Arc::new((self.open_card)())).clone()
        };
        // From here on a share exists, so the card is closed again also when it is of no use.
        let share = || Share { card: Some(card.clone()), owner: self.clone() };
        let first = share();
        if let Some(why) = card.refuses(work) { (self.tell)(fir, &why); return None; }
        let cut = Cut { longest_cycle: LONGEST_CYCLE, ..Cut::default() };
        let open = card.open(work, &[fir], channels, Settings { source_hz: None, cut, patience: None });
        (self.tell)(fir, &open.outcome);
        if open.outcome != Outcome::Card { return None; }
        drop(first);
        Some(open.channels.into_iter().map(|channel| Held { channel, _share: share() }).collect())
    }

    /// The engine for upsampling filters, in the form the registry takes.
    pub fn convolver(self: &Arc<Self>) -> Convolver {
        let shared = self.clone();
        Arc::new(move |fir, channels| match shared.try_card(Work::Filter, fir, channels) {
            Some(held) => Some(held.into_iter().map(|h| Box::new(h) as Box<dyn Resampler>).collect()),
            None => dsp_convolver::resamplers(fir, channels),
        })
    }

    /// A convolution at one rate (room, headphones), one object per channel.
    pub fn processes(self: &Arc<Self>, fir: &Fir, channels: usize) -> Option<Vec<Box<dyn Process>>> {
        if (fir.up, fir.down) == (1, 1) && let Some(held) = self.try_card(Work::Convolution, fir, channels) {
            return Some(held.into_iter().map(|h| Box::new(h) as Box<dyn Process>).collect());
        }
        dsp_convolver::processes(fir, channels, &dsp_convolver::Options::default())
    }

    /// Why the card was given up while playing, if it was.
    pub fn lost(&self, work: Work) -> Option<CardError> { self.card.lock().ok()?.as_ref()?.lost(work) }

    /// Closes the card now if nothing uses it, and waits until that is done. For a program that ends by `exit`, or that keeps
    /// its list of parts in a static; otherwise dropping the last handle does the same.
    pub fn close(&self) { self.close_if_unused(); }

    fn close_if_unused(&self) {
        let unused = self.card.lock().ok().and_then(|mut slot| {
            // The slot's own handle is the last one, and a card that broke stays known as broken.
            if slot.as_ref().is_some_and(|c| Arc::strong_count(c) == 1 && !c.is_lost()) { slot.take() } else { None }
        });
        drop(unused);                                         // may wait for the driver, so outside the lock
    }
}

impl Drop for Share {
    /// Never waits: the closing is done by a thread of its own, later.
    fn drop(&mut self) {
        self.card = None;
        // First let go, then look, so that of several that go at once the last one sees it. If the lock is taken, let the
        // thread look.
        if let Ok(slot) = self.owner.card.try_lock() && slot.as_ref().is_none_or(|c| Arc::strong_count(c) > 1) { return; }
        // A weak handle: when the program lets go of everything the card is closed there and then, and the program waits for it.
        // One that ends while its driver is still cleaning up can crash (1 of 80 short programs did).
        let (owner, linger) = (Arc::downgrade(&self.owner), self.owner.linger);
        let _ = std::thread::Builder::new().name("card-close".into()).spawn(move || {
            std::thread::sleep(linger);
            if let Some(owner) = owner.upgrade() { owner.close_if_unused(); }
        });
    }
}

impl Resampler for Held {
    fn process(&mut self, input: &[f64], output: &mut Vec<f64>) { Resampler::process(&mut self.channel, input, output) }
    fn flush(&mut self, output: &mut Vec<f64>) { self.channel.flush(output) }
    fn reset(&mut self) { Resampler::reset(&mut self.channel) }
    fn max_output(&self, input_len: usize) -> usize { self.channel.max_output(input_len) }
    fn delay(&self) -> f64 { Resampler::delay(&self.channel) }
}
impl Process for Held {
    fn process(&mut self, block: &mut [f64]) { Process::process(&mut self.channel, block) }
    fn reset(&mut self) { Process::reset(&mut self.channel) }
    fn delay(&self) -> usize { Process::delay(&self.channel) }
}
