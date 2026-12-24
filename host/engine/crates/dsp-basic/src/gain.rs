// SPDX-License-Identifier: MIT
//! A gain that moves without clicks: the volume, and the fade at a pause.

use dsp_api::Process;

/// The factor for a level in dB. 0 dB is exactly 1.
pub fn from_db(db: f64) -> f64 {
    if db == 0.0 { 1.0 } else { 10f64.powf(db / 20.0) }
}

/// One channel. A new target is reached in a straight line over `ramp` samples. At a steady gain of exactly 1 the samples
/// are not touched.
#[derive(Clone, Debug)]
pub struct Gain {
    now: f64,
    target: f64,
    step: f64,
    left: usize,
    ramp: usize,
}

impl Gain {
    pub fn new(gain: f64, ramp: usize) -> Gain {
        Gain { now: gain, target: gain, step: 0.0, left: 0, ramp }
    }
    /// Moves to `gain`, starting with the next sample.
    pub fn set(&mut self, gain: f64) {
        self.target = gain;
        self.left = self.ramp;
        self.step = if self.ramp == 0 { 0.0 } else { (gain - self.now) / self.ramp as f64 };
        if self.ramp == 0 || gain == self.now {
            self.jump(gain);
        }
    }
    /// Is at `gain` with the next sample.
    pub fn jump(&mut self, gain: f64) {
        (self.now, self.target, self.step, self.left) = (gain, gain, 0.0, 0);
    }
    pub fn now(&self) -> f64 {
        self.now
    }
    pub fn target(&self) -> f64 {
        self.target
    }
    /// A ramp is under way.
    pub fn is_moving(&self) -> bool {
        self.left > 0
    }
    /// Samples pass unchanged.
    pub fn is_unity(&self) -> bool {
        self.left == 0 && self.now == 1.0
    }
}

impl Process for Gain {
    fn process(&mut self, block: &mut [f64]) {
        let ramp = self.left.min(block.len());
        let (moving, steady) = block.split_at_mut(ramp);
        for x in moving {
            self.left -= 1;
            // The last step lands on the target itself, not beside it.
            self.now = if self.left == 0 { self.target } else { self.now + self.step };
            *x *= self.now;
        }
        if self.now != 1.0 {
            steady.iter_mut().for_each(|x| *x *= self.now);
        }
    }
    /// At the target at once.
    fn reset(&mut self) {
        self.jump(self.target);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unity_changes_nothing_and_a_level_is_exact() {
        assert_eq!(from_db(0.0), 1.0);
        assert!((from_db(-20.0) - 0.1).abs() < 1e-16);
        let x: Vec<f64> = (0..100).map(|i| (i as f64).sin() / 3.0).collect();
        let mut y = x.clone();
        Gain::new(1.0, 10).process(&mut y);
        assert_eq!(x, y);
        Gain::new(from_db(-6.0), 10).process(&mut y);
        assert!(x.iter().zip(&y).all(|(a, b)| *b == a * from_db(-6.0)));
    }

    #[test]
    fn a_ramp_is_straight_and_does_not_depend_on_the_blocks() {
        let run = |chunk: usize| {
            let mut g = Gain::new(1.0, 100);
            g.set(0.0);
            let mut y = vec![1.0; 150];
            y.chunks_mut(chunk).for_each(|c| g.process(c));
            y
        };
        let y = run(150);
        assert_eq!(y, run(7));
        assert!((y[49] - 0.5).abs() < 1e-12);
        assert!(y[99..].iter().all(|v| *v == 0.0));
        assert!(y.windows(2).all(|w| (w[0] - w[1]).abs() <= 0.0101));
    }
}
