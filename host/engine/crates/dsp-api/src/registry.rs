// SPDX-License-Identifier: MIT
//! DSP parts by name.
//!
//! A part is registered as a function that makes it, because one name serves many streams: each has its own rate, word
//! length and channels. A maker returns `None` for a setup it does not offer, and the host then refuses the track with a
//! reason. It never falls back to another part.
//!
//! What a listener reads when choosing is added with [`Registry::describe`]:
//!
//! ```
//! use dsp_api::{About, Cost, Group, Kind, Registry};
//! # fn example(registry: &mut Registry, make: dsp_api::registry::MakeQuantiser) {
//! registry.add_quantiser("deep-5", make);
//! registry.describe(Kind::Quantiser, "deep-5",
//!     About::new("Deep, fifth order", "Least noise below 10 kHz; more of it far above hearing.", Cost::Low)
//!         .group(Group::Shaper).offers(|_, output_hz| output_hz >= 352_800).measured_ns(6.5).recommended());
//! # }
//! ```

use crate::api::{Fir, FirDesign, LinkedProcess, Modulator, Process, Quantiser, Resampler, VolumeStage};
use std::collections::BTreeMap;
use std::fmt;
use std::sync::Arc;

/// What a maker needs to know.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Setup {
    /// The rate the part works at. For a modulator the DSD rate, for a process or a quantiser the output rate.
    pub rate_hz: u32,
    /// The word length asked of a quantiser, 16 to 32. Others ignore it.
    pub bits: u32,
    /// Objects wanted, one per channel. Parts that use random numbers give each channel its own.
    pub channels: usize,
}

/// Source rate, output rate, channels: one resampler per channel. Called when a stream starts, off the audio path. A maker
/// that designs something expensive keeps it for the next call.
pub type MakeFilter = Arc<dyn Fn(u32, u32, usize) -> Option<Vec<Box<dyn Resampler>>> + Send + Sync>;
/// Turns a finished design into resamplers, one per channel: the convolution engine.
pub type Convolver = Arc<dyn Fn(&Fir, usize) -> Option<Vec<Box<dyn Resampler>>> + Send + Sync>;
pub type MakeProcess = Arc<dyn Fn(&Setup) -> Option<Vec<Box<dyn Process>>> + Send + Sync>;
/// One object for all channels.
pub type MakeLinkedProcess = Arc<dyn Fn(&Setup) -> Option<Box<dyn LinkedProcess>> + Send + Sync>;
pub type MakeQuantiser = Arc<dyn Fn(&Setup) -> Option<Vec<Box<dyn Quantiser>>> + Send + Sync>;
pub type MakeModulator = Arc<dyn Fn(&Setup) -> Option<Vec<Box<dyn Modulator>>> + Send + Sync>;

/// Rate of the music's source, of the input and of the DSD, channels: the resamplers from the chosen filter's rate, where volume
/// and limiter are, on to the modulator.
pub type MakeDsdStep = Arc<dyn Fn(u32, u32, u32, usize) -> Option<Vec<Box<dyn Resampler>>> + Send + Sync>;

/// One stage per channel, for the output rate. `None`: not at this rate, and the volume is then the plain gain.
pub type MakeVolumeStage = Arc<dyn Fn(&Setup) -> Option<Vec<Box<dyn VolumeStage>>> + Send + Sync>;

/// The four kinds of part.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Filter,
    Process,
    Quantiser,
    Modulator,
}

impl fmt::Display for Kind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Kind::Filter => "filter",
            Kind::Process => "process",
            Kind::Quantiser => "quantiser",
            Kind::Modulator => "modulator",
        })
    }
}

/// No part of that kind has this name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnknownPart {
    pub kind: Kind,
    pub name: String,
    pub known: Vec<String>,
}

impl fmt::Display for UnknownPart {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "there is no {} named \"{}\"; this program has: {}", self.kind, self.name, if self.known.is_empty() { "none".into() } else { self.known.join(", ") })
    }
}

impl std::error::Error for UnknownPart {}

/// Processor time compared with the other parts of the kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Cost {
    Low,
    Medium,
    High,
    Extreme,
}

/// Where a part stands in the player's list, which is in this order. Take the one that says most about why somebody would
/// choose it: a long filter that is in minimum phase is `MinimumPhase`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Group {
    // Filters
    SharpEdge,
    Long,
    Gentle,
    MinimumPhase,
    Adaptive,
    LightOnCpu,
    // Dithers and shapers
    Dither,
    Shaper,
    // Modulators: one that decides each bit at once, one that tries several streams of bits side by side, and one that decides groups of bits
    Modulator,
    LookAhead,
    Words,
    // Formats
    Pcm,
    Dsd,
    /// The choice to have no such part.
    Off,
    /// Not said.
    Other,
}

impl Group {
    /// For people.
    pub fn title(self) -> &'static str {
        match self {
            Group::SharpEdge => "Sharp edge",
            Group::Long => "Long",
            Group::Gentle => "Gentle",
            Group::MinimumPhase => "Minimum phase",
            Group::Adaptive => "Follows the music",
            Group::LightOnCpu => "Light on the processor",
            Group::Dither => "Plain dither",
            Group::Shaper => "Noise shapers",
            Group::Modulator => "One path",
            Group::LookAhead => "Several paths",
            Group::Words => "Whole words",
            Group::Pcm => "PCM",
            Group::Dsd => "DSD",
            Group::Off => "Off",
            Group::Other => "Other",
        }
    }
}

/// Source rate, output rate: does the part work there? For anything but a filter both are the rate it works at.
pub type Offers = Arc<dyn Fn(u32, u32) -> bool + Send + Sync>;

/// The two lists of filters in the player: for sources of 44.1 and 48 kHz, and for those above.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sources {
    All,
    Only1x,
    OnlyHires,
}

/// What a listener is told about a part, and what the host can know without making it.
#[derive(Clone)]
pub struct About {
    /// Short and plain, for a list.
    pub title: String,
    /// One line: what you gain and what you pay.
    pub summary: String,
    pub group: Group,
    pub cost: Cost,
    /// Measured nanoseconds per output sample and channel on one core of an Intel i9-12900K. `None`: not measured. Never an estimate.
    pub ns_per_sample: Option<f32>,
    /// Filters: for sources of 44.1 and 48 kHz, and for those above.
    pub for_1x: bool,
    pub for_hires: bool,
    /// Must be cheap: no filter is designed for it. `None`: not known.
    pub offers: Option<Offers>,
    pub recommended: bool,
    /// Filters: in which list the recommendation stands.
    pub recommended_for: Sources,
    /// Processes: it has to see the samples of the file, so it works ahead of the filter only.
    pub source_only: bool,
    /// Processes: at a rate it does not offer there is nothing for it to do, and the music passes as it is.
    pub idle_elsewhere: bool,
}

impl About {
    /// For all sources, in no group, not measured, rates not known, not recommended.
    pub fn new(title: &str, summary: &str, cost: Cost) -> About {
        About { title: title.into(), summary: summary.into(), group: Group::Other, cost, ns_per_sample: None, for_1x: true, for_hires: true, offers: None, recommended: false, recommended_for: Sources::All, source_only: false, idle_elsewhere: false }
    }
    pub fn group(mut self, group: Group) -> About {
        self.group = group;
        self
    }
    pub fn measured_ns(mut self, per_output_sample_and_channel: f32) -> About {
        self.ns_per_sample = Some(per_output_sample_and_channel);
        self
    }
    /// A filter only for sources of 44.1 and 48 kHz.
    pub fn only_1x(mut self) -> About {
        self.for_hires = false;
        self
    }
    /// A filter only for sources above 48 kHz.
    pub fn only_hires(mut self) -> About {
        self.for_1x = false;
        self
    }
    pub fn offers(mut self, offers: impl Fn(u32, u32) -> bool + Send + Sync + 'static) -> About {
        self.offers = Some(Arc::new(offers));
        self
    }
    pub fn recommended(mut self) -> About {
        self.recommended = true;
        self
    }
    /// A process that has to see the samples of the file, such as one that looks for cut-off peaks.
    pub fn source_only(mut self) -> About {
        self.source_only = true;
        self
    }
    /// A process with nothing to do at the rates it does not [`offer`](About::offers), such as a filter whose edge lies above the band. Without this a
    /// rate it does not offer is a reason to refuse the music.
    pub fn idle_elsewhere(mut self) -> About {
        self.idle_elsewhere = true;
        self
    }
    /// A filter recommended for sources of 44.1 and 48 kHz; it stands in the other list without the mark.
    pub fn recommended_1x(mut self) -> About {
        self.recommended_for = Sources::Only1x;
        self.recommended()
    }
    /// A filter recommended for sources above 48 kHz.
    pub fn recommended_hires(mut self) -> About {
        self.recommended_for = Sources::OnlyHires;
        self.recommended()
    }
    pub fn is_recommended(&self, hires: bool) -> bool {
        self.recommended && self.recommended_for != if hires { Sources::Only1x } else { Sources::OnlyHires }
    }
}

/// The parts this program has.
#[derive(Clone, Default)]
pub struct Registry {
    filters: BTreeMap<String, MakeFilter>,
    processes: BTreeMap<String, MakeProcess>,
    linked: BTreeMap<String, MakeLinkedProcess>,
    quantisers: BTreeMap<String, MakeQuantiser>,
    modulators: BTreeMap<String, MakeModulator>,
    about: BTreeMap<(Kind, String), About>,
    dsd_step: Option<MakeDsdStep>,
    volume_stage: Option<MakeVolumeStage>,
}

fn insert<T>(map: &mut BTreeMap<String, T>, kind: Kind, name: &str, part: T) {
    // The control interface uses the name as the option's id.
    let plain = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-');
    assert!((1..=64).contains(&name.len()) && name.chars().all(plain), "the name \"{name}\": 1 to 64 letters, digits, . _ or -");
    // Two crates that claim one name are a mistake in the program, found at its first start.
    assert!(map.insert(name.to_string(), part).is_none(), "there are two parts of the kind {kind} named \"{name}\"");
}

fn find<T: Clone>(map: &BTreeMap<String, T>, kind: Kind, name: &str) -> Result<T, UnknownPart> {
    map.get(name).cloned().ok_or_else(|| UnknownPart { kind, name: name.to_string(), known: map.keys().cloned().collect() })
}

impl Registry {
    pub fn new() -> Registry {
        Registry::default()
    }

    /// Each `add_` call panics when the name is taken, or is not 1 to 64 letters, digits, `.`, `_` or `-`.
    pub fn add_filter(&mut self, name: &str, make: MakeFilter) {
        insert(&mut self.filters, Kind::Filter, name, make);
    }
    /// A FIR design run by a convolution engine: any design goes with any engine.
    pub fn add_fir(&mut self, design: Arc<dyn FirDesign + Send + Sync>, convolver: Convolver) {
        let name = design.name();
        self.add_filter(name, Arc::new(move |source_hz, output_hz, channels| convolver(&design.design(source_hz, output_hz)?, channels)));
    }
    pub fn add_process(&mut self, name: &str, make: MakeProcess) {
        assert!(!self.linked.contains_key(name), "there are two parts of the kind process named \"{name}\"");
        insert(&mut self.processes, Kind::Process, name, make);
    }
    /// A process of the same kind, and the same list of names, that sees all channels at once.
    pub fn add_linked_process(&mut self, name: &str, make: MakeLinkedProcess) {
        assert!(!self.processes.contains_key(name), "there are two parts of the kind process named \"{name}\"");
        insert(&mut self.linked, Kind::Process, name, make);
    }
    pub fn add_quantiser(&mut self, name: &str, make: MakeQuantiser) {
        insert(&mut self.quantisers, Kind::Quantiser, name, make);
    }
    /// Its input is music at the DSD rate, 1.0 being 0 dBFS as everywhere. It makes 50 % modulation of that itself.
    pub fn add_modulator(&mut self, name: &str, make: MakeModulator) {
        insert(&mut self.modulators, Kind::Modulator, name, make);
    }

    /// How this program gets to DSD rates. There is one such step; a later call replaces it.
    pub fn set_dsd_step(&mut self, make: MakeDsdStep) {
        self.dsd_step = Some(make);
    }
    pub fn dsd_step(&self) -> Option<MakeDsdStep> {
        self.dsd_step.clone()
    }

    /// What takes the place of the plain gain when the listener wants the tone to follow the volume. There is one; a later call replaces it.
    pub fn set_volume_stage(&mut self, make: MakeVolumeStage) {
        self.volume_stage = Some(make);
    }
    pub fn volume_stage(&self) -> Option<MakeVolumeStage> {
        self.volume_stage.clone()
    }

    /// Adds the text to a part that is registered; panics when there is none of that name.
    pub fn describe(&mut self, kind: Kind, name: &str, about: About) {
        assert!(self.has(kind, name), "there is no {kind} named \"{name}\" to describe");
        self.about.insert((kind, name.to_string()), about);
    }
    /// What [`describe`](Registry::describe) was given. A part without it can be used all the same.
    pub fn about(&self, kind: Kind, name: &str) -> Option<&About> {
        self.about.get(&(kind, name.to_string()))
    }
    pub fn has(&self, kind: Kind, name: &str) -> bool {
        match kind {
            Kind::Filter => self.filters.contains_key(name),
            Kind::Process => self.processes.contains_key(name) || self.linked.contains_key(name),
            Kind::Quantiser => self.quantisers.contains_key(name),
            Kind::Modulator => self.modulators.contains_key(name),
        }
    }

    pub fn filter(&self, name: &str) -> Result<MakeFilter, UnknownPart> {
        find(&self.filters, Kind::Filter, name)
    }
    pub fn process(&self, name: &str) -> Result<MakeProcess, UnknownPart> {
        find(&self.processes, Kind::Process, name).map_err(|e| UnknownPart { known: self.names(Kind::Process), ..e })
    }
    /// `None`: no linked process has this name; [`process`](Registry::process) may know it.
    pub fn linked_process(&self, name: &str) -> Option<MakeLinkedProcess> {
        self.linked.get(name).cloned()
    }
    pub fn quantiser(&self, name: &str) -> Result<MakeQuantiser, UnknownPart> {
        find(&self.quantisers, Kind::Quantiser, name)
    }
    pub fn modulator(&self, name: &str) -> Result<MakeModulator, UnknownPart> {
        find(&self.modulators, Kind::Modulator, name)
    }

    /// The names of one kind, sorted.
    pub fn names(&self, kind: Kind) -> Vec<String> {
        match kind {
            Kind::Filter => self.filters.keys().cloned().collect(),
            Kind::Process => {
                let mut all: Vec<String> = self.processes.keys().chain(self.linked.keys()).cloned().collect();
                all.sort();
                all
            }
            Kind::Quantiser => self.quantisers.keys().cloned().collect(),
            Kind::Modulator => self.modulators.keys().cloned().collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Halve;
    impl Process for Halve {
        fn process(&mut self, block: &mut [f64]) {
            block.iter_mut().for_each(|x| *x *= 0.5);
        }
        fn reset(&mut self) {}
    }

    fn with_halve() -> Registry {
        let mut r = Registry::new();
        r.add_process("halve", Arc::new(|s| Some((0..s.channels).map(|_| Box::new(Halve) as Box<dyn Process>).collect())));
        r
    }

    #[test]
    fn a_part_is_found_by_name_and_made_per_channel() {
        let mut parts = with_halve().process("halve").unwrap()(&Setup { rate_hz: 48_000, bits: 32, channels: 2 }).unwrap();
        assert_eq!(parts.len(), 2);
        let mut b = [1.0, -0.5];
        parts[1].process(&mut b);
        assert_eq!(b, [0.5, -0.25]);
    }

    #[test]
    fn a_linked_process_shares_the_list_with_the_others() {
        struct Swap;
        impl LinkedProcess for Swap {
            fn process(&mut self, channels: &mut [&mut [f64]]) {
                let [a, b] = channels else { return };
                a.swap_with_slice(b);
            }
            fn reset(&mut self) {}
        }
        let mut r = with_halve();
        r.add_linked_process("swap", Arc::new(|s| (s.channels == 2).then(|| Box::new(Swap) as Box<dyn LinkedProcess>)));
        r.describe(Kind::Process, "swap", About::new("Swap", "", Cost::Low));
        assert_eq!(r.names(Kind::Process), ["halve", "swap"]);
        assert!(r.linked_process("halve").is_none());
        assert_eq!(r.process("double").err().unwrap().known, ["halve", "swap"]);
        let (mut a, mut b) = ([1.0], [2.0]);
        r.linked_process("swap").unwrap()(&Setup { rate_hz: 48_000, bits: 32, channels: 2 }).unwrap().process(&mut [&mut a, &mut b]);
        assert_eq!((a, b), ([2.0], [1.0]));
    }

    #[test]
    fn an_unknown_name_says_what_there_is() {
        let e = with_halve().process("double").err().unwrap();
        assert_eq!(e.to_string(), "there is no process named \"double\"; this program has: halve");
        assert_eq!(Registry::new().modulator("x").err().unwrap().to_string(), "there is no modulator named \"x\"; this program has: none");
    }

    #[test]
    fn the_text_is_optional_and_belongs_to_one_kind() {
        let mut r = with_halve();
        assert!(r.about(Kind::Process, "halve").is_none());
        r.describe(Kind::Process, "halve", About::new("Half", "Quieter, for nothing.", Cost::Low).offers(|_, hz| hz <= 96_000));
        let a = r.about(Kind::Process, "halve").unwrap();
        let offers = a.offers.as_ref().unwrap();
        assert_eq!((a.title.as_str(), a.for_1x, a.recommended, offers(48_000, 48_000), offers(192_000, 192_000)), ("Half", true, false, true, false));
        assert!(r.about(Kind::Filter, "halve").is_none());
    }

    #[test]
    fn a_filter_is_recommended_for_one_list_or_both() {
        let about = || About::new("", "", Cost::Low);
        let lists = |a: About| [false, true].map(|hires| a.is_recommended(hires));
        assert_eq!([about(), about().recommended(), about().recommended_1x(), about().recommended_hires()].map(lists), [[false, false], [true, true], [true, false], [false, true]]);
    }

    #[test]
    #[should_panic(expected = "no filter named")]
    fn only_a_part_that_is_there_is_described() {
        with_halve().describe(Kind::Filter, "halve", About::new("", "", Cost::Low));
    }

    #[test]
    #[should_panic(expected = "two parts of the kind process")]
    fn a_name_is_taken_once() {
        let mut r = with_halve();
        r.add_process("halve", Arc::new(|_| None));
    }
}
