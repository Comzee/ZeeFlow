// SPDX-License-Identifier: MIT
//! Finds the drift between two clocks from the fill of the buffer between them.

use crate::short::MOST_DRIFT;

/// Feed it the buffer's fill at regular times; hand what it returns to `FreeRatio::set_drift`.
// SOURCE: common | second-order control loop with proportional and integral part, critically damped (phase-locked loop of type 2)
#[derive(Clone, Debug)]
pub struct ClockFollower {
    speed: f64,
    drift: f64,
}

impl ClockFollower {
    /// `seconds`: how long it takes to settle, roughly. Longer is smoother; 10 to 60 suits crystal clocks.
    pub fn new(seconds: f64) -> Self {
        // SOURCE: common | a critically damped loop has settled to about 10 % after 4 time constants
        ClockFollower { speed: 4.0 / seconds, drift: 0.0 }
    }

    /// `excess`: seconds of music in the buffer above the wanted fill. `interval`: seconds since the last call.
    pub fn update(&mut self, excess: f64, interval: f64) -> f64 {
        let limit = |d: f64| d.clamp(-MOST_DRIFT, MOST_DRIFT);
        if excess.is_finite() {
            self.drift = limit(self.drift + self.speed * self.speed * excess * interval);
            return limit(self.drift + 2.0 * self.speed * excess);
        }
        self.drift
    }
}
