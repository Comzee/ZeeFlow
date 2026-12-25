// SPDX-License-Identifier: MIT
//! One channel of the volume with the two ways beside it.

use crate::curve::{Curve, ONCE, OnePole};
use dsp_api::{Level, Loudest, VolumeStage};
use dsp_level::volume::{RAMP_SECONDS, remaining};

/// As in `dsp_level::volume`: a change takes 100 ms, and a new one may start eight times in that. The plain way is that volume, bit for bit.
const OVERLAP: usize = 8;
/// Samples worked on at a time; no effect on the result.
const CHUNK: usize = 64;
/// What is taken in at most: 12 dB over full scale, more than any filter ahead makes of music. A damaged sample of 1e300 would otherwise come
/// out at full scale whatever the volume, and ring in the slow filter for seconds.
const MOST: f64 = 4.0;
/// A filter's memory below this is nothing. It would get slow long before it gets to zero.
const NOTHING: f64 = 1e-60;

type Gains = [f64; 3];

#[derive(Clone, Copy, Default)]
struct Move {
    step: Gains,
    age: u64,
}

/// See the crate's page. Every change of the three gains is `target - sum(step x remaining)` over the changes under way: always a mean of gains
/// that were asked for, with weights that add up to 1, so what holds for each of them (their weighted sum is under the ceiling) holds in between.
pub struct Stage {
    curve: Curve,
    wanted: Gains,
    target: Gains,
    moves: [Move; OVERLAP],
    active: usize,
    length: u64,
    spacing: u64,
    since_move: u64,
    /// Of the low filter, and of the two that make the upper way.
    memory: [f64; 3],
    /// Samples since the filters' memory was last looked through for remains too small to matter.
    filtered: usize,
}

impl Stage {
    /// Silent until it is given a level.
    pub fn new(rate_hz: u32) -> Stage {
        let length = ((rate_hz as f64 * RAMP_SECONDS) as u64).max(OVERLAP as u64);
        Stage {
            curve: Curve::new(rate_hz),
            wanted: [0.0; 3],
            target: [0.0; 3],
            moves: Default::default(),
            active: 0,
            length,
            spacing: length.div_ceil(OVERLAP as u64),
            since_move: u64::MAX,
            memory: [0.0; 3],
            filtered: 0,
        }
    }

    fn arrive(&mut self) {
        self.target = self.wanted;
        self.active = 0;
        self.since_move = u64::MAX;
    }

    /// The gains of the next sample.
    fn next(&self) -> Gains {
        let mut g = self.target;
        for m in &self.moves[..self.active] {
            let rest = remaining((m.age + 1) as f64 / self.length as f64);
            g.iter_mut().zip(m.step).for_each(|(g, step)| *g -= step * rest);
        }
        g
    }

    #[inline(always)]
    fn loudest(&self, g: Gains) -> Loudest {
        let [_, _, high] = self.curve.absolute_sums();
        Loudest { gain: g[0], most: g[0] + g[1] + g[2] * high }
    }

    /// The ways through the filters. They run at any volume, so that they know the music when they are needed.
    #[inline(always)]
    fn filter(&mut self, x: &[f64], low: &mut [f64], high: &mut [f64]) {
        let (l, h) = (self.curve.low, self.curve.high);
        let [mut a, mut b, mut c] = self.memory;
        for ((x, low), high) in x.iter().zip(low).zip(high) {
            let x = tame(*x);
            *low = pass(l, x, &mut a);
            let once = x - pass(h, x, &mut b);
            *high = (1.0 + ONCE) * once - pass(h, once, &mut c);
        }
        self.memory = [a, b, c];
        // At places that do not depend on how the music is cut into blocks.
        self.filtered = (self.filtered + x.len()) % CHUNK;
        if self.filtered == 0 {
            self.memory.iter_mut().filter(|m| m.abs() < NOTHING).for_each(|m| *m = 0.0);
        }
    }
}

/// y = b0 x + b1 x[-1] + p y[-1], with memory = b1 x + p y written without y, so that one sample waits for the last one's memory only.
#[inline(always)]
fn pass(f: OnePole, x: f64, memory: &mut f64) -> f64 {
    let y = f.b0 * x + *memory;
    *memory = f.p * *memory + (f.b1 + f.p * f.b0) * x;
    y
}

#[inline(always)]
fn tame(x: f64) -> f64 {
    if x.abs() <= f64::MAX { x.clamp(-MOST, MOST) } else { 0.0 }
}

impl VolumeStage for Stage {
    fn set(&mut self, level: Level) {
        if level.volume_db.is_finite() || level.volume_db == f64::NEG_INFINITY {
            self.wanted = self.curve.gains(level);
        }
    }

    fn jump(&mut self, level: Level) {
        self.set(level);
        self.arrive();
    }

    fn process(&mut self, block: &mut [f64]) -> Loudest {
        let mut loudest = Loudest::default();
        let mut left = block;
        let (mut low, mut high) = ([0.0; CHUNK], [0.0; CHUNK]);
        while !left.is_empty() {
            if self.wanted != self.target && self.since_move >= self.spacing {
                self.moves[self.active] = Move { step: std::array::from_fn(|k| self.wanted[k] - self.target[k]), age: 0 };
                self.active += 1;
                self.target = self.wanted;
                self.since_move = 0;
            }
            let mut n = left.len().min(CHUNK - self.filtered);
            if self.active > 0 {
                n = n.min((self.length - self.moves[0].age) as usize);
            }
            if self.since_move < self.spacing {
                n = n.min((self.spacing - self.since_move) as usize);
            }
            let (now, later) = left.split_at_mut(n);
            left = later;
            self.filter(now, &mut low[..n], &mut high[..n]);

            let [g, a, b] = self.target;
            if self.active > 0 {
                let mut gains = [[g; CHUNK], [a; CHUNK], [b; CHUNK]];
                let per_sample = 1.0 / self.length as f64;
                for m in &mut self.moves[..self.active] {
                    let age = m.age as f64;
                    let mut rest = [0.0; CHUNK];
                    for (i, r) in rest[..n].iter_mut().enumerate() {
                        *r = remaining((age + (i as u32 + 1) as f64) * per_sample);
                    }
                    for (way, step) in gains.iter_mut().zip(m.step) {
                        way[..n].iter_mut().zip(&rest).for_each(|(g, r)| *g -= step * r);
                    }
                    m.age += n as u64;
                }
                for (i, x) in now.iter_mut().enumerate() {
                    *x = tame(*x) * gains[0][i] + gains[1][i] * low[i] + gains[2][i] * high[i];
                    loudest = loudest.or(self.loudest([gains[0][i], gains[1][i], gains[2][i]]));
                }
                if self.moves[0].age >= self.length {
                    self.moves.copy_within(1.., 0);
                    self.active -= 1;
                }
            } else {
                loudest = loudest.or(self.loudest(self.target));
                if (a, b) == (0.0, 0.0) {
                    now.iter_mut().for_each(|x| *x = tame(*x) * g);
                } else {
                    for (i, x) in now.iter_mut().enumerate() {
                        *x = tame(*x) * g + a * low[i] + b * high[i];
                    }
                }
            }
            self.since_move = self.since_move.saturating_add(n as u64);
        }
        loudest
    }

    fn reset(&mut self) {
        self.arrive();
        self.memory = [0.0; 3];
    }

    fn now(&self) -> Loudest {
        self.loudest(self.next())
    }

    fn coming(&self) -> Loudest {
        // A mean of the levels it still comes from and goes to is never over the highest of them.
        let mut level = self.target;
        let mut loudest = self.now().or(self.loudest(self.wanted)).or(self.loudest(level));
        for m in self.moves[..self.active].iter().rev() {
            level.iter_mut().zip(m.step).for_each(|(g, step)| *g -= step);
            loudest = loudest.or(self.loudest(level));
        }
        loudest
    }

    fn is_plain(&self) -> bool {
        self.active == 0 && self.wanted == self.target && self.target[1] == 0.0 && self.target[2] == 0.0
    }

    /// 30 Hz has died away by 160 dB.
    fn tail_s(&self) -> f64 {
        0.1
    }
}
