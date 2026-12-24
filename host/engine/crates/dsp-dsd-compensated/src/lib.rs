// SPDX-License-Identifier: MIT
//! One-bit delta-sigma modulators for DSD64 to DSD2048, fifth and seventh order, that are more accurate with music than a plain loop of the same order.
//!
//! ```
//! let spec = dsp_dsd_compensated::by_name("seven-pair").unwrap();
//! let tuning = spec.tune(11_289_600).unwrap();                              // once per stream: some 30 ms
//! let mut left = dsp_dsd_compensated::modulator(&tuning, spec.paths, 1);    // once per channel, each with its own seed
//! let mut right = dsp_dsd_compensated::modulator(&tuning, spec.paths, 2);
//! let (input, mut bits) = (vec![0.0; 4096], vec![0u8; 512]);                // samples at the DSD rate; 1.0 is 0 dBFS and becomes 50 % modulation
//! left.process(&input, &mut bits);                                          // no allocation from here on
//! right.process(&input, &mut bits);
//! ```
//!
//! [`search`]: the loop and the search. [`design`]: the loop filter. `fit`: the compensation. `lanes`: the same arithmetic on vector registers.
//! Which modulator to take, with figures: docs/dsp/dsd-compensated.md.

pub mod design;
mod fit;
mod lanes;
pub mod search;

pub use fit::fit_curve;
pub use search::{Tuning, delay, modulator};

use design::Loop;
use dsp_api::{About, Cost, Group, Kind, Registry};
use std::f64::consts::TAU;
use std::sync::Arc;

/// What one modulator is made of. The names in [`CATALOGUE`] are ready mixtures; any other mixture works as well.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spec {
    pub name: &'static str,
    /// Order of the loop filter, 5 or 7.
    pub order: usize,
    /// Width of the search: 1, 2, 4 or 8 paths.
    pub paths: usize,
    pub shape: Shape,
    /// Largest input passed on, in bits of +-1: 0.5 is 0 dBFS. Must suit `paths` and `shape`.
    pub range: f64,
    /// Peak of the dither at silence. It falls with the square of the input to `busy_dither` at the end of the range.
    pub quiet_dither: f64,
    pub busy_dither: f64,
}

/// Which noise curve the loop has.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape {
    /// Worked out by [`Loop::design`]: `strength` is the noise gain `A_min` the loop runs at, `damping` 1 for a Butterworth filter; less forgets errors sooner.
    Designed { strength: f64, damping: f64, band: Band },
    /// Zeros and poles from a table: `low` for DSD64 and DSD128, `high` from DSD256 up.
    Placed { low: &'static Places, high: &'static Places },
}

/// Zeros (one more lies at 0 Hz) and poles for [`Loop::placed`], with the angles as shares of the DSD rate.
#[derive(Debug, PartialEq)]
pub struct Places {
    zeros: &'static [f64],
    real: f64,
    pairs: &'static [(f64, f64)],
}

/// Where the noise is kept low: from 0 Hz to the larger of the two edges, never under [`HEARING`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Band {
    /// Edge as a share of the DSD rate.
    pub share: f64,
    /// Edge in Hz.
    pub hz: f64,
    /// Lowest places of the last notches, as shares of the rate, lowest first. Used from DSD256 up.
    pub notches: &'static [f64],
}

// SOURCE: common | upper limit of hearing, and the band in which audio noise is stated
const HEARING: f64 = 20e3;
/// Loop-filter output at which a loop counts as lost.
/// SOURCE: public | docs/research/dsp/07-delta-sigma-dsd/one-bit-stability-and-nonidealities.md section 4: a reset at 2 to 5 recovers with the least damage (after A. Magrath, PhD thesis, King's College London 1996, section 2.5.1)
/// SOURCE: own | docs/dsp/dsd-compensated-notes.md "Restart limit": a designed loop that passes 3 falls over; a placed one, with its stronger dither, comes back from 6
const LOST: f64 = 3.0;
const LOST_PLACED: f64 = 6.0;
// SOURCE: own | docs/dsp/dsd-compensated-notes.md "Dither": at high level this is enough to keep errors random, and costs no stable range
const BUSY_DITHER: f64 = 0.05;
// SOURCE: common | 64, 128 and 256 times 44.1 kHz
const DSD64: u32 = 2_822_400;
const DSD128: u32 = 5_644_800;
const DSD256: u32 = 11_289_600;

// SOURCE: own | docs/dsp/dsd-compensated-notes.md "Bands"
const fn share(share: f64) -> Band {
    Band { share, hz: 0.0, notches: &[] }
}
// SOURCE: public | that a version for high rates should trade bandwidth for a lower floor in the audio band: Jussi Laako, https://community.roonlabs.com/t/292696/10 (2025-07-20)
// SOURCE: own | the same notes: 28 kHz; the two pairs of notch places
const DEEP: Band = Band { share: 0.0, hz: 28e3, notches: &[] };
const WIDE_5: Band = Band { share: 1.0 / 384.0, hz: 0.0, notches: &[1.0 / 240.0] };
const WIDE_7: Band = Band { share: 1.0 / 384.0, hz: 0.0, notches: &[1.0 / 352.0, 1.0 / 240.0] };
const FOCUS: Band = Band { share: 1.0 / 896.0, hz: 0.0, notches: &[1.0 / 448.0] };

// SOURCE: own | the same notes. Strength and range: "Stability"; damping: "Pole damping"; quiet_dither: "Dither"
const fn single(name: &'static str, order: usize, band: Band) -> Spec {
    Spec { name, order, paths: 1, shape: Shape::Designed { strength: 1.8, damping: 0.5, band }, range: 0.6, quiet_dither: 0.2, busy_dither: BUSY_DITHER }
}
const fn pair(name: &'static str, order: usize, band: Band) -> Spec {
    Spec { name, order, paths: 2, shape: Shape::Designed { strength: 1.95, damping: 0.5, band }, range: 0.6, quiet_dither: 0.1, busy_dither: BUSY_DITHER }
}
const fn roomy(name: &'static str, order: usize, band: Band) -> Spec {
    Spec { name, order, paths: 4, shape: Shape::Designed { strength: 1.8, damping: 0.8, band }, range: 0.7, quiet_dither: 0.1, busy_dither: BUSY_DITHER }
}
const fn quad(name: &'static str, order: usize, band: Band) -> Spec {
    Spec { name, order, paths: 4, shape: Shape::Designed { strength: 2.15, damping: 0.8, band }, range: 0.6, quiet_dither: 0.05, busy_dither: BUSY_DITHER }
}
const fn octet(name: &'static str, order: usize, band: Band) -> Spec {
    Spec { name, order, paths: 8, shape: Shape::Designed { strength: 2.3, damping: 0.8, band }, range: 0.6, quiet_dither: 0.05, busy_dither: BUSY_DITHER }
}
const fn strong(name: &'static str, order: usize, band: Band) -> Spec {
    Spec { name, order, paths: 1, shape: Shape::Designed { strength: 1.94, damping: 0.8, band }, range: 0.55, quiet_dither: 0.16, busy_dither: BUSY_DITHER }
}
const fn strong_pair(name: &'static str, order: usize, band: Band) -> Spec {
    Spec { name, order, paths: 2, shape: Shape::Designed { strength: 2.2, damping: 0.8, band }, range: 0.505, quiet_dither: 0.16, busy_dither: BUSY_DITHER }
}

// The noise curves of published modulators, as zeros and poles.
// SOURCE: public | the curves: Sautium HQPlayer atlas, dataset hqp-atlas v1, engine 6.2.3, 2026-11-19, idle spectra at DSD128 and DSD256, CC BY 4.0, https://sautium.net/hqplayer/atlas/
// SOURCE: own | the zeros and poles fitted to them: docs/dsp/dsd-compensated-notes.md "Placed shapes"
const EVEN_5: Places = Places { zeros: &[0.001831, 0.005972], real: 0.89616, pairs: &[(0.40939, 0.0), (0.94486, 0.01277)] };
const EVEN_5_DEEP: Places = Places { zeros: &[0.0, 0.002117], real: 0.09338, pairs: &[(0.77978, 0.0), (0.94726, 0.011273)] };
const EVEN_7: Places = Places { zeros: &[0.002105, 0.004226, 0.008446], real: 0.85119, pairs: &[(0.43461, 0.0), (0.9809, 0.014965), (0.97556, 0.021049)] };
const EVEN_7_DEEP: Places = Places { zeros: &[0.0, 0.0, 0.003587], real: 0.88358, pairs: &[(0.41953, 0.0), (0.9839, 0.015945), (0.97322, 0.020917)] };
const CALM_5: Places = Places { zeros: &[0.001716, 0.005616], real: 0.07953, pairs: &[(0.66559, 0.0), (0.92478, 0.01839)] };
const CALM_5_LOW: Places = Places { zeros: &[0.003423, 0.006873], real: 0.11831, pairs: &[(0.65432, 0.0), (0.93259, 0.019417)] };
const CALM_7: Places = Places { zeros: &[0.00216, 0.004457, 0.007517], real: 0.80043, pairs: &[(0.3264, 0.0), (0.97877, 0.012978), (0.97918, 0.025826)] };
const CALM_7_LOW: Places = Places { zeros: &[0.002414, 0.00499, 0.006668], real: 0.80286, pairs: &[(0.32783, 0.0), (0.98021, 0.013063), (0.98096, 0.026212)] };
const HUSH_5: Places = Places { zeros: &[0.001716, 0.005616], real: 0.80844, pairs: &[(0.92829, 0.024716), (0.32004, 0.0)] };
const FLAT_5: Places = Places { zeros: &[0.003435, 0.006876], real: 0.77021, pairs: &[(0.9393, 0.024478), (0.329, 0.0)] };

// SOURCE: own | the same notes, "Placed shapes": dither so strong that the noise is the same at every level, the published curve, and the largest range that is held
const fn even(name: &'static str, order: usize, quiet_dither: f64, busy_dither: f64, places: &'static Places) -> Spec {
    Spec { name, order, paths: 4, shape: Shape::Placed { low: places, high: places }, range: 0.6, quiet_dither, busy_dither }
}
const fn calm(name: &'static str, order: usize, quiet_dither: f64, busy_dither: f64, low: &'static Places, high: &'static Places) -> Spec {
    Spec { name, order, paths: 4, shape: Shape::Placed { low, high }, range: 0.55, quiet_dither, busy_dither }
}

/// Every ready-made modulator.
pub const CATALOGUE: [Spec; 34] = [
    single("five-single", 5, share(0.0045)),
    pair("five-pair", 5, share(0.005)),
    roomy("five-roomy", 5, share(0.0045)),
    quad("five-quad", 5, share(0.004)),
    octet("five-octet", 5, share(0.0065)),
    single("five-single-deep", 5, DEEP),
    pair("five-pair-deep", 5, DEEP),
    roomy("five-roomy-deep", 5, DEEP),
    octet("five-octet-deep", 5, DEEP),
    strong("five-strong", 5, WIDE_5),
    strong("five-strong-deep", 5, FOCUS),
    strong_pair("five-strong-pair", 5, WIDE_5),
    strong_pair("five-strong-pair-deep", 5, FOCUS),
    single("seven-single", 7, share(0.0042)),
    pair("seven-pair", 7, share(0.0047)),
    roomy("seven-roomy", 7, share(0.0045)),
    quad("seven-quad", 7, share(0.0053)),
    octet("seven-octet", 7, share(0.0065)),
    single("seven-single-deep", 7, DEEP),
    pair("seven-pair-deep", 7, DEEP),
    roomy("seven-roomy-deep", 7, DEEP),
    octet("seven-octet-deep", 7, DEEP),
    strong("seven-strong", 7, WIDE_7),
    strong("seven-strong-deep", 7, FOCUS),
    strong_pair("seven-strong-pair", 7, WIDE_7),
    strong_pair("seven-strong-pair-deep", 7, FOCUS),
    even("five-even", 5, 0.6, 0.45, &EVEN_5),
    even("five-even-deep", 5, 0.6, 0.45, &EVEN_5_DEEP),
    calm("five-calm", 5, 0.3, 0.2, &CALM_5_LOW, &CALM_5),
    calm("five-hush", 5, 0.25, 0.15, &FLAT_5, &HUSH_5),
    calm("five-flat", 5, 0.25, 0.15, &FLAT_5, &FLAT_5),
    even("seven-even", 7, 0.5, 0.35, &EVEN_7),
    even("seven-even-deep", 7, 0.5, 0.35, &EVEN_7_DEEP),
    calm("seven-calm", 7, 0.3, 0.2, &CALM_7_LOW, &CALM_7),
];

pub fn by_name(name: &str) -> Option<&'static Spec> {
    CATALOGUE.iter().find(|s| s.name == name)
}

impl Spec {
    /// Lowest DSD rate, Hz. The `-deep` ones leave too much noise just above the audio band below DSD256.
    pub fn from_hz(&self) -> u32 {
        if self.name.ends_with("-deep") { DSD256 } else { DSD64 }
    }

    /// Works out the loop for a DSD rate and fits its compensation; `None` under the lowest rate. Takes some 20 to 50 ms and allocates: do it once
    /// per stream, not per channel.
    pub fn tune(&self, dsd_hz: u32) -> Option<Tuning> {
        if dsd_hz < self.from_hz() {
            return None;
        }
        let hz = dsd_hz as f64;
        let (filter, lost) = match self.shape {
            Shape::Designed { strength, damping, band } => {
                let edge = (band.share * hz).max(band.hz).max(HEARING) / hz;
                let mut zeros = design::zero_angles(self.order, edge);
                if dsd_hz >= DSD256 {
                    zeros.iter_mut().rev().zip(band.notches.iter().rev()).for_each(|(z, least)| *z = z.max(TAU * least));
                }
                (Loop::design(&zeros, strength, damping), LOST)
            }
            Shape::Placed { low, high } => {
                let p = if dsd_hz < DSD256 { low } else { high };
                // SOURCE: own | docs/dsp/dsd-compensated-notes.md "Placed shapes": at DSD64 the tabled zeros end at 19 kHz or leave too few for the audio band
                let zeros = if dsd_hz < DSD128 { design::zero_angles(self.order, HEARING / hz) } else { p.zeros.iter().map(|z| TAU * z).collect() };
                let pairs: Vec<(f64, f64)> = p.pairs.iter().map(|&(radius, angle)| (radius, TAU * angle)).collect();
                (Loop::placed(&zeros, p.real, &pairs), LOST_PLACED)
            }
        };
        let mut t = Tuning {
            filter,
            curve: [0.0; 4],
            dither: self.quiet_dither,
            dither_slope: (self.busy_dither - self.quiet_dither) / (self.range * self.range),
            range: self.range,
            lost,
        };
        fit_curve(&mut t, self.paths);
        Some(t)
    }
}

/// The text for the listener's list. Times: `cargo run --release -p dsp-dsd-compensated --example table -- speed 256`.
fn about(spec: &'static Spec) -> About {
    let deep = spec.name.ends_with("-deep");
    let kind = spec.name.trim_start_matches("five-").trim_start_matches("seven-").trim_end_matches("-deep");
    let (title, gain, ns, cost) = match kind {
        "single" => ("one path", "Peaks to +1.6 dBFS for 4 to 5 ns a bit; at DSD64 and DSD128 more audio-band noise than the others of its order.", [4.2, 4.9], Cost::Low),
        "pair" => ("two paths", "Less noise than one path in the audio band and up to 200 kHz, peaks to +1.6 dBFS; twice the computing.", [10.2, 11.6], Cost::Medium),
        "roomy" => ("four paths, headroom", "Peaks to +2.9 dBFS pass unclipped; 10 to 15 dB more audio-band noise than the quad at DSD64.", [16.5, 18.0], Cost::High),
        "quad" => ("four paths", "Low noise in the audio band and up to 200 kHz, for DSD64 and DSD128; four times the computing of one path.", [16.5, 18.4], Cost::High),
        "octet" => ("eight paths", "The least noise from 50 to 200 kHz, for DSD64 and DSD128 and DACs with a gentle filter; eight times the computing.", [37.4, 39.8], Cost::Extreme),
        "even" => ("four paths, even noise", "The same noise whatever plays, silence included, and nothing that repeats with the music. Peaks to +1.6 dBFS; more audio-band noise than the quad.", [16.5, 18.4], Cost::High),
        "calm" => ("four paths, calm", "Noise falls smoothly from 1 MHz down to 50 kHz and is low in the audio band; it rises by 2 to 4 dB with loud music. Peaks to +0.8 dBFS.", [16.5, 18.4], Cost::High),
        "hush" => ("four paths, hushed", "The calm one with 2 to 3 dB less noise in the audio band, and up to 200 kHz at DSD256, for a little less dither. Peaks to +0.8 dBFS.", [16.5, 18.4], Cost::High),
        "flat" => ("four paths, flat to 80 kHz", "Equally little noise from 20 Hz to 80 kHz at DSD256, twice as far at DSD512, for hi-res music; more of it in the audio band. Peaks to +0.8 dBFS.", [16.5, 18.4], Cost::High),
        "strong" => ("one path, strong", "7 to 20 dB less audio-band noise than the plain single path for the same computing; peaks only to +0.8 dBFS.", [4.2, 4.7], Cost::Low),
        _ => ("two paths, strong", "6 to 27 dB less audio-band noise than the plain two paths for the same computing; no room above 0 dBFS, so use a limiter.", [10.6, 11.5], Cost::Medium),
    };
    // SOURCE: own | docs/dsp/dsd-compensated.md "How to read it": the times above at 98.3, 49.2 and 24.6 MHz
    let reach = match spec.paths {
        1 => "One core per channel is enough up to DSD2048.",
        2 | 4 => "One core per channel is enough up to DSD1024; DSD2048 needs more.",
        _ => "One core per channel is just enough at DSD512; DSD1024 and DSD2048 need more.",
    };
    let order = if spec.order == 5 { "Fifth order" } else { "Seventh order" };
    let (title, summary) = if deep {
        (format!("{order}, {title}, deep"), format!("{gain} Deep: 10 to 60 dB less noise in the audio band, more from 30 to 100 kHz. {reach}"))
    } else {
        (format!("{order}, {title}"), format!("{gain} {reach}"))
    };
    let group = if spec.paths == 1 { Group::Modulator } else { Group::LookAhead };
    let about = About::new(&title, &summary, cost).group(group).measured_ns(ns[(spec.order == 7) as usize]).offers(move |_, dsd_hz| dsd_hz >= spec.from_hz());
    if spec.name == "seven-pair" { about.recommended() } else { about }
}

/// Puts all modulators into the registry. Each channel has its own dither, the same in every run.
pub fn register(registry: &mut Registry) {
    for spec in &CATALOGUE {
        registry.add_modulator(
            spec.name,
            Arc::new(|s| {
                let tuning = spec.tune(s.rate_hz)?;
                Some((0..s.channels as u64).map(|channel| modulator(&tuning, spec.paths, channel + 1)).collect())
            }),
        );
        registry.describe(Kind::Modulator, spec.name, about(spec));
    }
}
