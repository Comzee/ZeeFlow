// SPDX-License-Identifier: MIT
//! Bit-perfect pass-through that can still start, pause, seek and change track without clicks.
//!
//! A one-bit stream cannot simply be cut: its shaping noise is only quiet as long as nothing interrupts it. So every join is made in two moves. A remodulated copy of the same
//! music, running beside the original, does the fading. And the step from the original to the copy, or back, is taken at an instant when the difference between the two streams
//! so far holds almost nothing in the audio band ([`QuietSwitch`]). Between joins every source bit comes out unchanged.

use crate::filters;
use crate::remodulator::{FADE_SECONDS, NUDGE_SECONDS, Remodulator, SILENCE, Settings};
use crate::switch::{Found, QuietSwitch};
use dsp_api::Modulator;
use std::collections::VecDeque;

/// Level at which PCM should be played by a host that passes DSD through untouched, so that both sound about equally loud.
// SOURCE: public | "Enabling DirectSDM will disable volume control and set PCM volume to fixed -3 dBFS", HQPlayer Desktop User Manual 6.3.0, section 4.5
pub const PCM_LEVEL_DB: f64 = -3.0;

/// Time in which the limit of a search rises from −100 to −70 dB: under music and, much shorter, before the first note.
// SOURCE: own | docs/dsp/dsd-to-dsd-notes.md "Joining two bit streams"
const SEARCH_SECONDS: f64 = 0.030;
const FIRST_SEARCH_SECONDS: f64 = 0.001;
/// Samples the copy's filter may wait for.
// SOURCE: own | the same notes
const COPY_BLOCK: usize = 4096;
/// Shortest latency: room for the first switch at any rate.
// SOURCE: own | the same notes
const LATENCY_SECONDS: f64 = 0.003;

/// What is being played at this moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Playing { Silence, Copy, Original }

/// One channel of pass-through. Starts silent.
pub struct DirectPath {
    copy: Remodulator,
    copy_runs: bool,
    /// The original, waiting for its copy.
    ring: Vec<u8>,
    at: usize,
    fresh: Vec<u8>,
    copied: VecDeque<u8>,
    playing: Playing,
    wanted: bool,
    /// Bytes of programme still to come after `stop_after`.
    remaining: usize,
    /// Bytes until the streams can be compared: a fade, or the start of the copy, is still passing through the output.
    waiting: usize,
    switch: QuietSwitch,
    searching: bool,
    hz: u32,
}

impl DirectPath {
    /// `modulator` makes the copy; it runs only around joins. It must have a noise zero at 0 Hz, as all of ours have, and take the loudest peaks of the source: on an SACD
    /// up to 1.43. `look_ahead`: the bits by which its output comes later than its input. `None` unless `hz` is a DSD rate.
    pub fn new(hz: u32, modulator: Box<dyn Modulator>, look_ahead: usize) -> Option<Self> {
        // The copy has to equal the original in the audio band, with no more noise than necessary.
        // SOURCE: own | `band` for the copy: docs/dsp/dsd-to-dsd-notes.md "Joining two bit streams"
        let settings = Settings { max_block: Some(COPY_BLOCK), ..Settings::new(hz, hz, filters::by_name("band")?) };
        let copy = Remodulator::new(&settings, modulator, look_ahead)?;
        let latency = (copy.longest_wait() / 8 + 1).max((LATENCY_SECONDS * hz as f64 / 8.0) as usize);
        Some(DirectPath {
            ring: vec![SILENCE; latency],
            at: 0,
            fresh: Vec::with_capacity(copy.max_output(1)),
            copied: VecDeque::with_capacity(latency + copy.max_output(1)),
            copy,
            copy_runs: false,
            playing: Playing::Silence,
            wanted: false,
            remaining: 0,
            waiting: 0,
            switch: QuietSwitch::new(hz),
            searching: false,
            hz,
        })
    }

    /// Constant delay from input to output, in bytes.
    pub fn latency(&self) -> usize { self.ring.len() }

    /// Give `stop_after` at least this many bytes and the fade ends exactly with the programme.
    pub fn notice(&self) -> usize {
        self.ring.len() + self.bytes(2.0 * QuietSwitch::SETTLE_SECONDS + NUDGE_SECONDS + SEARCH_SECONDS + FADE_SECONDS) + 4
    }

    fn bytes(&self, seconds: f64) -> usize { (seconds * self.hz as f64 / 8.0).ceil() as usize }
    fn fade_bytes(&self) -> usize { self.bytes(FADE_SECONDS) }

    /// Fades in; the next input byte is the first of the programme.
    pub fn play(&mut self) {
        if self.wanted {
            return;
        }
        (self.wanted, self.searching) = (true, false);
        match self.playing {
            Playing::Silence => self.start_copy(false),
            Playing::Copy => {}
            Playing::Original => return self.copy_runs = false,
        }
        self.copy.play();
        self.waiting = self.ring.len() + self.fade_bytes();
    }

    /// Fades out so that the fade ends `bytes` further into the programme, or as soon as possible after that. Keep feeding
    /// the programme until `silent` says it is no longer needed.
    pub fn stop_after(&mut self, bytes: usize) {
        if !self.wanted {
            return;
        }
        (self.wanted, self.searching, self.remaining) = (false, false, bytes);
        match self.playing {
            // Not a note has been heard yet.
            Playing::Silence => self.back_to_silence(),
            Playing::Copy => {}
            Playing::Original => {
                self.start_copy(true);
                self.waiting = self.bytes(QuietSwitch::SETTLE_SECONDS);
            }
        }
    }

    pub fn pause(&mut self) { self.stop_after(0); }

    /// True while the silence pattern is played and the input is ignored.
    pub fn silent(&self) -> bool { self.playing == Playing::Silence && !self.wanted }

    pub fn playing(&self) -> Playing { self.playing }

    /// Overloads of the copy's modulator since the last join began. If this is not 0, the copy was not the same music, and the join may have been heard.
    pub fn copy_overloads(&self) -> u64 { self.copy.overloads() }

    /// Starts the modulated copy on the bytes that are waiting in the ring, so that it is in step with the output at once.
    fn start_copy(&mut self, audible: bool) {
        self.copy.reset();
        if audible {
            self.copy.play_at_once();
        }
        self.copied.clear();
        self.copy_runs = true;
        for i in 0..self.ring.len() {
            self.feed_copy(self.ring[(self.at + i) % self.ring.len()]);
        }
    }

    fn feed_copy(&mut self, byte: u8) {
        self.fresh.clear();
        self.copy.process(&[byte], &mut self.fresh);
        self.copied.extend(&self.fresh);
    }

    /// As many bytes out as in.
    pub fn process(&mut self, block: &mut [u8]) {
        for byte in block {
            *byte = self.step(if self.silent() { SILENCE } else { *byte });
        }
    }

    fn step(&mut self, input: u8) -> u8 {
        let original = std::mem::replace(&mut self.ring[self.at], input);
        self.at = (self.at + 1) % self.ring.len();
        if !self.copy_runs {
            return original;
        }

        let fade = self.fade_bytes();
        if self.playing == Playing::Copy && !self.wanted && !self.copy.fading_out() && self.remaining <= fade {
            self.copy.pause();
            self.waiting = self.ring.len() + fade;
        }
        self.remaining = self.remaining.saturating_sub(1);
        self.waiting = self.waiting.saturating_sub(1);
        self.feed_copy(input);
        let copy = self.copied.pop_front().unwrap_or(SILENCE);

        let (now, next, partner) = match self.playing {
            Playing::Silence => (SILENCE, copy, Playing::Copy),
            Playing::Original if self.waiting > 0 => return original,
            Playing::Original => (original, copy, Playing::Copy),
            Playing::Copy if self.waiting > 0 || !self.wanted && !self.copy.silent() => return copy,
            Playing::Copy if self.wanted => (copy, original, Playing::Original),
            Playing::Copy => (copy, SILENCE, Playing::Silence),
        };
        if !self.searching {
            self.searching = true;
            // Out of silence both streams start from nothing, and the switch must come before the first note.
            match self.playing {
                Playing::Silence => self.switch.begin(FIRST_SEARCH_SECONDS, None),
                _ => self.switch.begin(SEARCH_SECONDS, Some((self.ring.len() + self.bytes(NUDGE_SECONDS)) * 8)),
            }
        }
        let (byte, found) = self.switch.step(now, next);
        match found {
            Found::Nothing => {}
            Found::Offset(area) => self.copy.nudge(if self.playing == Playing::Copy { area } else { -area }),
            Found::Instant => {
                (self.playing, self.searching) = (partner, false);
                match partner {
                    Playing::Silence => self.back_to_silence(),
                    Playing::Copy => {}
                    Playing::Original => self.copy_runs = false,
                }
            }
        }
        byte
    }

    fn back_to_silence(&mut self) {
        self.copy_runs = false;
        self.ring.fill(SILENCE);
    }

    /// Back to silence at once, for a new stream.
    pub fn reset(&mut self) {
        self.back_to_silence();
        self.copy.reset();
        self.copied.clear();
        (self.at, self.playing, self.wanted, self.remaining, self.waiting, self.searching) = (0, Playing::Silence, false, 0, 0, false);
    }
}
