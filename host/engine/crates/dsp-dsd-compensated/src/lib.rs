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
use std::sync::Arc;

/// What one modulator is made of. The names in [`CATALOGUE`] are ready mixtures; any other mixture works as well.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spec {
    pub name: &'static str,
    /// Order of the loop filter, 5 or 7.
    pub order: usize,
    /// Width of the search: 1, 2, 4 or 8 paths.
    pub paths: usize,
    /// Noise gain `A_min` the loop runs at: how hard it shapes.
    pub strength: f64,
    /// Pole damping, 1 for a Butterworth filter; less forgets errors sooner.
    pub damping: f64,
    /// Largest input passed on, in bits of +-1: 0.5 is 0 dBFS. Must suit `paths` and `strength`.
    pub range: f64,
    /// Peak of the dither at silence. It falls with the square of the input to [`BUSY_DITHER`] at the end of the range.
    pub quiet_dither: f64,
    pub band: Band,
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
// SOURCE: own | docs/dsp/dsd-compensated-notes.md "Dither": at high level this is enough to keep errors random, and costs no stable range
const BUSY_DITHER: f64 = 0.05;
// SOURCE: common | 64 and 256 times 44.1 kHz
const DSD64: u32 = 2_822_400;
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
    Spec { name, order, paths: 1, strength: 1.8, damping: 0.5, range: 0.6, quiet_dither: 0.2, band }
}
const fn pair(name: &'static str, order: usize, band: Band) -> Spec {
    Spec { name, order, paths: 2, strength: 1.95, damping: 0.5, range: 0.6, quiet_dither: 0.1, band }
}
const fn roomy(name: &'static str, order: usize, band: Band) -> Spec {
    Spec { name, order, paths: 4, strength: 1.8, damping: 0.8, range: 0.7, quiet_dither: 0.1, band }
}
const fn quad(name: &'static str, order: usize, band: Band) -> Spec {
    Spec { name, order, paths: 4, strength: 2.15, damping: 0.8, range: 0.6, quiet_dither: 0.05, band }
}
const fn octet(name: &'static str, order: usize, band: Band) -> Spec {
    Spec { name, order, paths: 8, strength: 2.3, damping: 0.8, range: 0.6, quiet_dither: 0.05, band }
}
const fn strong(name: &'static str, order: usize, band: Band) -> Spec {
    Spec { name, order, paths: 1, strength: 1.94, damping: 0.8, range: 0.55, quiet_dither: 0.16, band }
}
const fn strong_pair(name: &'static str, order: usize, band: Band) -> Spec {
    Spec { name, order, paths: 2, strength: 2.2, damping: 0.8, range: 0.505, quiet_dither: 0.16, band }
}

/// Every ready-made modulator.
pub const CATALOGUE: [Spec; 26] = [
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
        let edge = (self.band.share * hz).max(self.band.hz).max(HEARING) / hz;
        let mut zeros = design::zero_angles(self.order, edge);
        if dsd_hz >= DSD256 {
            zeros.iter_mut().rev().zip(self.band.notches.iter().rev()).for_each(|(z, least)| *z = z.max(std::f64::consts::TAU * least));
        }
        let mut t = Tuning {
            filter: Loop::design(&zeros, self.strength, self.damping),
            curve: [0.0; 4],
            dither: self.quiet_dither,
            dither_slope: (BUSY_DITHER - self.quiet_dither) / (self.range * self.range),
            range: self.range,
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
        "strong" => ("one path, strong", "7 to 20 dB less audio-band noise than the plain single path for the same computing; peaks only to +0.8 dBFS.", [4.2, 4.7], Cost::Low),
        _ => ("two paths, strong", "6 to 27 dB less audio-band noise than the plain two paths for the same computing; no room above 0 dBFS, so use a limiter.", [10.6, 11.5], Cost::Medium),
    };
    let order = if spec.order == 5 { "Fifth order" } else { "Seventh order" };
    let (title, summary) = if deep {
        (format!("{order}, {title}, deep"), format!("{gain} Deep: 10 to 50 dB less noise in the audio band, more from 30 to 100 kHz."))
    } else {
        (format!("{order}, {title}"), gain.to_string())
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
