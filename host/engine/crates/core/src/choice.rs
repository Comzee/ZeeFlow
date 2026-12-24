// SPDX-License-Identifier: MIT
//! What a listener can choose for an output, and what is chosen.
//!
//! [`Parts`] is one output's DSP, looked up by name: the worker makes a chain from it. A new choice makes new `Parts`; the
//! chain that plays keeps the old ones. Nothing here designs a filter except [`Parts::plan`], which the worker calls: a long
//! one may take seconds, and the control side never waits.

use crate::chain::CHANNELS;
use crate::{DsdOutput, HIGHEST_RATE_HZ, NONE, OutputConfig};
use crate::speed::{DSD_STEP, Speeds, Stage};
use dsp_api::registry::{MakeDsdStep, MakeFilter, MakeModulator, MakeLinkedProcess, MakeProcess, MakeQuantiser, Offers, Setup};
use dsp_api::{About, Group, Kind, Registry, Resampler};
use engine_control::engine::{Cost, DspKind, DspOption, EngineError, Id};
use engine_loader::SUPPORTED_RATES;
use engine_sender::Format;

/// The format that never changes the rate.
const SOURCE: &str = "source";
/// The other formats: up to this rate, in the source's own family.
const FORMATS: [(&str, u32); 5] = [("pcm48", 48_000), ("pcm96", 96_000), ("pcm192", 192_000), ("pcm384", 384_000), ("pcm768", 768_000)];
/// And DSD: so many times 44.1 or 48 kHz.
const DSD: [(&str, u32); 5] = [("dsd64", 64), ("dsd128", 128), ("dsd256", 256), ("dsd512", 512), ("dsd1024", 1024)];
/// The filter before DSD must go up at least so many times, or the last step has no room between the music and its copies.
const DSD_LEAST_UP: u32 = 4;

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Choice {
    pub filter_1x: Id,
    pub filter_hires: Id,
    pub shaper: Id,
    /// [`NONE`] on an output without DSD.
    pub modulator: Id,
    pub format: Id,
}

impl Choice {
    /// The choice the config makes.
    pub fn of(o: &OutputConfig) -> Result<Choice, String> {
        let id = |name: &str| Id::new(name).ok_or_else(|| format!("\"{name}\" cannot be the name of a DSP part"));
        let format = match &o.format {
            Some(f) if FORMATS.iter().any(|x| x.0 == f && format_fits(x.1, o.max_rate_hz)) || DSD.iter().any(|x| x.0 == f && dsd_fits(o, x.1)) || f == SOURCE => f,
            Some(f) => return Err(format!("the format \"{f}\" is not one this output can have")),
            None => highest_pcm(o.max_rate_hz),
        };
        let modulator = o.dsd.as_ref().map_or(NONE, |d| &d.modulator);
        Ok(Choice { filter_1x: id(&o.filter)?, filter_hires: id(&o.filter_hires)?, shaper: id(&o.dither)?, modulator: id(modulator)?, format: id(format)? })
    }

    /// The part of it that music of this rate goes through.
    pub fn at(&self, source_hz: u32) -> (Id, Id, Id) {
        (if is_hires(source_hz) { self.filter_hires } else { self.filter_1x }, self.format, if self.dsd().is_some() { self.modulator } else { self.shaper })
    }

    /// 64 for DSD64.
    fn dsd(&self) -> Option<u32> {
        DSD.iter().find(|x| x.0 == self.format.as_str()).map(|x| x.1)
    }
    /// The highest rate the filter may go up to.
    fn up_to_hz(&self, max_hz: u32) -> u32 {
        if self.dsd().is_some() { HIGHEST_RATE_HZ } else { FORMATS.iter().find(|f| f.0 == self.format.as_str()).map_or(0, |f| f.1.min(max_hz)) }
    }

    pub fn list(&self, o: &OutputConfig) -> Vec<(DspKind, Id)> {
        let mut all = vec![(DspKind::Filter1x, self.filter_1x)];
        if has_hires(o.max_rate_hz) {
            all.push((DspKind::FilterHires, self.filter_hires));
        }
        all.push((DspKind::Shaper, self.shaper));
        if o.dsd.is_some() {
            all.push((DspKind::Modulator, self.modulator));
        }
        all.push((DspKind::Format, self.format));
        all
    }

    /// This choice with one kind changed. The id is looked up where it is used, by [`Parts::new`].
    fn set(&mut self, kind: DspKind, id: Id) {
        match kind {
            DspKind::Filter1x => self.filter_1x = id,
            DspKind::FilterHires => self.filter_hires = id,
            DspKind::Shaper => self.shaper = id,
            DspKind::Format => self.format = id,
            DspKind::Modulator => self.modulator = id,
        }
    }
}

fn is_hires(source_hz: u32) -> bool {
    source_hz > 48_000
}
fn has_hires(max_hz: u32) -> bool {
    max_hz >= 88_200
}
/// A format is of use unless the one below it already reaches everything the DAC takes.
fn format_fits(hz: u32, max_hz: u32) -> bool {
    hz / 2 < max_hz
}
fn highest_pcm(max_hz: u32) -> &'static str {
    FORMATS.iter().rev().find(|(_, hz)| format_fits(*hz, max_hz)).map_or(SOURCE, |f| f.0)
}
/// The DAC takes this DSD, in both rate families.
fn dsd_fits(o: &OutputConfig, n: u32) -> bool {
    let frame_hz = |d: &DsdOutput| d.wire.frame_rate(n * 48_000);
    o.dsd.as_ref().is_some_and(|d| n <= d.highest && frame_hz(d).is_some_and(|hz| d.wire != Format::Dop || hz <= o.max_rate_hz))
}
/// DSD of `n` in the family of the source.
fn dsd_hz(n: u32, source_hz: u32) -> u32 {
    n * if source_hz % 11_025 == 0 { 44_100 } else { 48_000 }
}
fn sources(max_hz: u32) -> impl Iterator<Item = u32> {
    SUPPORTED_RATES.into_iter().filter(move |r| *r <= max_hz)
}
/// Rates a filter is asked for, highest first: 16, 8, 4 or 2 times the source.
fn above(source_hz: u32, limit_hz: u32) -> impl Iterator<Item = u32> {
    [16, 8, 4, 2].into_iter().map(move |up| source_hz * up).filter(move |r| *r <= limit_hz.min(HIGHEST_RATE_HZ))
}

struct Filter {
    name: Id,
    make: MakeFilter,
    offers: Option<Offers>,
}

/// DSD, when the chosen format is that.
pub(crate) struct Dsd {
    n: u32,
    wire: Format,
    pub modulator: (Id, MakeModulator),
    pub step: MakeDsdStep,
}

/// How the finished music travels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Wire {
    pub format: Format,
    /// Frames a second; for DSD a frame holds 16 or 32 bits of each channel.
    pub frame_hz: u32,
    /// The rate for people: samples a second, in DSD bits a second.
    pub rate_hz: u32,
}

/// One output's DSP.
pub(crate) struct Parts {
    pub choice: Choice,
    /// For 44.1 and 48 kHz, and for higher rates. `None`: the source's rate goes out.
    filters: [Option<Filter>; 2],
    pub processes: Vec<(String, MakeProcess)>,
    /// Those that see both channels at once; they run behind the others.
    pub linked: Vec<(String, MakeLinkedProcess)>,
    /// `None`: round.
    pub dither: Option<(String, MakeQuantiser)>,
    /// `None`: PCM goes out.
    pub dsd: Option<Dsd>,
    pub bits: u32,
    /// The target takes a whole stream into its memory and plays it from there.
    pub preload: bool,
    /// The most the DAC takes.
    pub max_hz: u32,
    /// The most a filter may go up to.
    up_to_hz: u32,
}

impl Parts {
    /// Looks the names up, and checks that every rate of music this output takes gets through. `Err` is for people.
    pub fn new(registry: &Registry, o: &OutputConfig, choice: Choice) -> Result<Parts, String> {
        let filter = |name: Id, kind: DspKind| {
            if name.as_str() == NONE {
                return Ok(None);
            }
            let make = registry.filter(name.as_str()).map_err(|e| e.to_string())?;
            let about = registry.about(Kind::Filter, name.as_str());
            if about.is_some_and(|a| !is_for(a, kind)) {
                return Err(format!("the filter \"{name}\" is not made for music {} 48 kHz", if kind == DspKind::FilterHires { "above" } else { "up to" }));
            }
            Ok(Some(Filter { name, make, offers: about.and_then(|a| a.offers.clone()) }))
        };
        let hires = if has_hires(o.max_rate_hz) { filter(choice.filter_hires, DspKind::FilterHires)? } else { None };
        let parts = Parts {
            filters: [filter(choice.filter_1x, DspKind::Filter1x)?, hires],
            processes: o.processes.iter().filter(|n| registry.linked_process(n).is_none()).map(|n| Ok((n.clone(), registry.process(n).map_err(|e| e.to_string())?))).collect::<Result<_, String>>()?,
            linked: o.processes.iter().filter_map(|n| Some((n.clone(), registry.linked_process(n)?))).collect(),
            dither: match choice.shaper.as_str() {
                NONE => None,
                n => Some((n.into(), registry.quantiser(n).map_err(|e| e.to_string())?)),
            },
            dsd: match (choice.dsd(), &o.dsd) {
                (Some(n), Some(d)) => Some(Dsd {
                    n,
                    wire: d.wire,
                    modulator: (choice.modulator, registry.modulator(choice.modulator.as_str()).map_err(|e| e.to_string())?),
                    step: registry.dsd_step().ok_or("this program has no way up to DSD rates")?,
                }),
                _ => None,
            },
            bits: o.bits,
            preload: o.preload,
            max_hz: o.max_rate_hz,
            up_to_hz: choice.up_to_hz(o.max_rate_hz),
            choice,
        };
        for source_hz in sources(o.max_rate_hz) {
            let at = |e: String| match parts.filter(source_hz) {
                Some(_) => format!("music of {source_hz} Hz: {e}"),
                None => format!("no filter is chosen for music of {source_hz} Hz: {e}"),
            };
            crate::chain::Chain::check(&parts, source_hz, parts.rate_for(source_hz).map_err(at)?).map_err(at)?;
        }
        Ok(parts)
    }

    fn filter(&self, source_hz: u32) -> Option<&Filter> {
        self.filters[is_hires(source_hz) as usize].as_ref()
    }

    fn not_offered(f: &Filter, source_hz: u32) -> String {
        format!("the filter \"{}\" offers no rate for music of {source_hz} Hz here", f.name)
    }

    /// The way out for music of `source_hz` that comes out of the filter at `filter_hz`.
    pub fn wire(&self, source_hz: u32, filter_hz: u32) -> Result<Wire, String> {
        let Some(d) = &self.dsd else { return Ok(Wire { format: Format::PcmS32, frame_hz: filter_hz, rate_hz: filter_hz }) };
        if filter_hz < DSD_LEAST_UP * source_hz {
            return Err(format!("DSD needs a filter that goes up to {DSD_LEAST_UP} times the source or more"));
        }
        let rate_hz = dsd_hz(d.n, source_hz);
        let frame_hz = d.wire.frame_rate(rate_hz).ok_or_else(|| format!("DSD{} cannot be sent this way", d.n))?;
        Ok(Wire { format: d.wire, frame_hz, rate_hz })
    }

    /// The rate the filter goes up to for music of `source_hz`, as far as it can be known without a design: the highest it offers up to
    /// the format's rate; the source's own when there is no filter, or no room for one.
    fn rate_for(&self, source_hz: u32) -> Result<u32, String> {
        let Some(f) = self.filter(source_hz) else { return Ok(source_hz) };
        let mut wanted = above(source_hz, self.up_to_hz).peekable();
        if wanted.peek().is_none() {
            return Ok(source_hz);
        }
        wanted.find(|r| f.offers.as_ref().is_none_or(|o| o(source_hz, *r))).ok_or_else(|| Self::not_offered(f, source_hz))
    }

    /// That rate, and the filter for it, one per channel. This designs it.
    pub fn plan(&self, source_hz: u32) -> Result<(u32, Option<Vec<Box<dyn Resampler>>>), String> {
        if source_hz > self.max_hz {
            return Err(format!("{source_hz} Hz is above this output's limit of {} Hz", self.max_hz));
        }
        let Some(f) = self.filter(source_hz) else { return Ok((source_hz, None)) };
        let mut room = false;
        for rate in above(source_hz, self.up_to_hz) {
            room = true;
            if f.offers.as_ref().is_none_or(|o| o(source_hz, rate)) {
                if let Some(r) = (f.make)(source_hz, rate, CHANNELS).filter(|r| r.len() == CHANNELS) {
                    return Ok((rate, Some(r)));
                }
            }
        }
        if room { Err(Self::not_offered(f, source_hz)) } else { Ok((source_hz, None)) }
    }
}

fn is_for(a: &About, kind: DspKind) -> bool {
    if kind == DspKind::FilterHires { a.for_hires } else { a.for_1x }
}

/// What the DSP may take of a processor, measured by itself: more, and the music would stop now and then.
const MOST_LOAD: f32 = 0.95;

/// What was measured on this host, and how the DSP is spread over it.
pub(crate) struct Host<'a> {
    pub speeds: &'a Speeds,
    pub refuse_slow: bool,
    pub two_threads: bool,
}

impl Host<'_> {
    fn too_slow(&self, load: f32) -> Option<String> {
        (self.refuse_slow && load > MOST_LOAD).then(|| format!("this computer is too slow for it: measured here, a DSP thread would need {load:.1} processors"))
    }

    /// The share of a processor one DSP thread needs for a part.
    fn load(&self, stage: Stage, name: &str, rate_hz: u32) -> Option<f32> {
        Some(self.speeds.share(stage, name, rate_hz)? * if self.two_threads { 1.0 } else { CHANNELS as f32 })
    }

    /// The most one DSP thread needs for any music with these parts, as far as they were measured.
    fn load_of(&self, parts: &Parts) -> f32 {
        let of = |source_hz: u32| {
            let rate_hz = parts.rate_for(source_hz).ok()?;
            let wire = parts.wire(source_hz, rate_hz).ok()?;
            let filter = parts.filter(source_hz).filter(|_| rate_hz > source_hz);
            let mut all = vec![filter.and_then(|f| self.load(filter_stage(source_hz), f.name.as_str(), rate_hz))];
            all.extend(parts.processes.iter().map(|(n, _)| self.load(Stage::Process, n, rate_hz)));
            // One thread does these for both channels.
            all.extend(parts.linked.iter().map(|(n, _)| Some(self.speeds.share(Stage::Process, n, rate_hz)? * CHANNELS as f32)));
            match &parts.dsd {
                Some(d) => all.extend([self.load(Stage::DsdStep, DSD_STEP, wire.rate_hz), self.load(Stage::Modulator, d.modulator.0.as_str(), wire.rate_hz)]),
                None => all.push(parts.dither.as_ref().and_then(|(n, _)| self.load(Stage::Shaper, n, rate_hz))),
            }
            Some(all.into_iter().flatten().sum())
        };
        sources(parts.max_hz).filter_map(of).fold(0.0, f32::max)
    }
}

fn filter_stage(source_hz: u32) -> Stage {
    if is_hires(source_hz) { Stage::FilterHires } else { Stage::Filter1x }
}

/// The parts for `now` with the changes `choose`, all of them or none.
pub(crate) fn change(registry: &Registry, host: &Host, o: &OutputConfig, now: &Choice, choose: &[(DspKind, Id)]) -> Result<Parts, EngineError> {
    let mut choice = now.clone();
    let options = options(registry, host, o, now);
    for (kind, id) in choose {
        let known = options.iter().filter(|(k, _)| k == kind).flat_map(|(_, l)| l).find(|x| x.id == *id);
        if let Some(why) = &known.ok_or(EngineError::NoSuchOption(*kind))?.refused {
            return Err(EngineError::OptionRefused(why.clone()));
        }
        choice.set(*kind, *id);
    }
    let parts = Parts::new(registry, o, choice).map_err(EngineError::OptionRefused)?;
    match host.too_slow(host.load_of(&parts)) {
        Some(why) => Err(EngineError::OptionRefused(why)),
        None => Ok(parts),
    }
}

/// Everything there is to choose for an output: by group, in each the recommended ones first.
pub(crate) fn options(registry: &Registry, host: &Host, o: &OutputConfig, now: &Choice) -> Vec<(DspKind, Vec<DspOption>)> {
    let max_hz = o.max_rate_hz;
    // The highest rate the filter goes up to with the present format, where the volume and the shaper work too.
    let up_to = now.up_to_hz(max_hz);

    // `at`: which measurement tells its cost, and at which rate it would run with the present format.
    let entry_at = |name: &str, about: Option<&About>, rates_hz: Vec<u32>, refused: Option<String>, at: Option<(Stage, u32)>| {
        let here = at.and_then(|(stage, hz)| host.speeds.share(stage, name, hz));
        let author = at.and_then(|(_, hz)| Some(about?.ns_per_sample? * 1e-9 * hz as f32));
        let slow = at.and_then(|(stage, hz)| host.too_slow(host.load(stage, name, hz)?));
        Some(DspOption {
            id: Id::new(name)?,
            name: about.map_or(name, |a| &a.title).into(),
            summary: about.map_or("No description yet.", |a| &a.summary).into(),
            rates_hz,
            group: about.map_or(Group::Other, |a| a.group).title().into(),
            cost: match about.map(|a| a.cost) {
                Some(dsp_api::Cost::Low) => Cost::Low,
                Some(dsp_api::Cost::Medium) | None => Cost::Medium,
                Some(dsp_api::Cost::High) => Cost::High,
                Some(dsp_api::Cost::Extreme) => Cost::Extreme,
            },
            cpu_share: here.or(author).map(|s| s * CHANNELS as f32),
            cpu_share_here: here.is_some(),
            recommended: about.is_some_and(|a| a.recommended),
            refused: refused.or(slow),
        })
    };
    let entry = |name: &str, about: Option<&About>, rates_hz: Vec<u32>, refused: Option<String>| entry_at(name, about, rates_hz, refused, None);
    let none = |name: &str, summary: &str| {
        let about = About::new(name, summary, dsp_api::Cost::Low).group(Group::Off);
        entry(NONE, Some(&about), Vec::new(), None)
    };
    let sorted = |kind: Kind, mut list: Vec<DspOption>, last: Option<DspOption>| {
        list.sort_by_cached_key(|o| (registry.about(kind, o.id.as_str()).map_or(Group::Other, |a| a.group), !o.recommended, o.name.clone()));
        list.extend(last);
        list
    };

    let filters = |kind: DspKind| {
        let names = registry.names(Kind::Filter);
        let list = names.iter().filter_map(|n| {
            let about = registry.about(Kind::Filter, n);
            if about.is_some_and(|a| !is_for(a, kind)) {
                return None;
            }
            let mine = || sources(max_hz).filter(|s| is_hires(*s) == (kind == DspKind::FilterHires));
            let offers = about.and_then(|a| a.offers.as_ref());
            let runs_at = mine().filter_map(|s| above(s, up_to).find(|r| offers.is_none_or(|o| o(s, *r)))).max();
            let at = runs_at.map(|hz| (if kind == DspKind::FilterHires { Stage::FilterHires } else { Stage::Filter1x }, hz));
            let Some(offers) = offers else { return entry_at(n, about, Vec::new(), None, at) };
            let mut rates: Vec<u32> = mine().flat_map(|s| above(s, max_hz).filter(move |r| offers(s, *r))).collect();
            rates.sort();
            rates.dedup();
            // Where there is no room to go up, no filter is asked for anything.
            let refused = rates.is_empty() && mine().any(|s| above(s, max_hz).next().is_some());
            entry_at(n, about, rates, refused.then(|| format!("it offers no rate up to {max_hz} Hz, this output's limit")), at)
        });
        // The recommended one differs between the two lists.
        let marked = list.map(|mut o| {
            o.recommended = registry.about(Kind::Filter, o.id.as_str()).is_some_and(|a| a.is_recommended(kind == DspKind::FilterHires));
            o
        });
        sorted(Kind::Filter, marked.collect(), none("No filter", "The file's own rate goes out: nothing is added, and the DAC does the upsampling itself."))
    };

    let names = registry.names(Kind::Quantiser);
    let shapers = names.iter().filter_map(|n| {
        let (about, make) = (registry.about(Kind::Quantiser, n), registry.quantiser(n).ok()?);
        let works = |hz: u32| match about.and_then(|a| a.offers.as_ref()) {
            Some(offers) => offers(hz, hz),
            None => make(&Setup { rate_hz: hz, bits: o.bits, channels: CHANNELS }).is_some(),
        };
        let mut rates: Vec<u32> = sources(max_hz).flat_map(|s| above(s, max_hz).chain([s])).collect();
        rates.sort();
        rates.dedup();
        rates.retain(|r| works(*r));
        let refused = rates.is_empty().then(|| format!("it works at no rate up to {max_hz} Hz, this output's limit"));
        let at = rates.iter().filter(|r| sources(max_hz).any(|s| s == **r || above(s, up_to).any(|a| a == **r))).max().map(|hz| (Stage::Shaper, *hz));
        entry_at(n, about, rates, refused, at)
    });

    let formats = FORMATS.iter().rev().filter_map(|(name, hz)| {
        let fits = format_fits(*hz, max_hz);
        let mut about = About::new(&format!("PCM up to {} kHz", hz / 1000), "Upsamples to the highest rate up to this. A file above it goes out as it is.", dsp_api::Cost::Low).group(Group::Pcm);
        about.recommended = *name == highest_pcm(max_hz);
        let rates = [hz / 480 * 441, *hz].into_iter().filter(|r| *r <= max_hz && fits).collect();
        entry(name, Some(&about), rates, (!fits).then(|| format!("this output takes {max_hz} Hz at most")))
    });
    let as_it_is = About::new("As the file", "No upsampling: every file goes out at its own rate.", dsp_api::Cost::Low).group(Group::Pcm);

    let mut all = vec![(DspKind::Filter1x, filters(DspKind::Filter1x))];
    if has_hires(max_hz) {
        all.push((DspKind::FilterHires, filters(DspKind::FilterHires)));
    }
    all.push((DspKind::Shaper, sorted(Kind::Quantiser, shapers.collect(), none("Rounding only", "Nothing is added. Below full volume, very quiet music is slightly distorted."))));
    let mut formats: Vec<DspOption> = formats.chain(entry(SOURCE, Some(&as_it_is), sources(max_hz).collect(), None)).collect();

    if let Some(d) = &o.dsd {
        let names = registry.names(Kind::Modulator);
        let rates: Vec<u32> = DSD.iter().filter(|(_, n)| dsd_fits(o, *n)).flat_map(|(_, n)| [n * 44_100, n * 48_000]).collect();
        let top_hz = now.dsd().map_or(rates.last().copied().unwrap_or(0), |n| n * 48_000);
        let list = names.iter().filter_map(|n| {
            let (about, make) = (registry.about(Kind::Modulator, n), registry.modulator(n).ok()?);
            let works = |hz: &u32| match about.and_then(|a| a.offers.as_ref()) {
                Some(offers) => offers(*hz, *hz),
                None => make(&Setup { rate_hz: *hz, bits: 1, channels: CHANNELS }).is_some(),
            };
            let rates: Vec<u32> = rates.iter().copied().filter(works).collect();
            let refused = rates.is_empty().then(|| "it works at no DSD rate this output takes".to_string());
            entry_at(n, about, rates, refused, Some((Stage::Modulator, top_hz)))
        });
        all.push((DspKind::Modulator, sorted(Kind::Modulator, list.collect(), None)));

        formats.extend(DSD.iter().rev().filter_map(|(name, n)| {
            let fits = dsd_fits(o, *n);
            let how = if d.wire == Format::Dop { "inside PCM (DoP)" } else { "as it is (native)" };
            let cost = if *n > 256 { dsp_api::Cost::High } else { dsp_api::Cost::Medium };
            let about = About::new(&format!("DSD{n}"), &format!("One bit, very fast, sent {how}. The modulator takes the place of the dither. Costs much more than PCM."), cost).group(Group::Dsd);
            let rates = if fits { vec![n * 44_100, n * 48_000] } else { Vec::new() };
            entry(name, Some(&about), rates, (!fits).then(|| "this output's DAC does not take it".into()))
        }));
    }
    all.push((DspKind::Format, formats));
    all
}
