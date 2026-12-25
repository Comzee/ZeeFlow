// SPDX-License-Identifier: MIT
//! What each DSP part costs on this computer.
//!
//! A part is run by itself, one channel on one processor, on some music-like noise, and the time is divided by the samples it made. Three
//! such runs are made and the fastest counts: whatever else the computer does can only make a run slower. Rates are kept as a
//! multiple of 44.1 or 48 kHz, 16 for 705.6 and 768 kHz, because the cost for a sample is the same in both.

use crate::chain::CHANNELS;
use crate::choice::dither_today;
use dsp_api::{Kind, Registry, Setup};
use std::collections::BTreeMap;
use std::hint::black_box;
use std::time::Duration;

/// Something that can be measured. The order is that of the table.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Stage {
    /// From 44.1 kHz.
    Filter1x,
    /// From 88.2 kHz.
    FilterHires,
    /// From 48 to 705.6 kHz: into the other family every sample costs about the same at any rate, and more than one of a whole ratio.
    // SOURCE: own | docs/dsp/resampling.md, the figures for whole and broken ratios
    FilterOther,
    Process,
    Shaper,
    /// From 705.6 kHz to the DSD rate.
    DsdStep,
    Modulator,
}

impl Stage {
    const ALL: [Stage; 7] = [Stage::Filter1x, Stage::FilterHires, Stage::FilterOther, Stage::Process, Stage::Shaper, Stage::DsdStep, Stage::Modulator];
    pub fn name(self) -> &'static str {
        match self {
            Stage::Filter1x => "filter_1x",
            Stage::FilterHires => "filter_hires",
            Stage::FilterOther => "filter_other_family",
            Stage::Process => "process",
            Stage::Shaper => "shaper",
            Stage::DsdStep => "dsd_step",
            Stage::Modulator => "modulator",
        }
    }
    /// The multiples it is measured at.
    pub fn rates(self) -> &'static [u32] {
        match self {
            Stage::Filter1x => &[2, 4, 8, 16],
            Stage::FilterHires => &[4, 8, 16],
            Stage::FilterOther => &[16],
            Stage::Process | Stage::Shaper => &[1, 2, 4, 8, 16],
            Stage::DsdStep | Stage::Modulator => &[64, 128, 256, 512, 1024],
        }
    }
}

/// The step to DSD has no name in the registry.
pub const DSD_STEP: &str = "step";
/// A run ends after so many blocks or so much time, whichever is first.
const RUN_BLOCKS: usize = 25;
const RUN_TIME: Duration = Duration::from_millis(15);
const BLOCKS_PER_S: u32 = 25;
/// A part that has made nothing of 200 s of music never will. (The longest filter wants two minutes ahead.)
const MOST_BLOCKS: usize = 200 * BLOCKS_PER_S as usize;

/// The processor time the calling thread has used, so that other programs on the computer do not count.
pub type Clock = fn() -> Duration;

/// One measurement to make.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Job {
    pub stage: Stage,
    pub name: String,
    /// The output rate as a multiple of 44.1 or 48 kHz.
    pub rate: u32,
}

/// The multiple of 44.1 or 48 kHz a rate is.
pub(crate) fn multiple(rate_hz: u32) -> u32 {
    if rate_hz % 11_025 == 0 { rate_hz / 44_100 } else { rate_hz / 48_000 }
}

/// Everything in the registry at every rate it can be asked for.
pub fn jobs(registry: &Registry) -> Vec<Job> {
    let mut all = Vec::new();
    for stage in Stage::ALL {
        let (kind, class): (_, fn(&dsp_api::About) -> bool) = match stage {
            Stage::Filter1x => (Kind::Filter, |a| a.for_1x),
            Stage::FilterHires => (Kind::Filter, |a| a.for_hires),
            Stage::FilterOther => (Kind::Filter, |_| true),
            Stage::Process => (Kind::Process, |_| true),
            Stage::Shaper => (Kind::Quantiser, |_| true),
            Stage::Modulator => (Kind::Modulator, |_| true),
            Stage::DsdStep => {
                all.extend(stage.rates().iter().map(|rate| Job { stage, name: DSD_STEP.into(), rate: *rate }));
                continue;
            }
        };
        for name in registry.names(kind).into_iter().filter(|n| registry.about(kind, n).is_none_or(class) && (stage != Stage::Shaper || dither_today(registry, n) == n)) {
            all.extend(stage.rates().iter().map(|rate| Job { stage, name: name.clone(), rate: *rate }));
        }
    }
    all
}

/// `part` works on 40 ms of music a call and returns the samples it made. Nanoseconds for each.
///
/// Long filters make their samples in lumps, seconds apart. So the time runs from just after one lump to just after another.
fn time(clock: Clock, mut part: impl FnMut() -> usize) -> Option<f32> {
    let mut to_next = || (1..=MOST_BLOCKS).find_map(|n| Some((n, part())).filter(|(_, made)| *made > 0));
    // The first may be a part of a lump, and finds cold caches.
    to_next()?;
    to_next()?;
    let mut best = f32::INFINITY;
    for _ in 0..3 {
        let (began, mut blocks, mut made) = (clock(), 0, 0);
        while blocks < RUN_BLOCKS && clock() - began < RUN_TIME {
            let (n, samples) = to_next()?;
            blocks += n;
            made += samples;
        }
        best = best.min((clock() - began).as_nanos() as f32 / made as f32);
    }
    Some(best)
}

/// Nanoseconds per output sample and channel; `None` when the part does not work at that rate. Takes about 50 ms, and what
/// the design of the filter takes.
pub fn measure(registry: &Registry, job: &Job, clock: Clock) -> Option<f32> {
    let rate_hz = job.rate * 44_100;
    let setup = Setup { rate_hz, bits: 24, channels: 1 };
    // Noise at -12 dB, the same each time.
    let input = |hz: u32| -> Vec<f64> {
        let mut x = 1u64;
        (0..(hz / BLOCKS_PER_S) as usize / 32 * 32)
            .map(|_| {
                x = x.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                (x >> 32) as f64 / 4_294_967_296.0 * 0.5 - 0.25
            })
            .collect()
    };
    match job.stage {
        Stage::Filter1x | Stage::FilterHires | Stage::FilterOther | Stage::DsdStep => {
            let (from_hz, made) = match job.stage {
                Stage::DsdStep => (705_600, registry.dsd_step()?(44_100, 705_600, rate_hz, 1)),
                stage => {
                    let from_hz = match stage {
                        Stage::Filter1x => 44_100,
                        Stage::FilterHires => 88_200,
                        _ => 48_000,
                    };
                    let offers = registry.about(Kind::Filter, &job.name).and_then(|a| a.offers.as_ref());
                    if offers.is_some_and(|o| !o(from_hz, rate_hz)) {
                        return None;
                    }
                    (from_hz, registry.filter(&job.name).ok()?(from_hz, rate_hz, 1))
                }
            };
            let (mut part, x, mut out) = (made?.pop()?, input(from_hz), Vec::new());
            time(clock, || {
                out.clear();
                part.process(&x, &mut out);
                black_box(&out).len()
            })
        }
        Stage::Process if registry.linked_process(&job.name).is_some() => {
            let (mut part, x) = (registry.linked_process(&job.name)?(&Setup { channels: CHANNELS, ..setup })?, input(rate_hz));
            let mut blocks = [x.clone(), x.clone()];
            time(clock, || {
                blocks.iter_mut().for_each(|b| b.copy_from_slice(&x));
                part.process(&mut blocks.each_mut().map(|b| &mut b[..]));
                black_box(&blocks).len() * x.len()
            })
        }
        Stage::Process => {
            let (mut part, x) = (registry.process(&job.name).ok()?(&setup)?.pop()?, input(rate_hz));
            let mut block = x.clone();
            time(clock, || {
                block.copy_from_slice(&x);
                part.process(&mut block);
                black_box(&block).len()
            })
        }
        Stage::Shaper => {
            let (mut part, x) = (registry.quantiser(&job.name).ok()?(&setup)?.pop()?, input(rate_hz));
            let mut out = vec![0; x.len()];
            time(clock, || {
                part.process(&x, &mut out);
                black_box(&out).len()
            })
        }
        Stage::Modulator => {
            let (mut part, x) = (registry.modulator(&job.name).ok()?(&Setup { bits: 1, ..setup })?.pop()?, input(rate_hz));
            let mut out = vec![0; x.len() / 8];
            time(clock, || {
                part.process(&x, &mut out);
                black_box(&out).len() * 8
            })
        }
    }
}

/// What was measured on this computer.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Speeds(BTreeMap<Job, Option<f32>>);

impl Speeds {
    /// `None` as a result means: does not work there.
    pub fn insert(&mut self, job: Job, ns: Option<f32>) {
        self.0.insert(job, ns);
    }
    pub fn has(&self, job: &Job) -> bool {
        self.0.contains_key(job)
    }
    /// Nanoseconds per output sample and channel.
    pub fn ns(&self, stage: Stage, name: &str, rate: u32) -> Option<f32> {
        *self.0.get(&Job { stage, name: name.into(), rate })?
    }
    /// The share of one processor that one channel takes at this rate.
    pub(crate) fn share(&self, stage: Stage, name: &str, rate_hz: u32) -> Option<f32> {
        let rate = if stage == Stage::FilterOther { 16 } else { multiple(rate_hz) };
        Some(self.ns(stage, name, rate)? * 1e-9 * rate_hz as f32)
    }

    /// One line for each result: stage, name, rate, nanoseconds or `-`.
    pub fn to_text(&self) -> String {
        let line = |(j, ns): (&Job, &Option<f32>)| format!("{} {} {} {}\n", j.stage.name(), j.name, j.rate, ns.map_or("-".into(), |n| format!("{n:.2}")));
        self.0.iter().map(line).collect()
    }
    /// Lines it cannot read are left out: they are measured again.
    pub fn from_text(text: &str) -> Speeds {
        let line = |l: &str| {
            let [stage, name, rate, ns] = l.split(' ').collect::<Vec<_>>()[..] else { return None };
            let stage = Stage::ALL.into_iter().find(|s| s.name() == stage)?;
            let ns = if ns == "-" { None } else { Some(ns.parse::<f32>().ok().filter(|n| n.is_finite() && *n > 0.0)?) };
            Some((Job { stage, name: name.into(), rate: rate.parse().ok()? }, ns))
        };
        Speeds(text.lines().filter_map(line).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lumps_do_not_bend_the_figure() {
        // A call takes 1 us; every 30th, after a small one at the start, brings 3000 samples: 10 ns each.
        thread_local!(static CALLS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) });
        let clock = || Duration::from_micros(CALLS.get() as u64);
        let part = || {
            CALLS.set(CALLS.get() + 1);
            match CALLS.get() {
                7 => 3,
                n if n % 30 == 0 => 3000,
                _ => 0,
            }
        };
        assert!((time(clock, part).unwrap() - 10.0).abs() < 1e-3);
        assert_eq!(time(clock, || 0), None);
    }

    #[test]
    fn every_part_is_measured_and_the_text_keeps_it() {
        let mut r = Registry::new();
        dsp_basic::register(&mut r);
        let mut s = Speeds::default();
        // Wall time will do here.
        static BEGAN: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
        let clock = || BEGAN.get_or_init(std::time::Instant::now).elapsed();
        for job in jobs(&r) {
            let ns = measure(&r, &job, clock);
            s.insert(job, ns);
        }
        assert_eq!(s.ns(Stage::Shaper, "shaped", 2), None, "not offered there");
        assert!(s.has(&Job { stage: Stage::FilterOther, name: "kaiser".into(), rate: 16 }) && s.ns(Stage::FilterOther, "kaiser", 16).is_none(), "whole ratios only");
        for (stage, name, rate) in [(Stage::Filter1x, "kaiser", 16), (Stage::FilterHires, "kaiser", 4), (Stage::Process, "limiter", 8), (Stage::Shaper, "tpdf", 1), (Stage::DsdStep, DSD_STEP, 256), (Stage::Modulator, "simple-2", 64)] {
            let ns = s.ns(stage, name, rate).unwrap();
            assert!(ns > 0.05 && ns < 10_000.0, "{stage:?} {name}: {ns} ns");
        }
        let again = Speeds::from_text(&(s.to_text() + "rubbish\nshaper x 1 NaN\n"));
        assert_eq!((again.0.len(), again.to_text()), (s.0.len(), s.to_text()));
        assert_eq!((multiple(705_600), multiple(768_000), multiple(12_288_000), multiple(96_000)), (16, 16, 256, 2));
    }
}
