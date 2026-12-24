// SPDX-License-Identifier: MIT
//! One-bit delta-sigma modulators for DSD256 and up that decide two, four or eight bits at a time, to control the number of edges in the stream.
//!
//! ```
//! let spec = dsp_dsd_words::by_name("seven-pulse").unwrap();
//! let mut left = spec.build(45_158_400, 1).unwrap();       // once per channel, each with its own seed
//! let mut right = spec.build(45_158_400, 2).unwrap();
//! let (input, mut bits) = (vec![0.0; 4096], vec![0u8; 512]); // samples at the DSD rate; 1.0 is 0 dBFS and becomes 50 % modulation
//! left.process(&input, &mut bits);                         // no allocation from here on
//! right.process(&input, &mut bits);
//! ```
//!
//! [`word_loop`]: the loop. [`words`]: how a level is written as bits. [`shape`]: the loop filter.
//! Which modulator to take, with figures: docs/dsp/dsd-words.md.

mod dither;
pub mod shape;
pub mod word_loop;
pub mod words;

use dsp_api::{About, Cost, Group, Kind, Modulator, Registry};
use shape::Shape;
use std::sync::Arc;
use word_loop::{Ladder, WordLoop};
use words::{Double, Edge, Pulse, Swing};

/// How a modulator writes its levels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Writing {
    Double { hold_edges: bool },
    Swing,
    Pulse,
    Edge,
}

impl Writing {
    /// Bits per word.
    pub fn bits(&self) -> usize {
        match self {
            Writing::Double { .. } => 2,
            Writing::Swing => 4,
            Writing::Pulse | Writing::Edge => 8,
        }
    }
}

/// What one modulator is made of. The names in [`CATALOGUE`] are ready mixtures; any other mixture works as well.
#[derive(Clone, Copy, Debug)]
pub struct Spec {
    pub name: &'static str,
    pub writing: Writing,
    /// Width of the dither in quantiser steps.
    pub dither: f64,
    /// The bit rate at which `shape` is given, Hz. The shape grows and shrinks with the bit rate.
    pub rate: f64,
    pub shape: Shape,
    pub ladder: Ladder,
    /// Lowest bit rate offered, Hz.
    pub from: u32,
}

// SOURCE: common | 256, 512 and 1024 times 44.1 kHz; 40.96 MHz is the usual lowest rate of the family that starts at 48 kHz, less a margin
const DSD512: f64 = 512.0 * 44_100.0;
const DSD1024: f64 = 1024.0 * 44_100.0;

const fn shape(quiet_hz: &'static [f64], bends: &'static [(f64, f64)]) -> Shape {
    Shape { quiet_hz, bends, scale: 1.0, calm: 1.0 }
}

// Wide shapes: low noise up to 50 kHz and more.
// SOURCE: own | design/fit_shape.py: the least noise power gain under a mask; the masks are explained in docs/dsp/dsd-words-notes.md "The wide shapes"
// SOURCE: public | the masks of DOUBLE_7 and STEADY_7 are two noise curves of the "HQPlayer SDM Modulator Atlas" by Sautium, CC BY 4.0, https://sautium.net/hqplayer/atlas/, each lowered by 1.5 dB
const DOUBLE_7: Shape = shape(&[23.6e3, 46.3e3, 77.4e3], &[(271e3, 1.3), (236.7e3, 1.148), (1827.2e3, 0.05), (205.5e3, 0.0)]);
const STEADY_7: Shape = shape(&[23.6e3, 45.2e3, 76.9e3], &[(286.3e3, 1.4), (186.4e3, 1.147), (1666.4e3, 0.523), (219.9e3, 0.0)]);
const SWING_5: Shape = shape(&[28.8e3, 47.6e3], &[(270.8e3, 1.2), (651.6e3, 1.077), (744.7e3, 0.0)]);
const SWING_7: Shape = shape(&[34.6e3, 63.1e3, 78.1e3], &[(223.3e3, 1.2), (223.3e3, 1.2), (751.5e3, 0.853), (291.9e3, 0.0)]);
const PULSE_5: Shape = shape(&[28.8e3, 47.6e3], &[(244.1e3, 1.2), (675.9e3, 0.912), (461.2e3, 0.0)]);
const PULSE_7: Shape = shape(&[29.9e3, 55.1e3, 68.3e3], &[(201.2e3, 1.2), (201.2e3, 1.2), (756.5e3, 0.78), (213.1e3, 0.0)]);

// Deep shapes: the least noise in the audio band. Butterworth poles, all on one circle.
// SOURCE: own | design/deep_shapes.py: the corner from the peak gain; notches: docs/dsp/dsd-words-notes.md "The deep shapes"
const FIFTH: f64 = std::f64::consts::PI / 5.0;
const SEVENTH: f64 = std::f64::consts::PI / 7.0;
const DOUBLE_7_DEEP: Shape = shape(&[9e3, 18e3, 140e3], &[(313.0e3, 3.0 * SEVENTH), (313.0e3, 2.0 * SEVENTH), (313.0e3, SEVENTH), (313.0e3, 0.0)]);
const SWING_5_DEEP: Shape = shape(&[15e3, 55e3], &[(403.9e3, 2.0 * FIFTH), (403.9e3, FIFTH), (403.9e3, 0.0)]);
const SWING_7_DEEP: Shape = shape(&[15e3, 37e3, 58e3], &[(257.3e3, 3.0 * SEVENTH), (257.3e3, 2.0 * SEVENTH), (257.3e3, SEVENTH), (257.3e3, 0.0)]);
const EDGE_5: Shape = shape(&[15e3, 55e3], &[(324.2e3, 2.0 * FIFTH), (324.2e3, FIFTH), (324.2e3, 0.0)]);
const EDGE_7: Shape = shape(&[15e3, 37e3, 58e3], &[(199.7e3, 3.0 * SEVENTH), (199.7e3, 2.0 * SEVENTH), (199.7e3, SEVENTH), (199.7e3, 0.0)]);

// SOURCE: own | docs/dsp/dsd-words-notes.md "Overload"
const LADDER: Ladder = Ladder { rungs: 14, ratio: 0.9, stay: 1.0, margin: 0.2, free: 5 };
const DOUBLE_LADDER: Ladder = Ladder { margin: 0.8, ..LADDER };

// SOURCE: own | docs/dsp/dsd-words-notes.md: dither widths "Dither", lowest rates "Lowest rates"
const fn double(name: &'static str, hold_edges: bool, dither: f64, shape: Shape) -> Spec {
    Spec { name, writing: Writing::Double { hold_edges }, dither, rate: DSD512, shape, ladder: DOUBLE_LADDER, from: 10_240_000 }
}
const fn deep_double(name: &'static str, hold_edges: bool, dither: f64) -> Spec {
    Spec { from: 20_480_000, ..double(name, hold_edges, dither, DOUBLE_7_DEEP) }
}
const fn long(name: &'static str, writing: Writing, dither: f64, shape: Shape) -> Spec {
    Spec { name, writing, dither, rate: DSD1024, shape, ladder: LADDER, from: 40_960_000 }
}

/// Every ready-made modulator.
pub const CATALOGUE: [Spec; 12] = [
    double("seven-double", false, 0.5, DOUBLE_7),
    deep_double("seven-double-deep", false, 0.5),
    double("seven-steady", true, 0.3, STEADY_7),
    deep_double("seven-steady-deep", true, 0.3),
    long("five-swing", Writing::Swing, 1.0, SWING_5),
    long("five-swing-deep", Writing::Swing, 1.0, SWING_5_DEEP),
    long("seven-swing", Writing::Swing, 1.0, SWING_7),
    long("seven-swing-deep", Writing::Swing, 0.5, SWING_7_DEEP),
    long("five-pulse", Writing::Pulse, 1.0, PULSE_5),
    long("seven-pulse", Writing::Pulse, 1.0, PULSE_7),
    long("five-edge", Writing::Edge, 1.0, EDGE_5),
    long("seven-edge", Writing::Edge, 1.0, EDGE_7),
];

pub fn by_name(name: &str) -> Option<&'static Spec> {
    CATALOGUE.iter().find(|s| s.name == name)
}

impl Spec {
    /// The noise shape at a bit rate.
    pub fn shape_at(&self, bit_rate: f64) -> Shape {
        Shape { scale: bit_rate / self.rate, ..self.shape }
    }

    /// One channel, or `None` under the lowest rate. Give every channel its own seed.
    pub fn build(&self, dsd_hz: u32, seed: u64) -> Option<Box<dyn Modulator>> {
        let hz = dsd_hz as f64;
        if dsd_hz < self.from {
            return None;
        }
        Some(match self.writing {
            Writing::Double { hold_edges } => Box::new(WordLoop::new(self, hz, Double::new(hold_edges), seed)),
            Writing::Swing => Box::new(WordLoop::new(self, hz, Swing::new(), seed)),
            Writing::Pulse => Box::new(WordLoop::new(self, hz, Pulse::default(), seed)),
            Writing::Edge => Box::new(WordLoop::new(self, hz, Edge::default(), seed)),
        })
    }
}

/// The text for the listener's list. Times: `cargo run --release -p dsp-dsd-words --example words_table -- speed 1024`.
fn about(spec: &'static Spec) -> About {
    let (title, summary, ns, cost) = match spec.name {
        "seven-double" => (
            "two-bit words",
            "Half the edges of an ordinary modulator, so 2 dB less error from clock jitter at DSD512; quiet up to 100 kHz there. Rising and falling edges that differ do 9 dB less harm.",
            7.0,
            Cost::Medium,
        ),
        "seven-double-deep" => ("two-bit words, deep", "About 10 dB less noise in the audio band than without deep; 25 to 45 dB more from 50 to 100 kHz.", 5.1, Cost::Medium),
        // SOURCE: own | docs/dsp/dsd-words-notes.md "The writers", finite edge debt
        "seven-steady" => (
            "steady two-bit words",
            "Aims at one edge per two bits. Unequal edges do about 20 dB less harm than with an ordinary modulator. Quiet up to 100 kHz at DSD512, peaks to +3 dBFS.",
            6.6,
            Cost::Medium,
        ),
        "seven-steady-deep" => (
            "steady two-bit words, deep",
            "Unequal edges do 44 dB less harm than with an ordinary modulator at DSD512, and the audio band has 15 dB less noise than without deep; more from 50 to 100 kHz.",
            5.1,
            Cost::Medium,
        ),
        "five-swing" | "seven-swing" => (
            "four-bit words, one edge each",
            "A quarter of an edge per bit, always the same: edges that rise 100 ps late do 70 dB less harm than with an ordinary modulator. A strong tone at one eighth of the DSD rate.",
            4.9,
            Cost::Medium,
        ),
        "five-swing-deep" => ("four-bit words, one edge each, deep", "5 dB less noise in the audio band than without deep, more above 50 kHz.", 4.6, Cost::Medium),
        "seven-swing-deep" => ("four-bit words, one edge each, deep", "20 dB less audio-band noise than without deep; more above 50 kHz. No room above 0 dBFS.", 4.6, Cost::Medium),
        "five-pulse" | "seven-pulse" => (
            "eight-bit words, one pulse each",
            "Edges that rise 100 ps late do 85 dB less harm than with an ordinary modulator; peaks to +1 dBFS. More ultrasonic noise than an ordinary modulator and a strong tone at one eighth of the DSD rate.",
            3.1,
            Cost::Low,
        ),
        _ => (
            "eight-bit words, one edge each",
            "The fewest edges, an eighth per bit, and no pulse shorter than two bits: 75 dB less harm from slow edges than with an ordinary modulator, 7 dB less from jitter. A strong tone at one sixteenth of the DSD rate, so the DAC needs a good filter.",
            2.8,
            Cost::Low,
        ),
    };
    let order = if spec.name.starts_with("five") { "Fifth order" } else { "Seventh order" };
    About::new(&format!("{order}, {title}"), summary, cost).measured_ns(ns).offers(move |_, dsd_hz| dsd_hz >= spec.from).group(Group::Words)
}

/// Puts all modulators into the registry. Each channel has its own dither, the same in every run.
pub fn register(registry: &mut Registry) {
    for spec in &CATALOGUE {
        registry.add_modulator(spec.name, Arc::new(|s| (0..s.channels as u64).map(|channel| spec.build(s.rate_hz, channel + 1)).collect()));
        registry.describe(Kind::Modulator, spec.name, about(spec));
    }
}
