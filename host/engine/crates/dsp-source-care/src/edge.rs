// SPDX-License-Identifier: MIT
//! The counter that says a file needs an apodizing filter.
//!
//! What it counts. The last filter before a file was written had to end the band somewhere near half its sample rate.
//! If it let sound through right up to that edge, sharp sounds leave energy there that a non-apodizing upsampler
//! cannot treat well: folded ultrasonics, the ringing of a steep filter, or the splinters of clipping. An apodizing
//! filter, which has closed before the edge, removes them. One incident is one sudden sound that reaches the edge.
//! A file whose band ended gently below the edge, stationary noise, steady tones and decoded lossy files with a
//! lower cut-off give none.
//! SOURCE: own | docs/dsp/source-care-notes.md "The counter", design/detector_study.py (thresholds: 3.3.2)

use crate::dsp::{db, db_power, dot, family, lowpass, sane};
use std::f64::consts::PI;

/// Analysis filters: 384 taps at twice the edge frequency (8.7 ms at 44.1 kHz), a look every 32 samples.
/// SOURCE: own | docs/dsp/source-care-notes.md "The counter"
const TAPS: usize = 384;
const LOOKS: usize = 12; // looks per filter length
const BEFORE: usize = 96; // looks averaged for "just before": 70 ms
const GAP: usize = 6; // looks left out between before and now
/// All bands as (centre, half-width to -6 dB) in fractions of the edge frequency. SOURCE: own | docs/dsp/source-care-notes.md "The counter"
const JUST_BELOW: (f64, f64) = (0.990, 0.0095); // 21.62 to 22.04 kHz of 22.05
const WELL_BELOW: (f64, f64) = (0.84, 0.05); // 17.4 to 19.6 kHz: every converter filter passes it
const ABOVE: (f64, f64) = (1.045, 0.02); // 22.6 to 23.5 kHz
/// An incident rises this far over the 70 ms before it. SOURCE: own | docs/dsp/source-care-notes.md "The counter"
const RISE_DB: f64 = 12.0;
/// The top is "open" if its density is within this of the band well below. SOURCE: own | docs/dsp/source-care-notes.md "The counter"
const OPEN_DB: f64 = -20.0;
/// Weaker than this against the peak of the sound itself does not count. SOURCE: public | Craven, "Antialias filters
/// and system transient response at high sample rates", JAES 52(3), 2004, who takes -80 dB from Gerzon; docs/research/dsp/04-phase-time-domain-apodizing/apodizing.md 1a
const PEAK_DB: f64 = -80.0;
/// Nor does anything under the noise of 16-bit dither in this band. SOURCE: own | docs/dsp/source-care-notes.md "The counter"
const FAINT_DB: f64 = -105.0;
/// For an edge inside the file: the band above must be this much emptier, else the sound simply goes on.
/// SOURCE: own | docs/dsp/source-care-notes.md "The counter"
const CLIFF_DB: f64 = -20.0;
/// An incident lasts while the level stays this far over what was before it, at most 0.3 s. SOURCE: own | docs/dsp/source-care-notes.md "The counter"
const HOLD_DB: f64 = 6.0;

/// What one look found.
#[derive(Clone, Copy, Debug)]
pub struct Sight {
    /// Middle of the look, in samples since the start.
    pub sample: u64,
    /// The band edge concerned, Hz.
    pub edge_hz: f64,
    /// True at the look that starts an incident, false while it lasts.
    pub start: bool,
    /// Level of a tone with the energy found just below the edge, dBFS.
    pub level_db: f64,
}

/// A complex band-pass: cosine and sine taps, and the power it gives to white noise of power 1.
struct Band {
    re: Vec<f64>,
    im: Vec<f64>,
    noise: f64,
}

impl Band {
    fn new(len: usize, (centre, half): (f64, f64), edge: f64) -> Self {
        // `edge` is a fraction of the sample rate. 100 dB: music in the mid band must not leak in. The -6 dB point
        // of the prototype is the half-width. SOURCE: common | modulated window design
        let proto = lowpass(len, half * edge, 100.0);
        let mid = (len - 1) as f64 / 2.0;
        let turn = |i: usize| 2.0 * PI * centre * edge * (i as f64 - mid);
        Band {
            re: proto.iter().enumerate().map(|(i, h)| h * turn(i).cos()).collect(),
            im: proto.iter().enumerate().map(|(i, h)| h * turn(i).sin()).collect(),
            noise: dot(&proto, &proto),
        }
    }
    fn power(&self, x: &[f64]) -> f64 {
        dot(&self.re, x).powi(2) + dot(&self.im, x).powi(2)
    }
}

/// Watches one possible band edge.
struct Watch {
    edge_hz: f64,
    len: usize,
    hop: usize,
    due: usize,
    below: Band,
    well: Band,
    above: Option<Band>,
    // last three looks, for smoothing: [below, well, above]
    recent: [[f64; 3]; 3],
    past: [f64; BEFORE + GAP], // ring of smoothed powers just below the edge
    seen: u64,
    active: usize, // looks left of the running incident
    level_before: f64,
    count: u64,
}

impl Watch {
    fn new(rate: u32, edge_hz: f64) -> Self {
        let edge = edge_hz / rate as f64;
        let len = (TAPS as f64 * 0.5 / edge).round() as usize;
        let hop = len / LOOKS;
        Watch {
            edge_hz,
            len,
            hop,
            due: hop,
            below: Band::new(len, JUST_BELOW, edge),
            well: Band::new(len, WELL_BELOW, edge),
            above: (edge < 0.49).then(|| Band::new(len, ABOVE, edge)),
            recent: [[0.0; 3]; 3],
            past: [0.0; BEFORE + GAP],
            seen: 0,
            active: 0,
            level_before: 0.0,
            count: 0,
        }
    }

    fn reset(&mut self) {
        (self.due, self.recent, self.past) = (self.hop, [[0.0; 3]; 3], [0.0; BEFORE + GAP]);
        (self.seen, self.active, self.level_before, self.count) = (0, 0, 0.0, 0);
    }

    /// One look at the newest samples. Returns Some(true) at the start of an incident, Some(false) while it lasts.
    fn look(&mut self, x: &[f64]) -> Option<(bool, f64)> {
        let x = &x[x.len() - self.len..];
        self.recent.rotate_right(1);
        self.recent[0] = [self.below.power(x), self.well.power(x), self.above.as_ref().map_or(0.0, |b| b.power(x))];
        let mean = |i: usize| self.recent.iter().map(|r| r[i]).sum::<f64>() / 3.0;
        let (now, well, above) = (mean(0), mean(1), mean(2));
        let ring = self.past.len() as u64;
        self.past[(self.seen % ring) as usize] = now;
        self.seen += 1;
        // mean over the ring without its GAP newest entries
        let newest: f64 = (0..GAP as u64).map(|i| self.past[((self.seen + ring - 1 - i) % ring) as usize]).sum();
        let before = ((self.past.iter().sum::<f64>() - newest) / BEFORE as f64).max(0.0);

        let level = db_power(4.0 * now); // a tone of amplitude A gives power A*A/4
        if self.active > 0 {
            self.active -= 1;
            if now < self.level_before * from_power_db(HOLD_DB) || level < FAINT_DB {
                self.active = 0;
            }
        }
        let density = |p: f64, b: &Band| p / b.noise;
        let peak = x.iter().fold(0.0f64, |m, v| m.max(v.abs()));
        let sudden = self.seen >= ring && now > before * from_power_db(RISE_DB); // the first 75 ms only fill the history
        let open = density(now, &self.below) > density(well, &self.well) * from_power_db(OPEN_DB);
        let ends = self.above.as_ref().is_none_or(|b| density(above, b) < density(now, &self.below) * from_power_db(CLIFF_DB));
        if self.active == 0 && sudden && open && ends && level > FAINT_DB && level > db(peak) + PEAK_DB {
            self.count += 1;
            self.level_before = before;
            self.active = (0.3 * 2.0 * self.edge_hz / (TAPS / LOOKS) as f64) as usize;
            return Some((true, level));
        }
        (self.active > 0).then_some((false, level))
    }
}

fn from_power_db(db: f64) -> f64 {
    10f64.powf(db / 10.0)
}

/// Counts incidents in one channel, at every rate, whatever the block sizes.
pub struct EdgeCounter {
    watches: Vec<Watch>,
    ring: Vec<f64>, // every sample stored twice, so that the newest `span` samples are always one slice
    span: usize,
    clock: u64,
}

impl EdgeCounter {
    /// Watches half the sample rate and, in files at 2x and more, the edges of all lower rates of both families:
    /// upsampled files keep the marks of the rate they came from. SOURCE: own | docs/dsp/source-care-notes.md "The counter"
    pub fn new(rate: u32) -> Self {
        let own = rate as f64 / 2.0;
        let mut edges = vec![own];
        let (_, times) = family(rate);
        let mut lower = times / 2;
        while lower >= 1 {
            for base in [22_050.0, 24_000.0] {
                let edge = base * lower as f64;
                if edge < own * 0.9 {
                    edges.push(edge);
                }
            }
            lower /= 2;
        }
        Self::with_edges(rate, &edges)
    }

    /// Watches only the given edges, Hz.
    pub fn with_edges(rate: u32, edges: &[f64]) -> Self {
        // SOURCE: own | docs/dsp/source-care-notes.md "Counter inputs". Bound the filter length and ensure a positive hop.
        let nyquist = rate as f64 / 2.0;
        let watches: Vec<Watch> = edges.iter().copied().filter(|&e| {
            e > 0.0 && e <= nyquist && e >= nyquist / 2048.0
        }).map(|e| Watch::new(rate, e)).collect();
        let span = watches.iter().map(|w| w.len).max().unwrap_or(1);
        EdgeCounter { watches, ring: vec![0.0; 2 * span], span, clock: 0 }
    }

    pub fn push(&mut self, mut x: &[f64], mut found: impl FnMut(Sight)) {
        while !x.is_empty() {
            let n = self.watches.iter().map(|w| w.due).min().unwrap_or(x.len()).min(x.len());
            for &v in &x[..n] {
                let at = (self.clock % self.span as u64) as usize;
                self.ring[at] = sane(v);
                self.ring[at + self.span] = sane(v);
                self.clock += 1;
            }
            x = &x[n..];
            let from = (self.clock % self.span as u64) as usize;
            for w in self.watches.iter_mut() {
                w.due -= n;
                if w.due == 0 {
                    w.due = w.hop;
                    if self.clock >= w.len as u64 {
                        if let Some((start, level_db)) = w.look(&self.ring[from..from + self.span]) {
                            let sample = self.clock - (w.len / 2 + w.hop) as u64;
                            found(Sight { sample, edge_hz: w.edge_hz, start, level_db });
                        }
                    }
                }
            }
        }
    }

    /// Incidents so far, per edge.
    pub fn counts(&self) -> impl Iterator<Item = (f64, u64)> + '_ {
        self.watches.iter().map(|w| (w.edge_hz, w.count))
    }

    /// Incidents at the busiest edge: the number to show. Above [`NEEDS_APODIZING`] per track, use an apodizing filter.
    pub fn total(&self) -> u64 {
        self.watches.iter().map(|w| w.count).max().unwrap_or(0)
    }

    /// Samples between a sound and the call that reports it, at most.
    pub fn latency(&self) -> usize {
        self.watches.iter().map(|w| w.len / 2 + 3 * w.hop).max().unwrap_or(0)
    }

    pub fn reset(&mut self) {
        self.ring.fill(0.0);
        self.clock = 0;
        self.watches.iter_mut().for_each(|w| w.reset());
    }
}

/// More incidents than this in one track: play it with an apodizing filter.
/// SOURCE: public | HQPlayer Desktop manual 6.3.0, pp. 27 and 57 ("higher than 10 during any single track")
pub const NEEDS_APODIZING: u64 = 10;
