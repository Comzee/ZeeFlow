// SPDX-License-Identifier: MIT
//! A stage in front of the listener: each ear gets what two loudspeakers 30 degrees to each side would give it, as far as that is possible
//! without changing the voice in the middle.
//!
//! The middle, (left + right) / 2, passes untouched. Only the side, (left - right) / 2, goes through a filter H. A sound on the left alone
//! then reaches the near ear as (1 + H) / 2 and the far ear as (1 - H) / 2, so H alone decides level and time difference between the ears and the
//! tone at the sides. H was found by weighing the three in just noticeable differences: `design/stage_bound.py`, `design/stage_fit.py`.
//!
//! [`StageSpec::room`] adds a few reflections, each side answering the other, once turned round: the ears differ from moment to moment, as in a
//! room, while both together keep the tone of a voice in the middle.

use crate::biquad::{Biquad, Cascade, Point};
use crate::delay::Delay;
use crate::section::{Curve, Section, Shape};
use crate::{Result, clean, err, to_db};
use dsp_api::Process;
use num_complex::Complex64 as C;
use std::f64::consts::TAU;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StageSpec {
    /// 1: the ears differ as before loudspeakers; 0: plain stereo; the middle stays as it is at any value.
    pub strength: f64,
    /// Five soft reflections.
    pub room: bool,
}

impl Default for StageSpec {
    fn default() -> Self {
        StageSpec { strength: 1.0, room: false }
    }
}

/// How long the middle waits, in seconds, so that the first section of the side can look ahead. No causal filter gives the ears the time
/// difference of the bass and the level difference of the treble at once.
// SOURCE: own | design/stage_fit.py sections=3 limit=3.0 seed=3; docs/dsp/stage-notes.md "The filter of the side"
const WAIT: f64 = 347.063070197e-6;

const fn section(num: [f64; 3], q: f64, hz: f64) -> Section {
    Section { shape: Shape::Analog { num, den: [1.0, 1.0 / q, 1.0], hz }, keep_phase: false }
}
/// Hears the side at once.
// SOURCE: own | design/stage_fit.py, as above
const AHEAD: Section = section([0.014057124, -0.017437932, 1.508563131], 0.574003810, 500.369786);
/// Hear it when the middle comes.
// SOURCE: own | design/stage_fit.py, as above
const WITH: [Section; 2] = [section([3.81438064, 1.637323661, 0.580054904], 0.200580269, 3547.498474), section([0.268431695, 1.740288363, -2.515446721], 0.862147811, 1122.163577)];

/// The reflections: seconds and factors, and the band they have. Walls pass the bass, soft things take the treble.
// SOURCE: own | design/room_design.py k=5 seed=2; docs/dsp/stage-notes.md "The room"
const REFLECTIONS: [(f64, f64); 5] = [(7.048e-3, -0.0730), (8.070e-3, -0.0762), (8.375e-3, 0.0636), (9.106e-3, -0.0843), (13.001e-3, -0.0749)];
const ROOM_FROM_HZ: f64 = 250.0;
const ROOM_TO_HZ: f64 = 7000.0;
fn room_sections() -> [Section; 2] {
    // SOURCE: common | two poles and two zeros at 0 Hz (each a first-order high-pass), one pole for the treble
    let low = Section { shape: Shape::Analog { num: [1.0, 0.0, 0.0], den: [1.0, 2.0, 1.0], hz: ROOM_FROM_HZ }, keep_phase: false };
    let high = Section { shape: Shape::Analog { num: [0.0, 0.0, 1.0], den: [0.0, 1.0, 1.0], hz: ROOM_TO_HZ }, keep_phase: false };
    [low, high]
}

impl StageSpec {
    pub(crate) fn check(&self) -> Result<()> {
        if (0.0..=1.0).contains(&self.strength) { Ok(()) } else { err("the strength of a stage is 0 to 1") }
    }

    /// The filter of the side as designed, re the middle.
    pub fn side(&self, hz: f64) -> C {
        let h = C::from_polar(1.0, TAU * hz * WAIT) * AHEAD.analog(hz) + WITH.iter().map(|s| s.analog(hz)).product::<C>();
        1.0 + self.strength * (h - 1.0)
    }

    /// What the left ear gets from the left and from the right channel, and the right ear from the same two, as designed.
    pub fn ears(&self, hz: f64) -> [[C; 2]; 2] {
        let h = self.side(hz);
        let (near, far) = (0.5 * (1.0 + h), 0.5 * (1.0 - h));
        if !self.room {
            return [[near, far], [far, near]];
        }
        let band: C = room_sections().iter().map(|s| s.analog(hz)).product();
        let e = band * REFLECTIONS.iter().map(|(t, g)| C::from_polar(*g, -TAU * hz * t)).sum::<C>();
        [[near + e * far, far + e * near], [far - e * near, near - e * far]]
    }

    /// The most a steady tone can gain, in dB, whatever the phase between the channels. It takes two full-scale tones a quarter turn apart;
    /// music does not come near: docs/dsp/stage.md.
    // SOURCE: common | triangle inequality at each frequency
    pub fn reach_db(&self) -> f64 {
        let most = (0..2000).map(|i| self.ears(10.0 * 4000f64.powf(i as f64 / 1999.0))).flatten().map(|[a, b]| a.norm() + b.norm()).fold(1.0, f64::max);
        to_db(most)
    }
}

/// Runs on a pair of channels.
pub struct Stage {
    strength: f64,
    ahead: Cascade,
    with: Cascade,
    wait: [Delay; 2], // middle, and side, which is one sample earlier
    last: f64,        // the side's sample before
    room: Option<Room>,
    delay: usize,
}

// SOURCE: own | size of the work buffers on the stack; no effect on the sound
const CHUNK: usize = 64;

impl Stage {
    pub fn new(spec: StageSpec, rate: u32) -> Result<Stage> {
        spec.check()?;
        // Sections have the level of their analog curves at every rate, but come late by up to a tenth of a sample, and here two paths are added.
        // Both look ahead a little further than they need, and an all-pass takes back the rest: `at` is where the phase then fits.
        // SOURCE: common | first-order all-pass (Thiran): a delay of 0.5 to 1.5 samples keeps its pole far from the circle
        // SOURCE: own | docs/dsp/stage-notes.md "At low rates": at 44.1 kHz the ears are off by 1.5 dB at 10 kHz without this, by 0.5 dB with it
        let path = |sections: &[Section], early: f64, at: f64| -> Result<Vec<Biquad>> {
            let mut made = sections.iter().map(|s| s.design(rate as f64, Curve::Analog)).collect::<Result<Vec<_>>>()?.concat();
            let w = TAU * at / rate as f64;
            let point = Point::new(w);
            let phase = sections.iter().map(|s| s.analog(at)).product::<C>() / made.iter().map(|b| b.at(&point)).product::<C>();
            let rest = early - phase.arg() / w;
            let a = (1.0 - rest) / (1.0 + rest);
            made.push(Biquad::from_z([a, 1.0, 0.0], [1.0, a, 0.0]));
            Ok(made)
        };
        let wanted = WAIT * rate as f64;
        let delay = (wanted + 0.7).ceil() as usize;
        let ahead = path(&[AHEAD], delay as f64 - wanted, 500.0f64.min(0.1 * rate as f64))?;
        let with = path(&WITH, 1.0, 8000.0f64.min(0.2 * rate as f64))?;
        Ok(Stage {
            strength: spec.strength,
            ahead: Cascade::new(ahead),
            with: Cascade::new(with),
            wait: [Delay::new(delay), Delay::new(delay - 1)],
            last: 0.0,
            room: spec.room.then(|| Room::new(rate)).transpose()?,
            delay,
        })
    }

    pub fn delay(&self) -> usize {
        self.delay
    }

    pub fn process(&mut self, left: &mut [f64], right: &mut [f64]) {
        for (l, r) in left.chunks_mut(CHUNK).zip(right.chunks_mut(CHUNK)) {
            // Two slices of one length; should they differ, what has no partner stays as it is.
            let n = l.len().min(r.len());
            let (l, r) = (&mut l[..n], &mut r[..n]);
            let (mut m, mut s, mut a, mut b) = ([0.0; CHUNK], [0.0; CHUNK], [0.0; CHUNK], [0.0; CHUNK]);
            let (m, s, a, b) = (&mut m[..n], &mut s[..n], &mut a[..n], &mut b[..n]);
            for i in 0..n {
                let (x, y) = (0.5 * clean(l[i]), 0.5 * clean(r[i]));
                (m[i], s[i]) = (x + y, x - y);
            }
            a.copy_from_slice(s);
            self.ahead.process_side_by_side(a);
            self.wait[0].process(m);
            self.wait[1].process(s);
            b.copy_from_slice(s);
            self.with.process_side_by_side(b);
            for i in 0..n {
                let side = self.strength * (a[i] + b[i]) + (1.0 - self.strength) * self.last;
                self.last = s[i];
                (l[i], r[i]) = (m[i] + side, m[i] - side);
            }
            if let Some(room) = &mut self.room {
                room.process(l, r);
            }
        }
    }

    pub fn reset(&mut self) {
        self.ahead.reset();
        self.with.reset();
        self.wait.iter_mut().for_each(|d| d.reset());
        self.last = 0.0;
        if let Some(room) = &mut self.room {
            room.reset();
        }
    }
}

/// Left + E right, right - E left. For a sound that is in step at both ears, with real factors a and b, |a + E b|^2 + |b - E a|^2 = (a^2 + b^2)(1 + |E|^2):
/// there the two ears together have no comb, whatever E is. Out of step, as at the sides, a part of 4 Im(E) Im(a* b) remains.
// SOURCE: own | docs/dsp/stage-notes.md "The room"; its ancestor is H. Lauridsen's echo that is turned round for one of two loudspeakers (1954)
struct Room {
    band: [Cascade; 2],
    past: [Vec<f64>; 2], // rings of a power of two
    at: usize,
    taps: [(usize, f64); REFLECTIONS.len()],
}

impl Room {
    fn new(rate: u32) -> Result<Room> {
        let band = room_sections().iter().map(|s| s.design(rate as f64, Curve::Analog)).collect::<Result<Vec<_>>>()?.concat();
        let taps = REFLECTIONS.map(|(t, g)| ((t * rate as f64).round() as usize, g));
        let size = (taps.iter().map(|t| t.0).max().unwrap_or(0) + CHUNK).next_power_of_two();
        Ok(Room { band: [Cascade::new(band.clone()), Cascade::new(band)], past: [vec![0.0; size], vec![0.0; size]], at: 0, taps })
    }

    /// At most [`CHUNK`] samples.
    fn process(&mut self, left: &mut [f64], right: &mut [f64]) {
        let (n, mask) = (left.len(), self.past[0].len() - 1);
        for ((band, past), x) in self.band.iter_mut().zip(&mut self.past).zip([&*left, &*right]) {
            let mut y = [0.0; CHUNK];
            y[..n].copy_from_slice(x);
            band.process_side_by_side(&mut y[..n]);
            for (i, y) in y[..n].iter().enumerate() {
                past[(self.at + i) & mask] = *y;
            }
        }
        for (late, g) in self.taps {
            let from = self.at.wrapping_sub(late);
            for i in 0..n {
                let k = from.wrapping_add(i) & mask;
                left[i] += g * self.past[1][k];
                right[i] -= g * self.past[0][k];
            }
        }
        self.at = (self.at + n) & mask;
    }

    fn reset(&mut self) {
        self.band.iter_mut().for_each(|b| b.reset());
        self.past.iter_mut().for_each(|p| p.fill(0.0));
        self.at = 0;
    }
}
