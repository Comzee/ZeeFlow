// SPDX-License-Identifier: MIT
//! DSD64 to DSD1024 into PCM. What to choose and why: `docs/dsp/from-dsd.md`.
//!
//! ```text
//! packed bits -> table, one sample per byte -> conversion x noise filter, drops every other sample -> [other rate] -> PCM
//! packed bits -> one sample per bit --------> noise filter ------------------------------------------> [other rate] -> PCM
//! ```
//! The second line is "no conversion": it can stay at the DSD rate. Which filters run is a choice of rows from the tables in
//! [`recipes`]. The filters' delay is taken off: output sample `m` belongs to bit `m * DSD rate / output rate`.
//!
//! ```
//! use dsp_api::Resampler;
//! use dsp_from_dsd::{DsdToPcm, Settings};
//! let mut left = DsdToPcm::new(&Settings::recommended(2_822_400)).unwrap(); // 176.4 kHz; clone it for the right channel
//! let mut pcm = Vec::new();
//! left.process(&[0x69; 4096], &mut pcm); // the DSD pattern for silence, first bit in the highest place
//! left.flush(&mut pcm);
//! assert_eq!(pcm.len(), 2048);
//! ```
#![forbid(unsafe_code)]

pub mod bits;
pub mod design;
pub mod dop;
pub mod files;
pub mod recipes;

use bits::{ByteStage, CHUNK, DELAY};
use design::Window;
use dsp_api::{Fir, Phase, Resampler};
use dsp_convolver::{Channel, Options, Plan};
use recipes::{Recipe, conversion, noise_filter};
use std::sync::Arc;

/// What to build.
#[derive(Clone, Copy, Debug)]
pub struct Settings {
    pub dsd_hz: u32,
    /// `None`: 1/16 of the DSD rate, or the DSD rate itself without a conversion.
    pub output_hz: Option<u32>,
    /// `None`: no conversion, the noise filter runs at the DSD rate.
    pub conversion: Option<Recipe>,
    /// `None`: nothing but the conversion itself holds the noise back.
    pub noise: Option<Recipe>,
    /// Double the level, so that 50 % modulation (0 dB on an SACD) becomes digital full scale. SACD peaks may then reach
    /// +3.1 dBFS: turn the volume down after the converter, or limit.
    pub gain_6db: bool,
}

impl Settings {
    /// The pair for everything, to 1/16 of the DSD rate.
    pub fn recommended(dsd_hz: u32) -> Settings {
        Settings { dsd_hz, output_hz: None, conversion: conversion("gentle-lin"), noise: noise_filter("matched"), gain_6db: false }
    }
}

/// DSD in, PCM out, one channel. Make one and clone it for the other channels: clones share the tables.
///
/// Takes packed bytes with [`process`](DsdToPcm::process), or, as a [`Resampler`], one sample of +1 or -1 for every bit. Such
/// samples may also be scaled or have gaps of zeros.
pub struct DsdToPcm {
    plan: Arc<Plan>,
    channel: Channel,
    /// None: every bit becomes a sample of its own.
    front: Option<ByteStage>,
    /// Bytes added to the front and not handed on, and samples of a byte not yet full.
    waiting: usize,
    held: [f64; 8],
    held_count: usize,
    /// Samples of the front still to drop: its delay.
    lead: usize,
    samples: Vec<f64>,
}

impl Clone for DsdToPcm {
    /// A fresh converter with the same tables.
    fn clone(&self) -> Self {
        Self::fresh(self.plan.clone(), self.front.clone())
    }
}

impl DsdToPcm {
    /// `None` for rates that cannot be served: a DSD rate that is no multiple of 16, or an output rate at an odd ratio to it.
    pub fn new(settings: &Settings) -> Option<Self> {
        let Settings { dsd_hz, output_hz, conversion, noise, gain_6db } = *settings;
        if dsd_hz == 0 || dsd_hz % 16 != 0 {
            return None;
        }
        let native = if conversion.is_some() { dsd_hz / 16 } else { dsd_hz };
        let mut fir = recipes::fir(conversion, noise);
        if gain_6db {
            fir.taps.iter_mut().for_each(|t| *t *= 2.0);
        }
        let output_hz = output_hz.unwrap_or(native);
        let on = if output_hz == native { None } else { Some(rate_filter(native, output_hz)?) };
        let chain: Vec<&Fir> = std::iter::once(&fir).chain(&on).collect();
        let plan = Plan::new(&chain, &Options::default()).ok()?;
        Some(Self::fresh(plan, conversion.map(|_| ByteStage::new())))
    }

    fn fresh(plan: Arc<Plan>, mut front: Option<ByteStage>) -> Self {
        if let Some(f) = &mut front {
            f.reset();
        }
        let samples = vec![0.0; if front.is_some() { CHUNK } else { 8 * CHUNK }];
        DsdToPcm { channel: plan.channel(), plan, front, waiting: 0, held: [0.0; 8], held_count: 0, lead: DELAY, samples }
    }

    /// Packed DSD, first bit highest. Appends to `output`; does not allocate if that has room for `max_output(8 * dsd.len())`.
    pub fn process(&mut self, dsd: &[u8], output: &mut Vec<f64>) {
        for chunk in dsd.chunks(CHUNK) {
            match &mut self.front {
                Some(front) if self.held_count == 0 => {
                    chunk.iter().enumerate().for_each(|(i, &byte)| front.add(i, byte));
                    self.waiting = chunk.len();
                    self.hand_on(output);
                }
                Some(_) => {
                    let mut eight = [0.0; 8];
                    for &byte in chunk {
                        bits::unpack(&[byte], &mut eight);
                        Resampler::process(self, &eight, output);
                    }
                }
                None => {
                    let samples = &mut self.samples[..8 * chunk.len()];
                    bits::unpack(chunk, samples);
                    self.channel.process(samples, output);
                }
            }
        }
    }

    /// The bytes waiting in the front go to the filter.
    fn hand_on(&mut self, output: &mut Vec<f64>) {
        let Some(front) = &mut self.front else { return };
        let samples = &mut self.samples[..self.waiting];
        front.emit(samples);
        let drop = self.lead.min(samples.len());
        self.lead -= drop;
        self.waiting = 0;
        self.channel.process(&samples[drop..], output);
    }

    fn add_eight(&mut self, eight: &[f64; 8], output: &mut Vec<f64>) {
        let Some(front) = &mut self.front else { return };
        if eight.iter().all(|x| x.abs() == 1.0) {
            front.add(self.waiting, eight.iter().fold(0, |byte, x| byte << 1 | (*x > 0.0) as u8));
        } else {
            front.add_samples(self.waiting, &eight.map(|x| if x.is_finite() { x } else { 0.0 }));
        }
        self.waiting += 1;
        if self.waiting == CHUNK {
            self.hand_on(output);
        }
    }

    /// Room `flush` needs in its output to be sure not to allocate.
    pub fn max_flush(&self) -> usize {
        self.channel.max_flush() + self.channel.max_output(DELAY + 1)
    }
}

impl Resampler for DsdToPcm {
    fn process(&mut self, mut input: &[f64], output: &mut Vec<f64>) {
        if self.front.is_none() {
            return self.channel.process(input, output);
        }
        if self.held_count > 0 {
            let take = input.len().min(8 - self.held_count);
            self.held[self.held_count..self.held_count + take].copy_from_slice(&input[..take]);
            self.held_count += take;
            input = &input[take..];
            if self.held_count < 8 {
                return;
            }
            self.held_count = 0;
            self.add_eight(&self.held.clone(), output);
        }
        let (whole, rest) = input.as_chunks::<8>();
        for eight in whole {
            self.add_eight(eight, output);
        }
        self.hand_on(output);
        self.held[..rest.len()].copy_from_slice(rest);
        self.held_count = rest.len();
    }

    /// The end of the music. The missing bits of a last byte count as nothing.
    fn flush(&mut self, output: &mut Vec<f64>) {
        if self.front.is_some() {
            if self.held_count > 0 {
                self.held[self.held_count..].fill(0.0);
                self.add_eight(&self.held.clone(), output);
                self.hand_on(output);
            }
            // What the front still owes: as many samples as its delay took off, or will take off, at the start.
            self.waiting = DELAY;
            self.hand_on(output);
        }
        self.channel.flush(output);
        self.reset();
    }

    fn reset(&mut self) {
        if let Some(front) = &mut self.front {
            front.reset();
        }
        self.channel.reset();
        (self.waiting, self.held_count, self.lead) = (0, 0, DELAY);
    }

    /// For so many bits.
    fn max_output(&self, bits: usize) -> usize {
        self.channel.max_output(if self.front.is_some() { bits / 8 + 1 } else { bits })
    }

    fn delay(&self) -> f64 {
        self.channel.delay()
    }
}

/// A named pair of filters, with what a listener should know about it.
#[derive(Clone, Copy, Debug)]
pub struct Preset {
    pub name: &'static str,
    /// Names from [`recipes`]; empty for none.
    pub conversion: &'static str,
    pub noise: &'static str,
    pub title: &'static str,
    /// What one gains and what one pays.
    pub summary: &'static str,
    /// Measured at DSD64 on one core of an i9-12900K, per output sample and channel.
    pub ns_per_sample: f32,
}

impl Preset {
    pub fn from_name(name: &str) -> Option<&'static Preset> {
        PRESETS.iter().find(|p| p.name == name)
    }

    /// To 1/16 of the DSD rate (`dsd-keep-rate`: to the DSD rate), at the level of the disc: 0 dB SACD comes out at -6 dBFS.
    pub fn settings(&self, dsd_hz: u32) -> Settings {
        Settings { dsd_hz, output_hz: None, conversion: conversion(self.conversion), noise: noise_filter(self.noise), gain_6db: false }
    }
}

const fn preset(name: &'static str, conversion: &'static str, noise: &'static str, title: &'static str, summary: &'static str, ns_per_sample: f32) -> Preset {
    Preset { name, conversion, noise, title, summary, ns_per_sample }
}

/// Everything there is to choose, the recommended one first.
///
/// A noise filter comes with a conversion of its own kind, because behind it the conversion changes nothing one could
/// measure (docs/dsp/from-dsd.md). `dsd-open-*` are the conversions without a noise filter.
#[rustfmt::skip]
pub const PRESETS: [Preset; 33] = [
    preset("dsd-matched", "gentle-lin", "matched", "DSD to PCM, recommended", "Music flat to 20 kHz, the disc's noise 90 dB down, little ringing.", 19.7),
    preset("dsd-matched-deep", "gentle-lin", "matched-deep", "DSD to PCM, recommended, deeper", "1 to 2 dB less noise than the recommended one for a third more ringing.", 23.8),
    preset("dsd-fast-lin", "gentle-lin", "fast-lin", "DSD to PCM, fast", "Exactly flat to 24 kHz; 2 to 3 dB more noise than the recommended one, 1.7 times the ringing.", 20.9),
    preset("dsd-fast-min", "gentle-min", "fast-min", "DSD to PCM, fast, minimum phase", "Next to no ringing before a sound, more after it.", 19.8),
    preset("dsd-narrow-lin", "gentle-lin", "narrow-lin", "DSD to PCM, narrow", "10 to 15 dB less noise than the recommended one, five times the ringing.", 25.7),
    preset("dsd-narrow-min", "gentle-min", "narrow-min", "DSD to PCM, narrow, minimum phase", "10 to 15 dB less noise, nearly all the ringing after the sound, for a millisecond.", 20.5),
    preset("dsd-wall", "gentle-lin", "wall", "DSD to PCM, steepest", "The least noise of all; rings for 2 ms on both sides, at 25 kHz.", 22.5),
    preset("dsd-deep-floor", "gentle-lin", "deep-floor", "DSD to PCM, 9th-order slope", "11 dB less noise than the recommended one, twice the ringing, 0.1 dB down at 20 kHz.", 20.5),
    preset("dsd-steep-floor", "gentle-lin", "steep-floor", "DSD to PCM, 8th-order slope", "Evens out the noise of 7th-order recordings; 2 to 5 dB more than the recommended one.", 20.6),
    preset("dsd-flat-floor", "gentle-lin", "flat-floor", "DSD to PCM, 5th-order slope", "Evens out the noise of 5th-order recordings; 10 to 18 dB more than the recommended one.", 23.9),
    preset("dsd-sacd-50k", "gentle-lin", "sacd-50k", "DSD to PCM, SACD player's filter", "Music to 50 kHz as the format asks; 30 to 40 dB more noise than the recommended one.", 20.3),
    preset("dsd-slow-lin", "gentle-lin", "slow-lin", "DSD to PCM, slow", "Short ringing, flat to 20 kHz; much noise is left.", 19.6),
    preset("dsd-slow-min", "gentle-min", "slow-min", "DSD to PCM, slow, minimum phase", "Short ringing, nearly all after the sound; much noise is left.", 29.1),
    preset("dsd-average", "recursive", "average", "DSD to PCM, plain average", "No ringing at all; 1.8 dB down at 20 kHz, much noise is left.", 17.6),
    preset("dsd-hann-average", "recursive", "hann-average", "DSD to PCM, weighted average", "No ringing at all; 1.8 dB down at 20 kHz, much noise is left.", 23.9),
    preset("dsd-sacd-average", "recursive", "sacd-average", "DSD to PCM, no ringing", "No ringing at all; 1.6 dB down at 20 kHz, much noise is left.", 17.5),
    preset("dsd-open-recursive", "recursive", "", "DSD to PCM, open, no ringing", "No noise filter: music and noise to 33 kHz. No ringing, 1.1 dB down at 20 kHz.", 17.0),
    preset("dsd-open-soft-lin", "soft-lin", "", "DSD to PCM, open, soft", "No noise filter, but the least noise of these; flat to 20 kHz, short ringing.", 22.1),
    preset("dsd-open-soft-min", "soft-min", "", "DSD to PCM, open, soft, minimum phase", "The same with nearly all ringing after the sound.", 29.1),
    preset("dsd-open-soft-gauss", "soft-gauss", "", "DSD to PCM, open, soft, Gaussian edge", "The same with a rounder edge.", 21.7),
    preset("dsd-open-gentle-lin", "gentle-lin", "", "DSD to PCM, open, gentle", "No noise filter: music and noise to 63 kHz, short ringing.", 20.3),
    preset("dsd-open-gentle-min", "gentle-min", "", "DSD to PCM, open, gentle, minimum phase", "The same with nearly all ringing after the sound.", 19.9),
    preset("dsd-open-compact", "compact", "", "DSD to PCM, open, compact", "No noise filter: music and noise to 75 kHz.", 20.6),
    preset("dsd-open-steep", "steep", "", "DSD to PCM, open, steep", "No noise filter: music and noise to 80 kHz.", 21.2),
    preset("dsd-open-clean-lin", "clean-lin", "", "DSD to PCM, open, clean", "No noise filter: music and noise to 83 kHz.", 19.8),
    preset("dsd-open-clean-min", "clean-min", "", "DSD to PCM, open, clean, minimum phase", "The same with nearly all ringing after the sound.", 20.2),
    preset("dsd-open-gauss-edge", "gauss-edge", "", "DSD to PCM, open, Gaussian edge", "No noise filter: music and noise to 85 kHz, a rounder edge.", 22.2),
    preset("dsd-open-deep-short", "deep-short", "", "DSD to PCM, open, deep, shorter", "No noise filter: music and noise to 86 kHz.", 20.7),
    preset("dsd-open-deep", "deep", "", "DSD to PCM, open, deep", "No noise filter: music and noise to 87 kHz.", 22.0),
    preset("dsd-open-wide", "wide", "", "DSD to PCM, open, wide", "No noise filter: music and noise to 87 kHz.", 23.1),
    preset("dsd-open-sinc-64k", "sinc-64k", "", "DSD to PCM, open, 65,536 taps", "No noise filter: music and noise to 88 kHz, long ringing up there.", 25.3),
    preset("dsd-open-sinc-1m", "sinc-1m", "", "DSD to PCM, open, a million taps", "No noise filter: music and noise to 88 kHz, the longest ringing up there; 0.2 s delay.", 50.2),
    preset("dsd-keep-rate", "", "matched-deep", "DSD to samples at its own rate", "For making DSD again after a change of volume; same rate in and out.", 7.4),
];

/// From 1/16 of the DSD rate to another PCM rate: flat to 20/22.05 of the lower half-rate, 180 dB down from there on.
fn rate_filter(source_hz: u32, output_hz: u32) -> Option<Fir> {
    let (up, down) = dsp_fir_tools::exact::ratio(source_hz, output_hz)?;
    // Beyond this the table is no longer reasonable; both audio families need 1280 at most.
    if up > 2048 || down > 2048 * 64 {
        return None;
    }
    let stop = 0.5 * source_hz.min(output_hz) as f64 / (source_hz as f64 * up as f64);
    let mut taps = design::windowed_sinc(stop * 20.0 / 22.05, stop, 180.0, Window::Kaiser);
    taps.iter_mut().for_each(|t| *t *= up as f64);
    Some(Fir { name: "rate", up, down, centre: (taps.len() - 1) as f64 / 2.0, taps, phase: Phase::Linear })
}
