// SPDX-License-Identifier: MIT
//! One channel from DSD to DSD through a new modulator: noise filter, change of rate, volume, limiter, modulator.

use crate::convert::{Width, plan};
use crate::filters::NoiseFilter;
use dsp_api::{Modulator, Process, Resampler};
use dsp_convolver::{Channel, Plan};
use dsp_from_dsd::bits::unpack;
use dsp_seam::{end_bytes, end_dsd};
use std::sync::Arc;

/// One byte of digital silence, 0110 1001. Its zeroth, first and second moments all vanish, so a stream may start or stop at any whole byte of it and leave almost nothing in the audio band.
// SOURCE: public | AKM, AK4493EQ data sheet 017012230-E-00, 2017, note 23: digital zero code pattern "01101001"
// SOURCE: own | the moments: docs/dsp/dsd-to-dsd-notes.md "Joining two bit streams"
pub const SILENCE: u8 = 0x69;

#[derive(Clone, Copy, Debug)]
pub struct Settings {
    pub source_hz: u32,
    pub output_hz: u32,
    pub filter: &'static NoiseFilter,
    pub width: Width,
    pub volume_db: f64,
    /// The most samples the filter may wait for before it gives output. `None`: what is fastest.
    pub max_block: Option<usize>,
}

impl Settings {
    pub fn new(source_hz: u32, output_hz: u32, filter: &'static NoiseFilter) -> Settings {
        Settings { source_hz, output_hz, filter, width: Width::Medium, volume_db: 0.0, max_block: None }
    }
}

/// Length of every fade and change of volume.
// SOURCE: own | docs/dsp/dsd-to-dsd-notes.md "Fades"
pub const FADE_SECONDS: f64 = 0.005;

/// Length of the bump that `nudge` adds.
// SOURCE: own | long enough to stay below -83 dB of full scale at DSD64: the same notes
pub const NUDGE_SECONDS: f64 = 0.010;

/// Bytes handled at a time; the size has no influence on the output.
const CHUNK: usize = 128;

/// Samples of silence fed at a time behind the music.
const ZEROS: usize = 1024;

/// A gain that moves to a new value along a smooth curve.
struct Gain { from: f64, to: f64, at: u32, ramp: u32 }

impl Gain {
    fn new(start: f64, hz: u32) -> Gain {
        let ramp = (FADE_SECONDS * hz as f64) as u32;
        Gain { from: start, to: start, at: ramp, ramp }
    }

    fn set(&mut self, target: f64) {
        if target != self.to && target.is_finite() {
            (self.from, self.to, self.at) = (self.value(), target, 0);
        }
    }

    fn jump(&mut self, value: f64) { (self.from, self.to, self.at) = (value, value, self.ramp); }

    fn settled(&self) -> bool { self.at == self.ramp }

    // SOURCE: common | cubic smoothstep, 3u² - 2u³
    fn value(&self) -> f64 {
        let u = self.at as f64 / self.ramp as f64;
        if self.settled() { self.to } else { self.from + (self.to - self.from) * u * u * (3.0 - 2.0 * u) }
    }

    fn process(&mut self, block: &mut [f64]) {
        let mut rest = block;
        while !self.settled() && !rest.is_empty() {
            self.at += 1;
            rest[0] *= self.value();
            rest = &mut rest[1..];
        }
        if self.to != 1.0 {
            rest.iter_mut().for_each(|x| *x *= self.to);
        }
    }
}

/// A flat bump with raised-cosine ends, spread over `length` samples.
struct Nudge { area: f64, at: u32, length: u32 }

impl Nudge {
    fn add_to(&mut self, block: &mut [f64]) {
        if self.at == self.length { return }
        // SOURCE: own | docs/dsp/dsd-to-dsd-notes.md "A quieter correction". Half-sample cosine ramps each sum to half their length.
        let rise = self.length / 10;
        let level = self.area / (self.length - rise) as f64;
        for x in block.iter_mut().take((self.length - self.at) as usize) {
            let edge = self.at.min(self.length - 1 - self.at);
            *x += if edge < rise {
                let angle = std::f64::consts::PI * (edge as f64 + 0.5) / rise as f64;
                level * 0.5 * (1.0 - angle.cos())
            } else {
                level
            };
            self.at += 1;
        }
    }
}

/// See the module. Output byte `m` belongs to the same moment of the music as input bit `8 m * source rate / output rate`: the delays of filter and modulator are taken off, that of a limiter is not.
pub struct Remodulator {
    source_hz: u32,
    fade: Gain,
    turn_after: Option<usize>,
    nudge: Nudge,
    plan: Arc<Plan>,
    channel: Channel,
    volume: Gain,
    limiter: Option<Box<dyn Process>>,
    modulator: Box<dyn Modulator>,
    look_ahead: usize,
    /// Bytes still to drop at the start, because the modulator gives them before the first of the music.
    early: usize,
    /// Input bytes and output bytes since the start.
    taken: u64,
    given: u64,
    ratio: (u32, u32),
    raw: [f64; CHUNK * 8],
    /// Decoded samples waiting for a group of eight.
    ready: Vec<f64>,
}

impl Remodulator {
    /// `look_ahead`: the bits, a multiple of 8, by which the modulator's output comes later than its input. `None` unless both rates are DSD rates. Starts paused, playing silence.
    pub fn new(settings: &Settings, modulator: Box<dyn Modulator>, look_ahead: usize) -> Option<Self> {
        let s = settings;
        let plan = plan(s.filter, s.width, s.source_hz, s.output_hz, s.max_block)?;
        let channel = plan.channel();
        Some(Remodulator {
            source_hz: s.source_hz,
            fade: Gain::new(0.0, s.source_hz),
            turn_after: None,
            nudge: Nudge { area: 0.0, at: 0, length: 0 },
            volume: Gain::new(10f64.powf(s.volume_db / 20.0), s.output_hz),
            limiter: None,
            raw: [0.0; CHUNK * 8],
            ready: Vec::with_capacity(channel.max_output(CHUNK * 8) + channel.max_flush() + ZEROS + 16),
            plan,
            channel,
            modulator,
            look_ahead,
            early: look_ahead / 8,
            taken: 0,
            given: 0,
            ratio: (s.source_hz, s.output_hz),
        })
    }

    /// Puts a limiter, or any other process at the output rate, between volume and modulator. In its input 1.0 is 50 % modulation.
    pub fn with_limiter(mut self, limiter: Box<dyn Process>) -> Self {
        self.limiter = Some(limiter);
        self
    }

    pub fn set_volume_db(&mut self, db: f64) { self.volume.set(10f64.powf(db / 20.0)); }

    /// Fades the music in from the next input byte on.
    pub fn play(&mut self) {
        self.turn_after = None;
        self.fade.set(1.0);
    }

    /// A track shorter than two fades, announced before its first byte.
    // SOURCE: own | docs/dsp/dsd-to-dsd-notes.md "Stops announced early". Use half the available bits on each side.
    pub(crate) fn short_track(&mut self, bytes: usize) {
        let half = 4 * bytes;
        self.fade.ramp = half as u32;
        self.turn_after = Some(half);
    }

    /// Starts at full level, for a source that is already playing.
    pub fn play_at_once(&mut self) { self.fade.jump(1.0); }

    /// Fades the music out. The modulator runs on, so the pause is live silence and not a pattern at which a DAC could mute.
    pub fn pause(&mut self) {
        self.turn_after = None;
        self.fade.set(0.0);
    }

    /// True once the input has no more influence: it may stop, or belong to another track.
    pub fn silent(&self) -> bool { self.fade.settled() && self.fade.to == 0.0 }

    /// True from `pause` until the next `play`.
    pub fn fading_out(&self) -> bool { self.turn_after.is_some() || self.fade.to == 0.0 }

    /// Adds a smooth bump of this area, in samples of full scale, to the next 10 ms of input: far below hearing, but enough to bring the running sum of the output to where another stream has it.
    pub fn nudge(&mut self, area: f64) {
        self.nudge = Nudge { area, at: 0, length: (NUDGE_SECONDS * self.source_hz as f64) as u32 };
    }

    /// Appends the output to `output`. How much comes per call varies, because the filter works in blocks. Nothing is allocated if `output` has room for `max_output`.
    pub fn process(&mut self, input: &[u8], output: &mut Vec<u8>) {
        for bytes in input.chunks(CHUNK) {
            let raw = &mut self.raw[..bytes.len() * 8];
            unpack(bytes, raw);
            // SOURCE: own | docs/dsp/dsd-to-dsd-notes.md "Stops announced early". The midpoint can fall inside a byte.
            if let Some(left) = self.turn_after {
                let n = left.min(raw.len());
                self.fade.process(&mut raw[..n]);
                if left == n {
                    self.turn_after = None;
                    self.fade.set(0.0);
                    self.fade.process(&mut raw[n..]);
                } else {
                    self.turn_after = Some(left - n);
                }
            } else {
                self.fade.process(raw);
            }
            self.nudge.add_to(raw);
            self.channel.process(raw, &mut self.ready);
            self.taken += bytes.len() as u64;
            self.modulate(output);
        }
    }

    /// The rest, up to the end of the last input byte. Without a limiter the stream then has exactly as many bytes as belong to its length. For another stream call `reset` after it.
    ///
    /// The bits stop at any point of their noise, which may be heard as a click if nothing of the same kind follows: for the end of the music there is [`end`](Remodulator::end).
    pub fn finish(&mut self, output: &mut Vec<u8>) {
        let owed = self.drain(output);
        output.truncate(output.len() - (self.given - owed) as usize);
        self.given = owed;
    }

    /// The rest, and some 15 ms of live silence, so that the change to the pattern [`SILENCE`] is not heard. Let the music fade out before it, with [`pause`](Remodulator::pause). Then all is as after `reset`.
    /// Nothing is allocated if `output` has room for `max_end`.
    pub fn end(&mut self, output: &mut Vec<u8>) {
        self.drain(output);
        // The quiet end wants the music out and 2048 samples of silence behind it.
        // SOURCE: own | docs/dsp/chain-changes.md "The end of a DSD stream"
        for _ in 0..2048 / ZEROS {
            self.feed_zeros(output);
        }
        let start = output.len();
        output.resize(start + end_bytes(self.ratio.1), SILENCE);
        end_dsd(&mut *self.modulator, self.ratio.1, &mut output[start..]);
        self.reset();
    }

    /// Everything up to the last sample of the music, and what comes with it. Returns how much belongs to the music.
    fn drain(&mut self, output: &mut Vec<u8>) -> u64 {
        let (source, out) = self.ratio;
        let owed = (self.taken as u128 * out as u128).div_ceil(source as u128) as u64 + self.limiter.as_ref().map_or(0, |l| l.delay()).div_ceil(8) as u64;
        self.channel.flush(&mut self.ready);
        self.modulate(output);
        while self.given < owed {
            self.feed_zeros(output);
        }
        owed
    }

    fn feed_zeros(&mut self, output: &mut Vec<u8>) {
        self.ready.resize((self.ready.len() + ZEROS).next_multiple_of(8), 0.0);
        self.modulate(output);
    }

    fn modulate(&mut self, output: &mut Vec<u8>) {
        let bytes = self.ready.len() / 8;
        let samples = &mut self.ready[..bytes * 8];
        self.volume.process(samples);
        if let Some(limiter) = &mut self.limiter {
            limiter.process(samples);
        }
        let start = output.len();
        output.resize(start + bytes, 0);
        self.modulator.process(samples, &mut output[start..]);
        self.ready.drain(..bytes * 8);
        let drop = self.early.min(bytes);
        output.drain(start..start + drop);
        self.early -= drop;
        self.given += (bytes - drop) as u64;
    }

    /// As new: paused and silent. The volume stays.
    pub fn reset(&mut self) {
        self.fade = Gain::new(0.0, self.source_hz);
        self.turn_after = None;
        self.nudge.length = 0;
        self.nudge.at = 0;
        self.channel.reset();
        self.volume.jump(self.volume.to);
        if let Some(limiter) = &mut self.limiter {
            limiter.reset();
        }
        self.modulator.reset();
        self.early = self.look_ahead / 8;
        (self.taken, self.given) = (0, 0);
        self.ready.clear();
    }

    /// Room that `output` needs for `process` not to allocate.
    pub fn max_output(&self, input_bytes: usize) -> usize {
        self.channel.max_output(input_bytes * 8) / 8 + 2
    }

    /// Room that `output` needs for `end` not to allocate.
    pub fn max_end(&self) -> usize {
        (self.channel.max_flush() + self.look_ahead + self.limiter.as_ref().map_or(0, |l| l.delay()) + 4 * ZEROS) / 8 + end_bytes(self.ratio.1)
    }

    /// Input that was clipped, and times the loop had to start afresh, as the modulator counts them.
    pub fn overloads(&self) -> u64 { self.modulator.overloads() }

    /// The most output bits that are ever missing against the input, for equal rates. Found by trying, on silence.
    pub(crate) fn longest_wait(&self) -> usize {
        let mut channel = self.plan.channel();
        let (mut out, mut given, mut longest) = (Vec::with_capacity(channel.max_output(8)), 0, 0);
        for k in 1..=1 << 14 {
            channel.process(&[0.0; 8], &mut out);
            given += out.len();
            out.clear();
            longest = longest.max(8 * k - given);
        }
        longest + self.look_ahead
    }
}
