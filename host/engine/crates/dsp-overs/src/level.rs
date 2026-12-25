// SPDX-License-Identifier: MIT
//! The part that turns the music down where moving its peaks is not enough: how far, for how long, and along which curve.

/// How fast a busy spell is forgotten against how fast it grew, and how far past 0 dB the way back aims, so that it arrives.
// SOURCE: own | docs/dsp/level-notes.md "The limiter study", the rules of limiter-patient
const FORGET: f64 = 0.1;
const RELEASE_PAST_DB: f64 = 0.01;
/// Down by so much or less, the level waits for the whole of the shortest hold: a level that is down is hard to hear, one that moves is not. Twice as
/// deep, an eighth as long: music does not ask for that, and a lone broken sample, up to 36 dB over, must not take the next seconds with it.
// SOURCE: own | docs/dsp/overs-notes.md "Hold and return"
const SHALLOW_DB: f64 = 4.0;

pub fn db_to_gain(db: f64) -> f64 { 10f64.powf(db / 20.0) }
pub fn gain_to_db(gain: f64) -> f64 { 20.0 * gain.log10() }

/// How far the level is down, in dB, decided once per step.
pub struct Level {
    hold: (f64, f64),
    pub db: f64,
    busy: f64,
    patience: f64,
    wait: f64,
}

impl Level {
    /// `hold`: shortest and longest, in steps.
    pub fn new(hold: (f64, f64)) -> Level {
        // What is no number becomes the shortest there is.
        let least = hold.0.max(1.0);
        Level { hold: (least, hold.1.max(least).min(1e12)), db: 0.0, busy: 0.0, patience: 1.0, wait: 0.0 }
    }

    /// One step on. `needed`: the level still has a reason to be down.
    pub fn step(&mut self, needed: bool) {
        self.busy = (self.busy + if self.db > 0.0 { 1.0 } else { -FORGET }).clamp(0.0, self.hold.1);
        if needed {
            self.patience = self.busy.max(self.hold.0 / (self.db / SHALLOW_DB).max(1.0).powi(3)).max(1.0);
            self.wait = self.patience;
        } else if self.wait > 0.0 {
            self.wait -= 1.0;
        } else if self.db > 0.0 {
            self.db = ((self.db + RELEASE_PAST_DB) * (-1.0 / self.patience).exp() - RELEASE_PAST_DB).max(0.0);
        }
    }

    pub fn reset(&mut self) { *self = Level::new(self.hold); }
}

/// The last `len` values, oldest first, always as one slice.
struct Recent { data: Vec<f64>, len: usize, at: usize }

impl Recent {
    fn new(len: usize) -> Self { Recent { data: vec![0.0; 2 * len], len, at: 0 } }
    fn push(&mut self, value: f64) {
        self.data[self.at] = value;
        self.data[self.at + self.len] = value;
        self.at = (self.at + 1) % self.len;
    }
    fn all(&self) -> &[f64] { &self.data[self.at..self.at + self.len] }
    fn clear(&mut self) { self.data.fill(0.0); self.at = 0; }
}

/// From what each step needs to a smooth gain. Every number that enters the gain of a sample has seen the sample's own step, and a mean of numbers
/// that are each large enough is large enough: the largest need of the last `smooth + 3` steps, a weighted mean of the last `smooth` of those, and a
/// cubic B-spline through four of these.
// SOURCE: own | docs/dsp/level-notes.md "Three proofs", patient limiter
pub struct Curve {
    weights: Vec<f64>,
    needs: Recent,
    held: Recent,
    /// Steps in a row in which nothing was needed.
    idle: usize,
    points: [f64; 4],
    pub deepest_db: f64,
}

impl Curve {
    pub fn new(smooth: usize) -> Curve {
        let smooth = smooth.max(1);
        let slope = |i: usize| { let x = (i as f64 + 0.5) / smooth as f64; (x * (1.0 - x)).powi(2) };
        let sum: f64 = (0..smooth).map(slope).sum();
        Curve { weights: (0..smooth).map(|i| slope(i) / sum).collect(), needs: Recent::new(smooth + 3), held: Recent::new(smooth), idle: 2 * smooth + 7, points: [1.0; 4], deepest_db: 0.0 }
    }

    /// The gain given out after a step belongs to the step so many before it.
    pub fn delay(&self) -> usize { self.needs.len - 1 }

    pub fn step(&mut self, need_db: f64) {
        self.idle = if need_db > 0.0 { 0 } else { self.idle.saturating_add(1) };
        if self.idle > 2 * self.weights.len() + 7 { return }
        self.needs.push(need_db);
        self.held.push(self.needs.all().iter().copied().fold(0.0, f64::max));
        let db: f64 = self.weights.iter().zip(self.held.all()).map(|(w, h)| w * h).sum();
        self.deepest_db = self.deepest_db.max(db);
        self.points = [self.points[1], self.points[2], self.points[3], if db > 0.0 { db_to_gain(-db) } else { 1.0 }];
    }

    pub fn is_unity(&self) -> bool { self.points == [1.0; 4] }

    /// Multiplies one step of samples. The last bit may round up: `ceiling` takes it off.
    pub fn apply(&self, block: &mut [f64], ceiling: f64) {
        let [a, b, c, d] = self.points;
        let bend = a - 2.0 * b + c;
        let (g0, g1, g2, g3) = (b + bend / 6.0, (c - a) / 2.0, bend / 2.0, (d - a + 3.0 * (b - c)) / 6.0);
        let (per_sample, still) = (1.0 / block.len() as f64, a == b && b == c && c == d);
        for (i, x) in block.iter_mut().enumerate() {
            let u = i as u32 as f64 * per_sample;
            let g = if still { b } else { g0 + u * (g1 + u * (g2 + u * g3)) };
            let y = *x * g;
            let y = if y > ceiling { ceiling } else { y };
            *x = if y < -ceiling { -ceiling } else { y };
        }
    }

    pub fn reset(&mut self) {
        self.needs.clear();
        self.held.clear();
        (self.idle, self.points) = (2 * self.weights.len() + 7, [1.0; 4]);
    }
}
