// SPDX-License-Identifier: MIT
//! What a listener can choose for an output, and what is chosen.
//!
//! [`Parts`] is one output's DSP, looked up by name: the worker makes a chain from it. A new choice makes new `Parts`; the
//! chain that plays keeps the old ones. Nothing here designs a filter except [`Parts::plan`], which the worker calls: a long
//! one may take seconds, and the control side never waits.

use crate::chain::{CHANNELS, Music};
use crate::{HIGHEST_RATE_HZ, NONE, OutputConfig};
use crate::speed::{DSD_STEP, Speeds, Stage, multiple};
use dsp_api::registry::{MakeDsdStep, MakeFilter, MakeModulator, MakeLinkedProcess, MakeProcess, MakeQuantiser, MakeVolumeStage, Offers, Setup};
use dsp_api::{About, Group, Kind, Process, Registry, Resampler, VolumeStage};
use dsp_dsd_to_dsd::{Width, convert, filters::NoiseFilter};
use dsp_from_dsd::{DsdToPcm, PRESETS, Preset};
use engine_control::engine::{Cost, DspKind, DspOption, EngineError, Id};
use engine_loader::SUPPORTED_RATES;
use engine_sender::Format;
use std::sync::Arc;

/// The format that never changes the rate.
const SOURCE: &str = "source";
/// The one that goes by the music: PCM at the highest rate, and DSD that comes inside FLAC as DSD.
const FOLLOW: &str = "follow";
/// The frame rates at which a FLAC file can carry DSD: that of DSD64.
pub(crate) const DOP_RATES: [u32; 2] = [176_400, 192_000];
/// The other formats: up to this rate, in the source's own family.
const FORMATS: [(&str, u32); 5] = [("pcm48", 48_000), ("pcm96", 96_000), ("pcm192", 192_000), ("pcm384", 384_000), ("pcm768", 768_000)];
/// And DSD: so many times 44.1 or 48 kHz.
const DSD: [(&str, u32); 5] = [("dsd64", 64), ("dsd128", 128), ("dsd256", 256), ("dsd512", 512), ("dsd1024", 1024)];
/// The filter before DSD must go up at least so many times, or the last step has no room between the music and its copies.
const DSD_LEAST_UP: u32 = 4;
/// The multiples of 44.1 or 48 kHz a filter is asked for.
const MULTIPLES: [u32; 5] = [16, 8, 4, 2, 1];
/// Music below this goes through the filter for 1x, all else through the one for higher rates.
// SOURCE: public | Signalyst, HQPlayer Desktop User Manual 6.3.0 (2026), section 4.6, p. 27: "source sampling rates below 50 kHz",
// https://signalyst.com/hqplayer-desktop/
const HIRES_FROM_HZ: u32 = 50_000;

/// Which of the rates that fit is sent.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Rule {
    Own,
    Either,
    /// Always the highest rate of this family, 44,100 or 48,000.
    All(u32),
}
// SOURCE: public | the three states of "Adaptive output rate", checked, grayed and unchecked: Signalyst, HQPlayer Desktop User Manual 6.3.0
// (2026), section 4.2, p. 15 and 16, and section 4.4, p. 18, https://signalyst.com/hqplayer-desktop/
// SOURCE: own | in its own family by multiples: docs/dsp/chain-changes.md "Which rate to send"; from any family by hertz
const RULES: [(&str, Rule, &str, &str); 4] = [
    ("own-family", Rule::Own, "Own family", "The highest rate in the file's own family, 44.1 or 48 kHz: a whole ratio and the least work. The other family only if your DAC lacks this one."),
    ("as-needed", Rule::Either, "As needed", "The highest rate your DAC takes and the filter reaches, whatever the file's family: 44.1 kHz can go to 768 kHz. The step into the other family takes more computing time than a whole ratio."),
    ("all-44k", Rule::All(44_100), "Always 44.1 kHz times", "One rate for all music, such as 705.6 kHz: the DAC never switches between tracks. Needs a filter for any ratio; music it cannot bring to that rate is refused."),
    ("all-48k", Rule::All(48_000), "Always 48 kHz times", "One rate for all music, such as 768 kHz: the DAC never switches between tracks. Needs a filter for any ratio; music it cannot bring to that rate is refused."),
];

/// The volume at which the music sounds as it should, if the listener has said: from there down bass and treble follow the volume.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Loudness(Option<f32>);

/// The volume set now, as an id to choose.
const HERE: &str = "here";
const FROM: &str = "from-";
/// The lowest volume an output can have.
const LOWEST_DB: f32 = -120.0;

impl Loudness {
    /// `here` needs the volume of the output, which only the one in use has.
    fn of(id: Id, volume_db: Option<f32>) -> Option<Loudness> {
        match id.as_str() {
            NONE => Some(Loudness(None)),
            HERE => volume_db.map(|v| Loudness(Some(v))),
            other => other.strip_prefix(FROM)?.parse::<f32>().ok().map(|down| -down).filter(|v| (LOWEST_DB..=0.0).contains(v)).map(|v| Loudness(Some(v))),
        }
    }
    fn id(self) -> Id {
        let name = self.0.map_or(NONE.into(), |v| format!("{FROM}{}", v.abs()));
        Id::new(&name).expect("letters, a number")
    }
    pub fn reference_db(self) -> Option<f64> {
        self.0.map(f64::from)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Choice {
    pub filter_1x: Id,
    pub filter_hires: Id,
    pub shaper: Id,
    /// [`NONE`] on an output without DSD.
    pub modulator: Id,
    pub format: Id,
    pub rate: Id,
    pub loudness: Loudness,
}

/// Dithers that a better part of another name has replaced. The old name goes on working in a config and in a saved choice: it means the new part,
/// and stands in no list. Only where the program has the new part.
const REPLACED: [(&str, &str); 2] = [("round", "rounding"), ("tpdf", "triangular")];

/// Parts that the program has only with a setting of their own, and what to say without it.
const NEEDS: [(&str, &str); 1] = [("ladder-measured", "\"ladder-measured\" needs the steps measured at this DAC, as [ladder] measured = [bits, left, right] in the host's settings: docs/dsp/ladder-steady.md")];

/// The option that `id` stands for today.
pub(crate) fn today(registry: &Registry, kind: DspKind, id: Id) -> Id {
    if kind == DspKind::Shaper { Id::new(dither_today(registry, id.as_str())).unwrap_or(id) } else { id }
}

/// The dither that `name` stands for today.
pub(crate) fn dither_today<'a>(registry: &Registry, name: &'a str) -> &'a str {
    REPLACED.iter().find(|x| x.0 == name && registry.has(Kind::Quantiser, x.1)).map_or(name, |x| x.1)
}

impl Choice {
    /// The choice the config makes.
    pub fn of(o: &OutputConfig) -> Result<Choice, String> {
        let id = |name: &str| Id::new(name).ok_or_else(|| format!("\"{name}\" cannot be the name of a DSP part"));
        let format = match &o.format {
            Some(f) if FORMATS.iter().any(|x| x.0 == f && format_fits(x.1, o.max_rate_hz)) || DSD.iter().any(|x| x.0 == f && dsd_fits(o, x.1)) || f == SOURCE || f == FOLLOW && can_follow(o) => f,
            Some(f) => return Err(format!("the format \"{f}\" is not one this output can have")),
            None => highest_pcm(o.max_rate_hz),
        };
        let modulator = o.dsd.as_ref().map_or(NONE, |d| &d.modulator);
        let rate = o.rate.as_deref().unwrap_or(RULES[0].0);
        if !RULES.iter().any(|r| r.0 == rate) {
            return Err(format!("the rate \"{rate}\" is not one of {}", RULES.map(|r| r.0).join(", ")));
        }
        Ok(Choice { filter_1x: id(&o.filter)?, filter_hires: id(&o.filter_hires)?, shaper: id(&o.dither)?, modulator: id(modulator)?, format: id(format)?, rate: id(rate)?, loudness: Loudness::default() })
    }

    fn filter(&self, source_hz: u32) -> Id {
        if is_hires(source_hz) { self.filter_hires } else { self.filter_1x }
    }
    fn rule(&self) -> Rule {
        RULES.iter().find(|r| r.0 == self.rate.as_str()).map_or(Rule::Own, |r| r.1)
    }

    /// 64 for DSD64.
    fn dsd(&self) -> Option<u32> {
        DSD.iter().find(|x| x.0 == self.format.as_str()).map(|x| x.1)
    }
    /// The rates the format allows the filter to make. For DSD they are on the way to the modulator, and the DAC never sees them.
    fn rates(&self, o: &OutputConfig) -> Vec<u32> {
        match self.dsd() {
            None if self.format.as_str() == FOLLOW => pcm_rates(o, HIGHEST_RATE_HZ).collect(),
            Some(_) => multiples().filter(|r| *r <= HIGHEST_RATE_HZ).collect(),
            None => pcm_rates(o, FORMATS.iter().find(|f| f.0 == self.format.as_str()).map_or(0, |f| f.1)).collect(),
        }
    }

    /// What the filter is asked for with music of `source_hz`, the best first. The music's own rate means: as it is.
    fn wanted(&self, o: &OutputConfig, source_hz: u32) -> Vec<u32> {
        if self.format.as_str() == SOURCE {
            return Vec::from_iter(takes(o, source_hz).then_some(source_hz));
        }
        let (own, rule) = (family(source_hz), self.rule());
        // Highest multiple first, and of two that are alike the one of `first`.
        let in_order = |first: u32| {
            let mut all = self.rates(o);
            all.sort_by_key(|r| (std::cmp::Reverse(multiple(*r)), family(*r) != first));
            all
        };
        if let Some(n) = self.dsd() {
            // The step to DSD can cross over, so that a filter for whole ratios will do. With one family for everything, the filter should: then
            // the rate in between stays the same too, and with it the stream.
            let first = if let Rule::All(_) = rule { family(self.dsd_hz(o, n, source_hz).unwrap_or(own)) } else { own };
            let mut all = in_order(first);
            all.sort_by_key(|r| family(*r) != first);
            all.retain(|r| *r >= DSD_LEAST_UP * source_hz && (family(*r) == own || family(*r) == first));
            return all;
        }
        let mut all = in_order(own);
        match rule {
            Rule::All(base) => {
                all.retain(|r| family(*r) == base);
                all.truncate(1);
                return all;
            }
            Rule::Either => {
                all.sort_by_key(|r| std::cmp::Reverse(*r));
                if takes(o, source_hz) && !all.contains(&source_hz) {
                    // Above the format's limit, but not the DAC's: a filter that cannot go down leaves it as it is.
                    all.push(source_hz);
                }
                return all;
            }
            Rule::Own if all.iter().any(|r| family(*r) == own) => all.retain(|r| family(*r) == own),
            _ => {}
        }
        if all.iter().any(|r| multiple(*r) > multiple(source_hz)) {
            all.retain(|r| multiple(*r) > multiple(source_hz));
        } else if all.contains(&source_hz) {
            all = vec![source_hz];
        } else if takes(o, source_hz) {
            // Above the format's limit, but not the DAC's: a filter that cannot go down leaves it as it is.
            all.push(source_hz);
        }
        all
    }

    /// The rate of DSD`n` for music of `source_hz`: in its own family, unless the rule or the DAC wants the other.
    fn dsd_hz(&self, o: &OutputConfig, n: u32, source_hz: u32) -> Option<u32> {
        let wish = if let Rule::All(base) = self.rule() { base } else { family(source_hz) };
        let families = dsd_families(o, n);
        families.iter().find(|base| **base == wish).or(families.first()).map(|base| n * base)
    }

    fn list(&self, o: &OutputConfig) -> Vec<(DspKind, Id)> {
        let mut all = vec![(DspKind::Filter1x, self.filter_1x), (DspKind::FilterHires, self.filter_hires), (DspKind::Shaper, self.shaper)];
        if o.dsd.is_some() {
            all.push((DspKind::Modulator, self.modulator));
        }
        all.push((DspKind::Rate, self.rate));
        all.push((DspKind::Format, self.format));
        all
    }

    /// This choice with one kind changed. The id is looked up where it is used, by [`Parts::new`].
    fn set(&mut self, kind: DspKind, id: Id, volume_db: Option<f32>) {
        match kind {
            DspKind::Filter1x => self.filter_1x = id,
            DspKind::FilterHires => self.filter_hires = id,
            DspKind::Shaper => self.shaper = id,
            DspKind::Format => self.format = id,
            DspKind::Modulator => self.modulator = id,
            DspKind::Rate => self.rate = id,
            DspKind::Loudness => self.loudness = Loudness::of(id, volume_db).unwrap_or(self.loudness),
        }
    }
}

fn is_hires(source_hz: u32) -> bool {
    source_hz >= HIRES_FROM_HZ
}
/// 44,100 or 48,000.
fn family(hz: u32) -> u32 {
    if hz % 11_025 == 0 { 44_100 } else { 48_000 }
}
/// Every rate a filter may be asked for, and a DAC may take.
pub(crate) fn multiples() -> impl Iterator<Item = u32> {
    MULTIPLES.into_iter().flat_map(|m| [m * 48_000, m * 44_100])
}
/// The DAC takes these frames.
fn takes(o: &OutputConfig, frame_hz: u32) -> bool {
    frame_hz <= o.max_rate_hz && (o.rates_hz.is_empty() || o.rates_hz.contains(&frame_hz))
}
fn pcm_rates(o: &OutputConfig, limit_hz: u32) -> impl Iterator<Item = u32> {
    multiples().filter(move |r| *r <= limit_hz && takes(o, *r))
}
/// A format is of use unless the one below it already reaches everything the DAC takes.
fn format_fits(hz: u32, max_hz: u32) -> bool {
    hz / 2 < max_hz
}
fn highest_pcm(max_hz: u32) -> &'static str {
    FORMATS.iter().rev().find(|(_, hz)| format_fits(*hz, max_hz)).map_or(SOURCE, |f| f.0)
}
/// The families in which the DAC takes DSD of this kind.
fn dsd_families(o: &OutputConfig, n: u32) -> Vec<u32> {
    let Some(d) = o.dsd.as_ref().filter(|d| n <= d.highest) else { return Vec::new() };
    let sent = |base: &u32| d.wire.frame_rate(n * base).is_some_and(|hz| d.wire != Format::Dop || takes(o, hz));
    [44_100, 48_000].into_iter().filter(|base| *base == 44_100 || d.both_families).filter(sent).collect()
}
fn dsd_fits(o: &OutputConfig, n: u32) -> bool {
    !dsd_families(o, n).is_empty()
}
fn can_follow(o: &OutputConfig) -> bool {
    o.dop_input && dsd_fits(o, 64)
}

struct Filter {
    name: Id,
    make: MakeFilter,
    offers: Option<Offers>,
}

/// DSD, when the chosen format is that or goes by the music.
pub(crate) struct Dsd {
    /// 64 for DSD64.
    n: u32,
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

/// A process where it has nothing to do.
struct Idle;

impl Process for Idle {
    fn process(&mut self, _: &mut [f64]) {}
    fn reset(&mut self) {}
}

/// The filters for DSD inside FLAC, to PCM and to another DSD rate.
struct FromDsd {
    pcm: &'static Preset,
    dsd: (&'static NoiseFilter, Width),
}

impl FromDsd {
    fn of(o: &OutputConfig) -> Result<FromDsd, String> {
        // One with no conversion stays at the DSD rate.
        let to_pcm = || PRESETS.iter().filter(|p| !p.conversion.is_empty());
        let none = |what: &str, name: &str, known: Vec<String>| format!("there is no filter from DSD to {what} named \"{name}\"; this program has: {}", known.join(", "));
        let pcm = to_pcm().find(|p| p.name == o.dsd_to_pcm).ok_or_else(|| none("PCM", &o.dsd_to_pcm, to_pcm().map(|p| p.name.into()).collect()))?;
        let dsd = dsp_dsd_to_dsd::options().find(|x| x.0 == o.dsd_to_dsd).ok_or_else(|| none("DSD", &o.dsd_to_dsd, dsp_dsd_to_dsd::options().map(|x| x.0).collect()))?;
        Ok(FromDsd { pcm, dsd: (dsd.1, dsd.2) })
    }
}

/// One output's DSP.
pub(crate) struct Parts {
    pub choice: Choice,
    pub output: OutputConfig,
    /// For 44.1 and 48 kHz, and for higher rates. `None`: the source's rate goes out.
    filters: [Option<Filter>; 2],
    pub processes: Vec<(String, MakeProcess)>,
    /// Those that see both channels at once; they run behind the others.
    pub linked: Vec<(String, MakeLinkedProcess)>,
    /// The same for the processes ahead of the filter, at the music's own rate.
    pub source_processes: Vec<(String, MakeProcess)>,
    pub source_linked: Vec<(String, MakeLinkedProcess)>,
    /// `None`: round.
    pub dither: Option<(String, MakeQuantiser)>,
    /// `None`: PCM goes out, whatever comes. Otherwise ask [`Parts::dsd_for`].
    dsd: Option<Dsd>,
    from_dsd: FromDsd,
    /// What the volume is made of when bass and treble follow it.
    volume_stage: Option<MakeVolumeStage>,
}

impl Parts {
    /// What is chosen, by kind. Loudness is one only in a program that has it.
    pub fn chosen(&self) -> Vec<(DspKind, Id)> {
        let mut all = self.choice.list(&self.output);
        all.extend(self.volume_stage.as_ref().map(|_| (DspKind::Loudness, self.choice.loudness.id())));
        all
    }

    /// One for each lane, or none: then the volume is the plain gain. Music that passes untouched has no volume.
    pub fn volume_stages(&self, rate_hz: u32, music: Music) -> Vec<Box<dyn VolumeStage>> {
        let make = self.volume_stage.as_ref().filter(|_| !self.is_direct(music));
        make.and_then(|m| m(&Setup { rate_hz, bits: self.output.bits, channels: CHANNELS })).filter(|s| s.len() == CHANNELS).unwrap_or_default()
    }

    /// Looks the names up, and checks that every rate of music this output takes gets through. `Err` is for people.
    pub fn new(registry: &Registry, o: &OutputConfig, mut choice: Choice) -> Result<Parts, String> {
        choice.shaper = today(registry, DspKind::Shaper, choice.shaper);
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
        let process = |n: &String| {
            let make = registry.process(n).map_err(|e| e.to_string())?;
            let idle = registry.about(Kind::Process, n).filter(|a| a.idle_elsewhere).and_then(|a| a.offers.clone());
            let Some(offers) = idle else { return Ok((n.clone(), make)) };
            let make: MakeProcess = Arc::new(move |s| if offers(s.rate_hz, s.rate_hz) { make(s) } else { Some((0..s.channels).map(|_| Box::new(Idle) as Box<dyn Process>).collect()) });
            Ok((n.clone(), make))
        };
        let single = |names: &[String]| names.iter().filter(|n| registry.linked_process(n).is_none()).map(process).collect::<Result<_, String>>();
        let linked = |names: &[String]| names.iter().filter_map(|n| Some((n.clone(), registry.linked_process(n)?))).collect();
        // The highest that the DAC takes and the modulator makes.
        let highest = || {
            let make = registry.modulator(choice.modulator.as_str()).ok()?;
            let made = |n: u32| choice.dsd_hz(o, n, DOP_RATES[0]).is_some_and(|hz| make(&Setup { rate_hz: hz, bits: 1, channels: CHANNELS }).is_some());
            DSD.iter().rev().map(|x| x.1).find(|n| made(*n)).or(Some(64))
        };
        if let Some(n) = o.processes.iter().find(|n| registry.about(Kind::Process, n).is_some_and(|a| a.source_only)) {
            return Err(format!("\"{n}\" has to see the samples of the file: it belongs into source_processes, not into processes"));
        }
        let n = if choice.format.as_str() == FOLLOW { highest() } else { choice.dsd() };
        let parts = Parts {
            output: o.clone(),
            filters: [filter(choice.filter_1x, DspKind::Filter1x)?, filter(choice.filter_hires, DspKind::FilterHires)?],
            processes: single(&o.processes)?,
            linked: linked(&o.processes),
            source_processes: single(&o.source_processes)?,
            source_linked: linked(&o.source_processes),
            dither: match choice.shaper.as_str() {
                NONE => None,
                n => Some((n.into(), registry.quantiser(n).map_err(|e| e.to_string())?)),
            },
            dsd: match n {
                Some(n) => Some(Dsd {
                    n,
                    modulator: (choice.modulator, registry.modulator(choice.modulator.as_str()).map_err(|e| e.to_string())?),
                    step: registry.dsd_step().ok_or("this program has no way up to DSD rates")?,
                }),
                None => None,
            },
            from_dsd: FromDsd::of(o)?,
            volume_stage: registry.volume_stage(),
            choice,
        };
        let some = SUPPORTED_RATES.into_iter().any(|hz| parts.rate_for(Music::pcm(hz)).is_ok());
        for source_hz in SUPPORTED_RATES {
            let at = |e: String| match parts.filter(source_hz) {
                Some(_) => format!("music of {source_hz} Hz: {e}"),
                None => format!("no filter is chosen for music of {source_hz} Hz: {e}"),
            };
            match parts.rate_for(Music::pcm(source_hz)) {
                Ok(rate_hz) => crate::chain::Chain::check(&parts, Music::pcm(source_hz), rate_hz).map_err(at)?,
                // Music the DAC does not take, or that cannot come to the one rate for all, is refused when it comes; the rest plays.
                Err(_) if !takes(o, source_hz) && (parts.rule_is_open() || parts.filter(source_hz).is_none()) => {}
                Err(_) if some && !parts.rule_is_open() => {}
                Err(e) => return Err(at(e)),
            }
        }
        if o.dop_input {
            // One of the two rates will do: the DAC may lack a family.
            let check = |hz: u32| parts.rate_for(Music { hz, dop: true }).and_then(|rate_hz| crate::chain::Chain::check(&parts, Music { hz, dop: true }, rate_hz));
            if let [Err(e), Err(_)] = DOP_RATES.map(check) {
                return Err(format!("DSD inside FLAC: {e}"));
            }
        }
        Ok(parts)
    }

    /// The way out as DSD, if this music takes it.
    pub fn dsd_for(&self, music: Music) -> Option<&Dsd> {
        self.dsd.as_ref().filter(|_| music.dop || self.choice.format.as_str() != FOLLOW)
    }
    /// It is DSD and stays that: no PCM filter, no step up to DSD.
    pub fn stays_dsd(&self, music: Music) -> bool {
        music.dop && self.dsd.is_some()
    }
    /// And its bits are not touched.
    pub fn is_direct(&self, music: Music) -> bool {
        self.stays_dsd(music) && self.output.dsd.as_ref().is_some_and(|d| d.direct)
    }
    /// The DSD rate this music goes out at.
    fn dsd_rate(&self, d: &Dsd, music: Music) -> Option<u32> {
        if self.is_direct(music) {
            return dsd_families(&self.output, 64).contains(&family(music.hz)).then_some(music.bit_hz());
        }
        self.choice.dsd_hz(&self.output, d.n, music.hz)
    }

    /// The rule leaves a choice of rates.
    fn rule_is_open(&self) -> bool {
        !matches!(self.choice.rule(), Rule::All(_))
    }

    fn filter(&self, source_hz: u32) -> Option<&Filter> {
        self.filters[is_hires(source_hz) as usize].as_ref()
    }

    /// The names of what is chosen, `none` where nothing is.
    pub fn filter_name(&self, source_hz: u32) -> &str {
        self.filter(source_hz).map_or(NONE, |f| f.name.as_str())
    }
    pub fn dither_name(&self) -> &str {
        self.dither.as_ref().map_or(NONE, |d| &d.0)
    }
    /// `None` in PCM, and where the bits are not touched.
    pub fn modulator(&self, music: Music) -> Option<Id> {
        self.dsd_for(music).filter(|_| !self.is_direct(music)).map(|d| d.modulator.0)
    }

    /// Whether this music sounds the same with both, but for the volume and what follows it: that needs no other chain.
    pub fn same_for(&self, other: &Parts, music: Music) -> bool {
        let filter = |p: &Parts| (!p.stays_dsd(music)).then(|| p.choice.filter(music.hz));
        let of = |p: &Parts| (filter(p), p.stream_for(music), if p.dsd_for(music).is_some() { None } else { Some(p.choice.shaper) });
        of(self) == of(other)
    }

    /// The rate behind the filter, the way out and the modulator: music for which these are the same can share a stream.
    pub fn stream_for(&self, music: Music) -> Option<(u32, Wire, Option<Id>)> {
        let rate_hz = self.rate_for(music).ok()?;
        Some((rate_hz, self.wire(music, rate_hz).ok()?, self.modulator(music)))
    }

    fn not_offered(&self, f: &Filter, source_hz: u32) -> String {
        let to = |r: &u32| format!("{r}");
        match &self.choice.wanted(&self.output, source_hz)[..] {
            [] => format!("this output has no rate for music of {source_hz} Hz"),
            wanted => format!("the filter \"{}\" cannot make {source_hz} Hz into {} Hz", f.name, wanted.iter().map(to).collect::<Vec<_>>().join(" or ")),
        }
    }

    /// The way out for music that comes out of the filter at `filter_hz`.
    pub fn wire(&self, music: Music, filter_hz: u32) -> Result<Wire, String> {
        let Some(d) = self.dsd_for(music) else {
            return Ok(Wire { format: Format::PcmS32, frame_hz: filter_hz, rate_hz: filter_hz });
        };
        if !music.dop && filter_hz < DSD_LEAST_UP * music.hz {
            return Err(format!("DSD needs a filter that goes up to {DSD_LEAST_UP} times the source or more"));
        }
        let sent = || {
            let (rate_hz, format) = (self.dsd_rate(d, music)?, self.output.dsd.as_ref()?.wire);
            Some(Wire { format, frame_hz: format.frame_rate(rate_hz)?, rate_hz })
        };
        sent().ok_or_else(|| format!("{} cannot be sent this way", self.choice.format))
    }

    /// The rate behind the filter for this music, as far as it can be known without a design: the best that the filter offers. For DSD that
    /// stays DSD, the rate of the bits.
    pub fn rate_for(&self, music: Music) -> Result<u32, String> {
        let source_hz = music.hz;
        if let Some(d) = self.dsd.as_ref().filter(|_| music.dop) {
            return self.dsd_rate(d, music).ok_or_else(|| format!("this output's DAC does not take DSD at {} Hz", music.bit_hz()));
        }
        let Some(f) = self.filter(source_hz) else {
            return if self.dsd_for(music).is_some() || takes(&self.output, source_hz) { Ok(source_hz) } else { Err(self.not_taken(source_hz)) };
        };
        self.choice.wanted(&self.output, source_hz).into_iter().find(|r| *r == source_hz || f.offers.as_ref().is_none_or(|o| o(source_hz, *r))).ok_or_else(|| self.not_offered(f, source_hz))
    }

    /// What makes PCM of DSD inside FLAC, at the rate of the file's frames.
    pub fn decoder(&self, music: Music) -> Result<DsdToPcm, String> {
        DsdToPcm::new(&self.from_dsd.pcm.settings(music.bit_hz())).ok_or_else(|| format!("there is no way from DSD at {} Hz to PCM", music.bit_hz()))
    }

    fn not_taken(&self, source_hz: u32) -> String {
        format!("this output's DAC does not take {source_hz} Hz, and no filter is chosen that could convert it")
    }

    /// That rate, and the filter for it, one per channel. This designs it. Music that has the right rate goes out as it is; where one rate is
    /// wanted for all music, it goes through the filter like the rest, if that can be.
    pub fn plan(&self, music: Music) -> Result<(u32, Option<Vec<Box<dyn Resampler>>>), String> {
        let source_hz = music.hz;
        if self.stays_dsd(music) {
            let rate_hz = self.rate_for(music)?;
            if self.is_direct(music) {
                return Ok((rate_hz, None));
            }
            let (filter, width) = self.from_dsd.dsd;
            let plan = convert::plan(filter, width, music.bit_hz(), rate_hz, None);
            let plan = plan.ok_or_else(|| format!("there is no way from DSD at {} Hz to {rate_hz} Hz", music.bit_hz()))?;
            return Ok((rate_hz, Some((0..CHANNELS).map(|_| Box::new(plan.channel()) as Box<dyn Resampler>).collect())));
        }
        let Some(f) = self.filter(source_hz) else { return self.rate_for(music).map(|hz| (hz, None)) };
        for rate in self.choice.wanted(&self.output, source_hz) {
            let as_it_is = rate == source_hz;
            if (!as_it_is || !self.rule_is_open()) && f.offers.as_ref().is_none_or(|o| o(source_hz, rate)) {
                if let Some(r) = (f.make)(source_hz, rate, CHANNELS).filter(|r| r.len() == CHANNELS) {
                    return Ok((rate, Some(r)));
                }
            }
            if as_it_is {
                return Ok((rate, None));
            }
        }
        Err(self.not_offered(f, source_hz))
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
        let of = |music: Music| {
            let source_hz = music.hz;
            let rate_hz = parts.rate_for(music).ok()?;
            let wire = parts.wire(music, rate_hz).ok()?;
            if parts.is_direct(music) {
                return Some(0.0);
            }
            let stays = parts.stays_dsd(music);
            let filter = parts.filter(source_hz).filter(|_| rate_hz != source_hz && !stays);
            let mut all = vec![filter.and_then(|f| self.load(filter_stage(source_hz, rate_hz), f.name.as_str(), rate_hz))];
            all.extend(parts.processes.iter().map(|(n, _)| self.load(Stage::Process, n, rate_hz)));
            all.extend(parts.source_processes.iter().map(|(n, _)| self.load(Stage::Process, n, source_hz)));
            // One thread does these for both channels.
            all.extend(parts.linked.iter().map(|(n, _)| Some(self.speeds.share(Stage::Process, n, rate_hz)? * CHANNELS as f32)));
            all.extend(parts.source_linked.iter().map(|(n, _)| Some(self.speeds.share(Stage::Process, n, source_hz)? * CHANNELS as f32)));
            match parts.dsd_for(music) {
                Some(d) => all.extend([self.load(Stage::DsdStep, DSD_STEP, wire.rate_hz).filter(|_| !stays), self.load(Stage::Modulator, d.modulator.0.as_str(), wire.rate_hz)]),
                None => all.push(parts.dither.as_ref().and_then(|(n, _)| self.load(Stage::Shaper, n, rate_hz))),
            }
            Some(all.into_iter().flatten().sum())
        };
        let dsd = DOP_RATES.into_iter().filter(|_| parts.output.dop_input).map(|hz| Music { hz, dop: true });
        SUPPORTED_RATES.into_iter().map(Music::pcm).chain(dsd).filter_map(of).fold(0.0, f32::max)
    }
}

fn filter_stage(source_hz: u32, rate_hz: u32) -> Stage {
    match (rate_hz % source_hz == 0, is_hires(source_hz)) {
        (false, _) => Stage::FilterOther,
        (_, true) => Stage::FilterHires,
        _ => Stage::Filter1x,
    }
}

/// The parts for `now` with the changes `choose`, all of them or none. `volume_db`: of this output, if it is the one in use.
pub(crate) fn change(registry: &Registry, host: &Host, o: &OutputConfig, now: &Choice, volume_db: Option<f32>, choose: &[(DspKind, Id)]) -> Result<Parts, EngineError> {
    let mut choice = now.clone();
    let options = options(registry, host, o, now, volume_db);
    for (kind, id) in choose {
        // Any volume can be the one that is right, so not each has its line in the list.
        if *kind == DspKind::Loudness && registry.volume_stage().is_some() && id.as_str() != HERE && Loudness::of(*id, volume_db).is_some() {
            choice.set(*kind, *id, volume_db);
            continue;
        }
        let id = &today(registry, *kind, *id);
        let known = options.iter().filter(|(k, _)| k == kind).flat_map(|(_, l)| l).find(|x| x.id == *id);
        let missing = || NEEDS.iter().find(|n| n.0 == id.as_str()).map_or(EngineError::NoSuchOption(*kind), |n| EngineError::OptionRefused(n.1.into()));
        if let Some(why) = &known.ok_or_else(missing)?.refused {
            return Err(EngineError::OptionRefused(why.clone()));
        }
        choice.set(*kind, *id, volume_db);
    }
    let parts = Parts::new(registry, o, choice).map_err(EngineError::OptionRefused)?;
    match host.too_slow(host.load_of(&parts)) {
        Some(why) => Err(EngineError::OptionRefused(why)),
        None => Ok(parts),
    }
}

/// Everything there is to choose for an output: by group, in each the recommended ones first.
pub(crate) fn options(registry: &Registry, host: &Host, o: &OutputConfig, now: &Choice, volume_db: Option<f32>) -> Vec<(DspKind, Vec<DspOption>)> {
    let max_hz = o.max_rate_hz;
    let sources = || SUPPORTED_RATES.into_iter();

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
            let mine = || sources().filter(|s| is_hires(*s) == (kind == DspKind::FilterHires));
            let offers = about.and_then(|a| a.offers.as_ref());
            // With the present format and rule.
            let asked = |s: u32| now.wanted(o, s).into_iter().filter(move |r| *r != s);
            let runs_at = mine().filter_map(|s| asked(s).find(|r| offers.is_none_or(|o| o(s, *r))).map(|r| (r, filter_stage(s, r)))).max();
            let at = runs_at.map(|(hz, stage)| (stage, hz));
            let Some(offers) = offers else { return entry_at(n, about, Vec::new(), None, at) };
            // With any format: up in the music's own family, and whatever else the present choice asks for.
            let any = |s: u32| pcm_rates(o, max_hz).filter(move |r| *r > s && family(*r) == family(s)).chain(asked(s));
            let mut rates: Vec<u32> = mine().flat_map(|s| any(s).filter(move |r| offers(s, *r))).collect();
            rates.sort();
            rates.dedup();
            // Where there is no other rate, no filter is asked for anything.
            let refused = rates.is_empty() && mine().any(|s| takes(o, s) && any(s).next().is_some());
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
    let shapers = names.iter().filter(|n| dither_today(registry, n) == *n).filter_map(|n| {
        let (about, make) = (registry.about(Kind::Quantiser, n), registry.quantiser(n).ok()?);
        let works = |hz: u32| match about.and_then(|a| a.offers.as_ref()) {
            Some(offers) => offers(hz, hz),
            None => make(&Setup { rate_hz: hz, bits: o.bits, channels: CHANNELS }).is_some(),
        };
        let mut rates: Vec<u32> = pcm_rates(o, max_hz).filter(|r| works(*r)).collect();
        rates.sort();
        let refused = rates.is_empty().then(|| format!("it works at no rate up to {max_hz} Hz, this output's limit"));
        let at = rates.iter().filter(|r| sources().any(|s| s == **r || now.dsd().is_some() || now.wanted(o, s).contains(r))).max().map(|hz| (Stage::Shaper, *hz));
        entry_at(n, about, rates, refused, at)
    });

    let formats = FORMATS.iter().rev().filter_map(|(name, hz)| {
        let fits = format_fits(*hz, max_hz);
        let mut about = About::new(&format!("PCM up to {} kHz", hz / 1000), "Upsamples to the highest rate up to this. A file above it is brought down to it, if the filter can do that.", dsp_api::Cost::Low).group(Group::Pcm);
        about.recommended = *name == highest_pcm(max_hz);
        let rates = [hz / 480 * 441, *hz].into_iter().filter(|r| takes(o, *r) && fits).collect();
        entry(name, Some(&about), rates, (!fits).then(|| format!("this output takes {max_hz} Hz at most")))
    });
    let dsd_way = if o.dsd.as_ref().is_some_and(|d| d.direct) { "bit for bit" } else { "through the modulator" };
    let by_kind = format!("PCM goes out as PCM, at the highest rate. DSD inside a FLAC file goes out as DSD, {dsd_way}.");
    let by_kind = About::new("As the file's kind", &by_kind, dsp_api::Cost::Medium).group(Group::Pcm);
    let as_it_is = About::new("As the file", "No upsampling: every file goes out at its own rate.", dsp_api::Cost::Low).group(Group::Pcm);

    let mut all = vec![(DspKind::Filter1x, filters(DspKind::Filter1x)), (DspKind::FilterHires, filters(DspKind::FilterHires))];
    all.push((DspKind::Shaper, sorted(Kind::Quantiser, shapers.collect(), none("Rounding only", "Nothing is added. Below full volume, very quiet music is slightly distorted."))));
    let mut formats: Vec<DspOption> = formats.chain(entry(SOURCE, Some(&as_it_is), sources().filter(|s| takes(o, *s)).collect(), None)).collect();
    if can_follow(o) {
        let mut rates: Vec<u32> = pcm_rates(o, max_hz).collect();
        rates.sort();
        formats.extend(entry(FOLLOW, Some(&by_kind), rates, None));
    }

    if let Some(d) = &o.dsd {
        let names = registry.names(Kind::Modulator);
        let rates: Vec<u32> = DSD.iter().flat_map(|(_, n)| dsd_families(o, *n).into_iter().map(move |base| n * base)).collect();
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
            let rates: Vec<u32> = dsd_families(o, *n).into_iter().map(|base| n * base).collect();
            let how = if d.wire == Format::Dop { "inside PCM (DoP)" } else { "as it is (native)" };
            let cost = if *n > 256 { dsp_api::Cost::High } else { dsp_api::Cost::Medium };
            let about = About::new(&format!("DSD{n}"), &format!("One bit, very fast, sent {how}. The modulator takes the place of the dither. Costs much more than PCM."), cost).group(Group::Dsd);
            let refused = rates.is_empty().then(|| "this output's DAC does not take it".into());
            entry(name, Some(&about), rates, refused)
        }));
    }
    let rules = RULES.into_iter().filter_map(|(id, rule, title, summary)| {
        let mut about = About::new(title, summary, dsp_api::Cost::Low);
        about.recommended = rule == Rule::Own;
        let missing = matches!(rule, Rule::All(base) if !pcm_rates(o, max_hz).any(|r| family(r) == base));
        entry(id, Some(&about), Vec::new(), missing.then(|| "this output's DAC takes no such rate".into()))
    });
    all.push((DspKind::Rate, rules.collect()));
    all.push((DspKind::Format, formats));
    if registry.volume_stage().is_some() {
        let mut list = Vec::from_iter(none("Off", "The volume changes the level and nothing else. Turned down far, music sounds thin."));
        let right = About::new(
            "This volume is right",
            "Turn the music up until it sounds as loud as it should, then choose this. Turned down from there, it keeps its bass and treble. The price: peaks are higher than the volume suggests (turned down by 40 dB, a deep bass tone of 30 Hz by 17 dB), but never over the highest volume allowed.",
            dsp_api::Cost::Low,
        );
        list.extend(entry(HERE, Some(&right), Vec::new(), volume_db.is_none().then(|| "only for the output in use: its volume is what counts".into())));
        if let Some(v) = now.loudness.0 {
            let since = About::new(&format!("Right at {v} dB"), "Below this volume, bass and treble are kept. Peaks are higher than the volume suggests, but never over the highest volume allowed.", dsp_api::Cost::Low);
            list.extend(entry(now.loudness.id().as_str(), Some(&since), Vec::new(), None));
        }
        all.push((DspKind::Loudness, list));
    }
    all
}
