// SPDX-License-Identifier: MIT
//! `speakers-30-timed` and `speakers-30-timed-room`: a stage with the time between the ears as round a sphere, paid for with the tone at the
//! sides. And the setup line `headphone-level-kept`: a correction that leaves the loudness of music as it is.
//!
//! Both are made equally loud for music on the average, and a guard sees to it that no sample passes full scale. It does not look between the
//! samples: a limiter belongs behind.

mod fit;
mod guard;
mod stage;

use crate::biquad::{Biquad, tidy};
use crate::correction::Measured;
use crate::delay::Delay;
use crate::host::MOST_SAMPLE;
use crate::{Result, clean, convolver_in_blocks, err, from_db};
use dsp_api::{About, Cost, Kind, LinkedProcess, Process, Registry};
use num_complex::Complex64 as C;
use std::f64::consts::TAU;
use std::path::PathBuf;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Stage {
    Off,
    Timed,
    TimedRoom,
}

fn offered(rate: u32) -> bool {
    (32_000..=1_536_000).contains(&rate)
}

/// How much a frequency counts for loudness, as power.
// SOURCE: public | ITU-R BS.1770-5, Annex 1, tables 1 and 2, at 48 kHz
fn k_power(hz: f64) -> f64 {
    let z = C::from_polar(1.0, -TAU * hz / 48_000.0);
    let shelf = (1.53512485958697 + z * (-2.69169618940638 + z * 1.19839281085285)) / (1.0 + z * (-1.69065929318241 + z * 0.73248077421585));
    let high = (1.0 - z) * (1.0 - z) / (1.0 + z * (-1.99004745483398 + z * 0.99007225036621));
    (shelf * high).norm_sqr()
}

/// Runs on a pair of channels: stage, correction, guard.
pub struct Timed {
    side: Option<Box<dyn Process>>,
    middle: Delay,
    room: Option<stage::Room>,
    sections: Vec<(Biquad, [[f64; 2]; 2])>,
    count: usize,
    gain: f64,
    guard: guard::Guard,
}

// SOURCE: own | the states of the sections are tidied this often, wherever the blocks begin; also the size of the work buffers
const CHUNK: usize = 256;

impl Timed {
    /// Measurements and target come from the same measuring head. Without measurements there is no correction, without a target
    /// they are taken as errors.
    pub fn new(rate: u32, stage: Stage, measured: &[Measured], target: Option<&Measured>) -> Result<Timed> {
        if !offered(rate) {
            return err("this part runs from 32 kHz to 1536 kHz");
        }
        let sections = fit::design(rate, measured, target)?;
        let filter = (stage != Stage::Off).then(|| stage::filter(rate));
        // Pink noise, half of its power shared by both channels: 3/4 of it is middle, 1/4 side.
        // SOURCE: own | music on the average; what other music does: docs/dsp/stage.md "Equally loud"
        let (mut before, mut after) = (0.0, 0.0);
        let top = 20_000f64.min(0.5 * rate as f64);
        for i in 0..512 {
            let hz = 20.0 * (top / 20.0).powf((i as f64 + 0.5) / 512.0);
            let side = filter.as_ref().map_or(1.0, |h| h.response(hz).norm_sqr());
            before += k_power(hz);
            after += k_power(hz) * fit::response(&sections, rate, hz).powi(2) * (0.75 + 0.25 * side);
        }
        let steps = (0..=1024).map(|i| if i == 0 { 0.0 } else { 10.0 * (rate as f64 / 20.0).powf(i as f64 / 1024.0) });
        let peak = steps.map(|hz| fit::response(&sections, rate, hz)).fold(0.0, f64::max);
        // SOURCE: own | 4 dB of boost are asked for, half a dB is left to the fit
        let gain = (before / after).sqrt().min(from_db(4.5) / peak);
        if !(0.001..=1000.0).contains(&gain) {
            return err("no level could be found for this correction");
        }
        // SOURCE: own | 12.5 ms at most: the wait for a block stays near the 6 ms that the filter needs itself
        let side = filter.map(|h| convolver_in_blocks(&h, rate as usize / 80)).transpose()?;
        Ok(Timed {
            middle: Delay::new(side.as_ref().map_or(0, |s| s.delay())),
            side,
            room: (stage == Stage::TimedRoom).then(|| stage::Room::new(rate)),
            sections: sections.into_iter().map(|s| (s, [[0.0; 2]; 2])).collect(),
            count: 0,
            gain,
            guard: guard::Guard::new(rate),
        })
    }

    /// All sections over both ears, as in [`Biquad::run`], two numbers at a time.
    fn correct(&mut self, ears: &mut [[f64; 2]]) {
        for (s, [u, v]) in &mut self.sections {
            let (mut a, mut b) = (*u, *v);
            for x in &mut *ears {
                for i in 0..2 {
                    let y = s.b0 * x[i] + a[i];
                    a[i] += s.b1 * x[i] - s.a1 * y + b[i];
                    b[i] += s.b2 * x[i] - s.a2 * y;
                    x[i] = y;
                }
            }
            (*u, *v) = (a, b);
        }
        self.count += ears.len();
        if self.count == CHUNK {
            self.count = 0;
            for (_, [u, v]) in &mut self.sections {
                for i in 0..2 {
                    let mut state = [u[i], v[i]];
                    tidy(&mut state);
                    [u[i], v[i]] = state;
                }
            }
        }
    }
}

impl LinkedProcess for Timed {
    fn process(&mut self, channels: &mut [&mut [f64]]) {
        let [left, right] = channels else { return channels.iter_mut().for_each(|x| x.fill(0.0)) };
        let (len, mut at) = (left.len().min(right.len()), 0);
        while at < len {
            let n = (CHUNK - self.count).min(len - at);
            let (l, r) = (&mut left[at..at + n], &mut right[at..at + n]);
            let (mut m, mut s, mut ears) = ([0.0; CHUNK], [0.0; CHUNK], [[0.0; 2]; CHUNK]);
            let sound = |x: f64| if x.abs() <= MOST_SAMPLE { 0.5 * clean(x) } else { 0.0 };
            for i in 0..n {
                let (x, y) = (sound(l[i]), sound(r[i]));
                (m[i], s[i]) = (x + y, x - y);
            }
            if let Some(side) = &mut self.side {
                side.process(&mut s[..n]);
                self.middle.process(&mut m[..n]);
            }
            for i in 0..n {
                let [a, b] = self.room.as_mut().map_or([0.0; 2], |room| room.next(s[i]));
                ears[i] = [m[i] + s[i] + a, m[i] - s[i] + b];
            }
            self.correct(&mut ears[..n]);
            for i in 0..n {
                [l[i], r[i]] = self.guard.push(self.gain * ears[i][0], self.gain * ears[i][1]);
            }
            at += n;
        }
    }
    fn reset(&mut self) {
        if let Some(side) = &mut self.side {
            side.reset();
        }
        self.middle.reset();
        if let Some(room) = &mut self.room {
            room.reset();
        }
        self.sections.iter_mut().for_each(|(_, state)| *state = [[0.0; 2]; 2]);
        self.count = 0;
        self.guard.reset();
    }
    fn delay(&self) -> usize {
        self.middle.delay() + self.guard.delay()
    }
}

/// The line `headphone-level-kept`, which is a whole setup.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct LevelKept {
    pub measured: Vec<PathBuf>,
    pub target: Option<PathBuf>,
    pub stage: Stage,
}

impl LevelKept {
    /// Reads the files, once.
    pub fn register(&self, registry: &mut Registry, name: &str, file: &str) -> Result<()> {
        let measured = self.measured.iter().map(|m| Measured::read(m)).collect::<Result<Vec<_>>>()?;
        let target = self.target.as_deref().map(Measured::read).transpose()?;
        let stage = self.stage;
        Timed::new(44_100, stage, &measured, target.as_ref())?;
        let with = match stage {
            Stage::Off => "",
            Stage::Timed => " Also the stage of speakers-30-timed.",
            Stage::TimedRoom => " Also the stage of speakers-30-timed-room.",
        };
        let text = format!("Your own setup from {file}; a headphone correction that keeps the loudness of music. The price: on loud masters its peaks are turned down for moments.{with} Put limiter-patient behind it.");
        add(registry, name, &text, move |rate| Timed::new(rate, stage, &measured, target.as_ref()));
        Ok(())
    }
}

fn add(registry: &mut Registry, name: &str, text: &str, make: impl Fn(u32) -> Result<Timed> + Send + Sync + 'static) {
    registry.add_linked_process(name, Arc::new(move |s| if s.channels == 2 { Some(Box::new(make(s.rate_hz).ok()?) as Box<dyn LinkedProcess>) } else { None }));
    registry.describe(Kind::Process, name, About::new(name, text, Cost::Low).offers(|_, rate| offered(rate)));
}

pub(crate) fn register(registry: &mut Registry) {
    let parts = [
        ("speakers-30-timed", Stage::Timed, "Like speakers-30, but the time between the ears is nearer to real loudspeakers. The price: an instrument on one side only gets up to 3.6 dB more around 2 kHz, and a voice in the middle is 0.4 dB softer. Put limiter-patient behind it."),
        ("speakers-30-timed-room", Stage::TimedRoom, "speakers-30-timed with three soft reflections of what is at the sides; the voice in the middle has none. The same price, and the time between the ears is a little less exact. Put limiter-patient behind it."),
    ];
    for (name, stage, text) in parts {
        add(registry, name, text, move |rate| Timed::new(rate, stage, &[], None));
    }
}
