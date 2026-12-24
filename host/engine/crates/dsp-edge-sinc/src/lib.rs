// SPDX-License-Identifier: MIT
//! Six sinc filters that keep the band right up to its edge: a sinc, cut off at (or a hair under) the lower of the two
//! Nyquist frequencies, faded out by a window. What each is for, with figures: docs/dsp/edge-sinc.md.
//!
//! With t the distance from the peak in samples of the lower rate and `span` the full width of the window,
//!
//! ```text
//! h(t) = g * sinc(c * t) * w(2t / span),   |t| < span / 2,   c = 1 - half_bins / span
//! ```
//!
//! and g such that the taps sum to `up`. A design is therefore three numbers: `span` sets the steepness and the ringing,
//! the window how fast the images die away, `half_bins` moves the edge.

use dsp_api::{About, Cost, Fir, FirDesign, Group, Kind, Phase, Registry, registry::Convolver};
use dsp_fir_tools::exact::{ratio, sin_pi, sinc, sum};
use dsp_fir_tools::stages;
pub mod playback;

/// How the sinc is faded out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Window {
    /// The main lobe of a sinc. It ends in a corner, so images fall by 12 dB per octave from the edge.
    // SOURCE: common | Lanczos (sigma) window; Riemann window in F. J. Harris's 1978 survey of windows
    Lobe,
    /// cos^2. It ends smoothly, so images fall by 18 dB per octave from the edge.
    // SOURCE: common | Hann window
    Hann,
}

/// One filter. The fields are public: a new filter is a new value of this type.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EdgeSinc {
    pub name: &'static str,
    /// Full width of the window in samples of the lower rate.
    pub span: u32,
    pub window: Window,
    /// How far the edge lies under Nyquist, in half bins; a bin is (lower rate) / span.
    pub half_bins: u32,
}

const fn lobe(name: &'static str, span: u32) -> EdgeSinc {
    // SOURCE: own | half a bin under Nyquist brings the level at Nyquist from -6 to -13 dB; docs/dsp/edge-sinc.md "Window and edge"
    EdgeSinc { name, span, window: Window::Lobe, half_bins: 1 }
}

/// The six filters.
// SOURCE: public | 4096, 16384, 65536 and about 131072 taps per source sample: Signalyst, HQPlayer Desktop User Manual 6.3.0 (2026), section 4.6, p. 36
// SOURCE: public | the shortest has 1023 non-zero source samples: Sautium, HQPlayer atlas v1 (2026), https://sautium.net/hqplayer/atlas/
// SOURCE: own | span = that number - 1, so that the window's zero ends fall on source samples and need not be stored
pub const ALL: [EdgeSinc; 6] = [
    lobe("lobe-1k", 1_023),
    lobe("lobe-4k", 4_095),
    lobe("lobe-16k", 16_383),
    lobe("lobe-64k", 65_535),
    lobe("lobe-128k", 131_071),
    EdgeSinc { name: "hann-16k", span: 16_383, window: Window::Hann, half_bins: 0 },
];

/// A single table longer than this (2 GB) is refused; `stages` needs far less.
// SOURCE: own | just holds lobe-128k at 2048x: 131071 * 2048 = 268.4 million taps
const MAX_TAPS: u64 = 1 << 28;

/// What a listener reads: name, title, what you gain and what you pay, and nanoseconds per output sample from 44.1 to
/// 705.6 kHz (the cost mode of dsp-fir-tools' example `options`).
const TEXTS: [(&str, &str, &str, f32); 6] = [
    ("lobe-1k", "Whole band, 1,000 samples", "Keeps the band to 22 kHz on a CD. Images at -97 dB. Waits 0.1 s, rings 11 ms on each side.", 4.3),
    ("lobe-4k", "Whole band, 4,000 samples", "Images at -121 dB. Waits 0.2 s. Rings 44 ms on each side.", 8.2),
    ("lobe-16k", "Whole band, 16,000 samples", "Images at -145 dB. Waits 0.2 s, rings 0.15 s on each side.", 9.7),
    ("lobe-64k", "Whole band, 65,000 samples", "Cuts within 40 Hz of the band's end. Waits 0.7 s, rings 0.4 s on each side.", 33.1),
    ("lobe-128k", "Whole band, 131,000 samples", "Cuts within 20 Hz of the band's end. Waits 1.5 s, rings 0.6 s on each side, needs 80 to 100 MB a channel.", 15.3),
    ("hann-16k", "Whole band, smooth fade", "Images at -199 dB, and every original sample comes back unchanged at whole ratios. Waits 0.2 s, rings 0.13 s on each side.", 7.7),
];

/// Puts the six filters into the registry. Each runs in the stages of [`EdgeSinc::stages`], by `convolver`.
pub fn register(registry: &mut Registry, convolver: &Convolver) {
    for design in ALL {
        let convolver = convolver.clone();
        let make = move |source, output, channels| playback::resamplers(&design.stages(source, output)?, &convolver, channels);
        registry.add_filter(design.name, std::sync::Arc::new(make));
    }
    for (name, title, summary, ns) in TEXTS {
        let cost = if ns < 10.0 { Cost::Low } else if ns < 25.0 { Cost::Medium } else { Cost::High };
        let about = About::new(title, summary, cost).group(Group::Long).measured_ns(ns).offers(stages::offers);
        registry.describe(Kind::Filter, name, about);
    }
}

impl EdgeSinc {
    /// The one or two filters, in the order they run, that make `source_hz` into `output_hz`: this one up to 16x, and a
    /// short second one for what is left. None only if the two rates are a few hundred Hz apart, or zero.
    pub fn stages(&self, source_hz: u32, output_hz: u32) -> Option<Vec<Fir>> {
        stages::stages(self, source_hz, output_hz)
    }

    /// The window at distance n from its centre, in steps of 1/`steps` sample of the lower rate.
    fn window(&self, n: u64, steps: u64) -> f64 {
        let full = self.span as u64 * steps;
        match self.window {
            Window::Lobe => sinc(2 * n, full),
            Window::Hann => {
                let c = sin_pi(full - 2 * n, 2 * full);
                c * c
            }
        }
    }
}

impl FirDesign for EdgeSinc {
    fn name(&self) -> &'static str {
        self.name
    }

    /// The whole conversion in one table, for any two rates. Equal rates give a single tap: nothing to do.
    fn design(&self, source_hz: u32, output_hz: u32) -> Option<Fir> {
        let (up, down) = ratio(source_hz, output_hz)?;
        if up == down {
            return Some(Fir { name: self.name, up, down, taps: vec![1.0], centre: 0.0, phase: Phase::Linear });
        }
        let steps = up.max(down) as u64; // table steps per sample of the lower rate
        let last = (self.span as u64 * steps - 1) / 2; // the ends of both windows are zero and are not stored
        if 2 * last + 1 > MAX_TAPS {
            return None;
        }
        let centre = last as usize;
        let mut taps = vec![0.0; 2 * centre + 1];
        for n in 0..=last {
            // SOURCE: common | window method for a low-pass FIR
            let ideal = sinc(n * (self.span - self.half_bins) as u64, self.span as u64 * steps);
            let tap = ideal * self.window(n, steps);
            taps[centre + n as usize] = tap;
            taps[centre - n as usize] = tap;
        }
        let gain = up as f64 / sum(taps.iter().copied());
        taps.iter_mut().for_each(|t| *t *= gain);
        Some(Fir { name: self.name, up, down, taps, centre: centre as f64, phase: Phase::Linear })
    }
}
