// SPDX-License-Identifier: MIT
//! Five very long upsampling filters: `edge * sinc(edge * t) * window(t)`, t in source samples.
//!
//! One routine, five sets of parameters. What each is for, with figures: docs/dsp/long-sinc.md.
//!
//! The taps of the formula sum to `up` to 17 digits by themselves (design/windows.py), so there is no normalising pass.
//! Each tap depends on its index alone: any part of the table can be computed at any time, in any order.

use std::sync::Arc;
use dsp_api::{About, Cost, Fir, FirDesign, Group, Kind, Phase, Registry, registry::Convolver};
use dsp_fir_tools::exact::{exp_neg, horner, sin_pi};

/// The window, zero from the last source sample outwards.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Window {
    /// Flat-top HFT248D: crosses zero once, at 0.29 of the half length, so most of the ringing ends early.
    FlatTop,
    /// Gaussian, cut off at 8 sigma: the ringing dies away as fast as a Gaussian can.
    Gauss,
}

/// How long the filter is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Length {
    /// Taps per source sample. The filter gets shorter in time as the source rate rises.
    PerSourceSample(u64),
    /// Taps per sample of 44.1 or 48 kHz, whatever the source rate: the same time for every source.
    ConstantTime(u64),
    /// Taps in all. The filter gets shorter in time as the output rate rises.
    Fixed(u64),
}

/// One filter design.
#[derive(Clone, Copy, Debug)]
pub struct LongSinc {
    pub name: &'static str,
    pub window: Window,
    pub length: Length,
    /// The -6 dB point as a share of the source's Nyquist frequency, numerator and denominator.
    pub edge: (u64, u64),
}

// The edges at 44.1 kHz lie 1/2, 7/8 and 1/4 of the way from 20 kHz, the top of hearing, to Nyquist at 22.05 kHz.
// SOURCE: own | docs/dsp/long-sinc.md "The edges"
const MIDDLE: (u64, u64) = (841, 882); //      21025.00 Hz of 22050
const LATE: (u64, u64) = (3487, 3528); //      21793.75 Hz
const EARLY: (u64, u64) = (547, 588); //       20512.50 Hz

// SOURCE: public | the lengths, 4096 and 65536 taps times the ratio, and one million: Signalyst, HQPlayer Desktop User Manual 6.3.0 (2026), section 4.6, p. 36
// SOURCE: public | that the 65536 count per 44.1/48 kHz sample and not per source sample: Sautium, HQPlayer atlas v1 (2026), https://sautium.net/hqplayer/atlas/ ; docs/dsp/long-sinc.md "The lengths"
pub const FLATTOP_SHORT: LongSinc = LongSinc { name: "flattop-short", window: Window::FlatTop, length: Length::PerSourceSample(4096), edge: MIDDLE };
pub const FLATTOP_FIXED: LongSinc = LongSinc { name: "flattop-fixed", window: Window::FlatTop, length: Length::Fixed(1 << 20), edge: MIDDLE };
pub const FLATTOP_LONG: LongSinc = LongSinc { name: "flattop-long", window: Window::FlatTop, length: Length::ConstantTime(65536), edge: MIDDLE };
pub const GAUSS_LATE: LongSinc = LongSinc { name: "gauss-late", window: Window::Gauss, length: Length::ConstantTime(65536), edge: LATE };
pub const GAUSS_EARLY: LongSinc = LongSinc { name: "gauss-early", window: Window::Gauss, length: Length::ConstantTime(65536), edge: EARLY };
pub const ALL: [LongSinc; 5] = [FLATTOP_SHORT, FLATTOP_FIXED, FLATTOP_LONG, GAUSS_LATE, GAUSS_EARLY];

/// What a listener reads: name, title, what you gain and what you pay, and nanoseconds per output sample from 44.1 to
/// 705.6 kHz (the cost mode of dsp-fir-tools' example `options`).
const TEXTS: [(&str, &str, &str, f32); 5] = [
    ("flattop-short", "Long, 46 ms", "Flat to 20.97 kHz on a CD, images at -267 dB or less. Rings 23 ms on each side above -100 dB.", 5.8),
    ("flattop-fixed", "Long, a million taps", "The same edge, sharper at low output rates and softer at DSD rates. Waits 0.7 s at 705.6 kHz, 12 s if the rate stays.", 16.0),
    ("flattop-long", "Long, 0.7 s", "The same edge sixteen times sharper, at every output rate. Waits 0.7 s, rings 0.16 s on each side.", 18.1),
    ("gauss-late", "Long, late edge", "Flat to 21.79 kHz on a CD, ringing over -140 dB for 0.31 s where the flat-tops have 0.44. Waits 0.7 s.", 17.1),
    ("gauss-early", "Long, closes early", "Under -100 dB from 20.52 kHz on a CD, ringing left at 22 kHz included. Rings 0.16 s on each side itself, waits 0.7 s.", 16.5),
];

/// Puts the five filters into the registry. Each runs in the stages of [`LongSinc::stages`], by `convolver`.
pub fn register(registry: &mut Registry, convolver: &Convolver) {
    for design in ALL {
        let convolver = convolver.clone();
        let make = move |source, output, channels| dsp_edge_sinc::playback::resamplers(&design.stages(source, output)?, &convolver, channels);
        registry.add_filter(design.name, Arc::new(make));
    }
    for (name, title, summary, ns) in TEXTS {
        let cost = if ns < 10.0 { Cost::Low } else { Cost::Medium };
        let about = About::new(title, summary, cost).group(Group::Long).measured_ns(ns).offers(|source, output| base_rate(source, output).is_some());
        registry.describe(Kind::Filter, name, about);
    }
}

/// The highest rates: 16 x 48 kHz = 768 kHz in, 2048 x 48 kHz = 98.304 MHz (DSD2048) out.
// SOURCE: own | the rates the host supports
const MAX_SOURCE_TO_BASE: u32 = 16;
const MAX_RATIO_TO_BASE: u32 = 2048;

/// 44100 or 48000 if both rates are that rate times powers of two and the conversion goes up, or stays (1:1).
// SOURCE: own | docs/dsp/long-sinc.md "Which conversions"
fn base_rate(source: u32, output: u32) -> Option<u32> {
    [44100, 48000].into_iter().find(|&base| {
        let power = |rate: u32, max: u32| rate.is_multiple_of(base) && (rate / base).is_power_of_two() && rate / base <= max;
        power(source, MAX_SOURCE_TO_BASE) && power(output, MAX_RATIO_TO_BASE) && output >= source
    })
}

impl LongSinc {
    /// Plan at the final rate first, even for a fixed tap count. At high rates
    /// sample that prototype more sparsely, then interpolate the remaining phases.
    // SOURCE: own | docs/dsp/long-sinc-notes.md "Sampling the prototype"
    pub fn stages(&self, source_hz: u32, output_hz: u32) -> Option<Vec<Fir>> {
        let plan = self.plan(source_hz, output_hz)?;
        let first = match self.length {
            Length::ConstantTime(_) => (16 * base_rate(source_hz, output_hz)? / source_hz).max(2) as u64,
            _ => 16,
        };
        if plan.up <= first {
            return Some(vec![plan.fir()]);
        }
        // The window reaches eight sigma at each end. Allow 8.25 edge
        // widths in the free band, and keep an even number of taps per phase.
        let width = 16.0 * 8.25 / (std::f64::consts::PI * (1.0 - 1.0 / first as f64));
        let per_sample = (1 + width.ceil() as u64).next_multiple_of(2);
        let tail = LongSinc { name: "long-tail", window: Window::Gauss, length: Length::PerSourceSample(per_sample), edge: (1, 1) };
        Some(vec![
            Plan { up: first, ..plan }.fir(),
            Plan { design: tail, up: plan.up / first, per_sample }.fir(),
        ])
    }

    /// The filter for one rate pair, not yet computed. None if the pair is not offered.
    pub fn plan(&self, source_hz: u32, output_hz: u32) -> Option<Plan> {
        let base = base_rate(source_hz, output_hz)?;
        let up = (output_hz / source_hz) as u64;
        let per_sample = match self.length {
            Length::PerSourceSample(n) => n,
            Length::ConstantTime(n) => n * (source_hz / base) as u64,
            Length::Fixed(n) => n / up,
        };
        Some(Plan { design: *self, up, per_sample })
    }
}

impl FirDesign for LongSinc {
    fn name(&self) -> &'static str {
        self.name
    }

    fn design(&self, source_hz: u32, output_hz: u32) -> Option<Fir> {
        Some(self.plan(source_hz, output_hz)?.fir())
    }
}

impl Plan {
    fn fir(&self) -> Fir {
        let (count, centre) = (self.taps() as usize, self.centre() as usize);
        let mut taps = vec![0.0; count];
        for i in centre..count {
            let tap = self.tap(i as u64);
            taps[i] = tap;
            taps[2 * centre - i] = tap;
        }
        Fir { name: self.design.name, up: self.up as u32, down: 1, taps, centre: centre as f64, phase: Phase::Linear }
    }
}

/// A filter whose taps are computed when asked for, any of them, in any order.
#[derive(Clone, Copy, Debug)]
pub struct Plan {
    design: LongSinc,
    pub up: u64,
    /// Taps per source sample, which is also the length of each of the `up` polyphase branches.
    pub per_sample: u64,
}

impl Plan {
    /// Taps in all.
    pub fn taps(&self) -> u64 {
        self.up * self.per_sample
    }

    /// Index of the peak tap: a whole number of source samples, so the delay can be removed by dropping samples.
    // SOURCE: own | docs/dsp/long-sinc.md "Details"
    pub fn centre(&self) -> u64 {
        self.taps() / 2
    }

    /// Tap `i`, at the output rate; the taps sum to `up`. Exactly symmetric about the centre.
    pub fn tap(&self, i: u64) -> f64 {
        let n = i.abs_diff(self.centre());
        let span = self.up * (self.per_sample - 1); // the window covers `per_sample` points of the source, end to end
        // SOURCE: common | integer half-span test, without doubling an arbitrary index.
        if n > span / 2 {
            return 0.0;
        }
        let (a, b) = self.design.edge;
        // SOURCE: common | windowed sinc (Oppenheim and Schafer, Discrete-Time Signal Processing, "Design of FIR filters by windowing")
        let sinc = if n == 0 { a as f64 / b as f64 } else { sin_pi(a * n, b * self.up) * self.up as f64 / (std::f64::consts::PI * n as f64) };
        sinc * match self.design.window {
            Window::FlatTop => flat_top(n, span),
            Window::Gauss => gauss(n, span),
        }
    }
}

/// HFT248D at distance n from the centre of a window `span` wide: the paper's sum of eleven cosines, rewritten as a
/// polynomial in cos^2(pi n/span), exactly zero at the edge, and near the centre in sin^2(pi n/span). Each is used
/// where its variable is small, so rounding is never amplified.
// SOURCE: public | G. Heinzel, A. Ruediger, R. Schilling, "Spectrum and spectral density estimation by the Discrete Fourier transform (DFT), including a comprehensive list of window functions and some new flat-top windows", Max-Planck-Institut fuer Gravitationsphysik, 2002, eq. (194), https://holometer.fnal.gov/GH_FFT.pdf
// SOURCE: own | the polynomials: exact whole-number expansion, design/constants.py; the change-over: docs/dsp/long-sinc.md "Details"
fn flat_top(n: u64, span: u64) -> f64 {
    const EDGE: [f64; 11] = [
        0.0,
        -447856.0,
        -316437104.0,
        -30051956384.0,
        -673301478912.0,
        -4198765557248.0,
        -5721731891200.0,
        5817103228928.0,
        9521996300288.0,
        2247821623296.0,
        69716672512.0,
    ];
    const CENTRE: [f64; 11] = [
        7032470056320.0,
        -79715040099280.0,
        340889977797040.0,
        -774867871618400.0,
        1060511272162304.0,
        -917655929727488.0,
        505071404703744.0,
        -171280652771328.0,
        32889641172992.0,
        -2944988348416.0,
        69716672512.0,
    ];
    let (s, c) = if 8 * n < span { (sin_pi(n, span), &CENTRE) } else { (sin_pi(span - 2 * n, 2 * span), &EDGE) };
    horner(c, s * s) / CENTRE[0]
}

/// Gaussian that reaches 8 sigma at its ends.
// SOURCE: common | Gaussian window (F. J. Harris's 1978 survey of windows)
// SOURCE: own | why 8: docs/dsp/long-sinc.md "The windows", design/windows.py
fn gauss(n: u64, span: u64) -> f64 {
    let squared = |x: u64| x as f64 * x as f64;
    exp_neg(128.0 * squared(n) / squared(span)) // (8 * 2n/span)^2 / 2
}
