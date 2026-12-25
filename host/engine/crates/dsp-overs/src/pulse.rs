// SPDX-License-Identifier: MIT
//! The pulse that takes a peak down: what is left of a click when all that can be heard is taken out of it.
//!
//! Its spectrum is flat from 25 to 80 kHz and falls to nothing at 20 and at 100 kHz, along raised cosines; where half the sample rate is lower, it ends there.
//! So whatever sum of such pulses is added to the music, nothing is added below 20 kHz. The window makes it end.
// SOURCE: own | docs/dsp/overs.md "How it works"; the numbers: design/pulse_study.py

use std::f64::consts::PI;

/// Up to here nothing may change: the range of hearing.
pub const HEARD_HZ: f64 = 20_000.0;

/// Shape of the pulse. `PULSE` is what the study chose.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    /// The rise: from, to.
    pub rise_hz: (f64, f64),
    /// The fall at the top; `below_half` brings it down where half the sample rate comes first.
    pub fall_hz: (f64, f64),
    /// Half the length.
    pub half_ms: f64,
    /// Of the Kaiser window.
    pub beta: f64,
}

pub const PULSE: Shape = Shape { rise_hz: (20_500.0, 25_000.0), fall_hz: (80_000.0, 100_000.0), half_ms: 0.8, beta: 6.0 };

/// A low-pass with its edge at the middle of `edge`, in the time domain: the raised-cosine pulse of the textbooks.
fn low_pass(t: f64, edge: (f64, f64)) -> f64 {
    let (centre, width) = ((edge.0 + edge.1) / 2.0, edge.1 - edge.0);
    let sinc = if t == 0.0 { 2.0 * centre } else { (2.0 * PI * centre * t).sin() / (PI * t) };
    let u = 2.0 * width * t;
    // At |u| = 1 both parts are 0; the limit is pi / 4.
    let round = if (u.abs() - 1.0).abs() < 1e-9 { PI / 4.0 } else { (PI * u / 2.0).cos() / (1.0 - u * u) };
    sinc * round
}

/// The modified Bessel function of order 0, from its series.
fn bessel_i0(x: f64) -> f64 {
    let (mut sum, mut term) = (1.0, 1.0);
    for n in 1..200 {
        term *= (x / 2.0 / n as f64).powi(2);
        sum += term;
        if term < sum * 1e-17 { break }
    }
    sum
}

/// The Kaiser window, 1 in the middle, for `x` from -1 to 1.
pub fn window(x: f64, beta: f64) -> f64 { bessel_i0(beta * (1.0 - x * x).max(0.0).sqrt()) / bessel_i0(beta) }

impl Shape {
    /// What fits below half of this rate. `None`: there is no room above hearing.
    pub fn below_half(self, rate_hz: f64) -> Option<Shape> {
        let half = rate_hz / 2.0;
        // Half as much room as the rise takes, at the least.
        if !(half >= self.rise_hz.1 * 1.5) { return None }
        Some(Shape { fall_hz: (self.fall_hz.0.min(0.86 * half), self.fall_hz.1.min(half)), ..self })
    }

    /// The pulse on the grid of `rate_hz`, from the middle outwards, 1 in the middle.
    pub fn half(&self, rate_hz: f64) -> Vec<f64> {
        let len = (self.half_ms * 1e-3 * rate_hz).ceil() as usize;
        let raw = |i: usize| {
            let t = i as f64 / rate_hz;
            (low_pass(t, self.fall_hz) - low_pass(t, self.rise_hz)) * window(i as f64 / len as f64, self.beta)
        };
        let middle = raw(0);
        (0..=len).map(|i| raw(i) / middle).collect()
    }
}

/// Weights of a mean that has nothing above `HEARD_HZ` and none below zero, with sum 1. No pulse changes this mean, and where |x + c| stays within a
/// limit, so does the mean. So where the mean of the music itself is over, only a lower level helps. Of all such weights these see the most of a slow
/// tone: all but pi^2/2 (f / HEARD_HZ)^2 of it.
// SOURCE: public | the square of a cosine lobe's transform: H. Bohman, "Approximate Fourier analysis of distribution functions", Arkiv foer Matematik 4,
// 1961; that no other keeps more is Fejer's theorem on trigonometric polynomials that are never negative (1915), textbook
pub fn mean(rate_hz: f64) -> Vec<f64> {
    let half = (3.5 / HEARD_HZ * rate_hz).floor() as i64;
    let raw = (-half..=half).map(|i| {
        let u = HEARD_HZ * i as f64 / rate_hz;
        let below = 1.0 - 4.0 * u * u;
        if below.abs() < 1e-6 { PI * PI / 16.0 } else { ((PI * u).cos() / below).powi(2) }
    });
    let raw: Vec<f64> = raw.collect();
    let sum: f64 = raw.iter().sum();
    raw.iter().map(|x| x / sum).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_has_nothing_that_can_be_heard() {
        for rate in [88_200.0, 96_000.0, 176_400.0, 192_000.0, 352_800.0, 705_600.0, 768_000.0] {
            // On the grid that the limiter uses. Nothing may reach past half of the real rate: it would fold back when only the samples are handed out.
            let real = rate;
            let rate = rate * crate::finer::times(rate) as f64;
            let k = PULSE.below_half(real).unwrap().half(rate);
            let at = |hz: f64| k.iter().enumerate().map(|(i, k)| if i == 0 { *k } else { 2.0 * k * (2.0 * PI * hz * i as f64 / rate).cos() }).sum::<f64>();
            let most = (0..4000).map(|i| at(20_000.0 + i as f64 * (rate / 2.0 - 20_000.0) / 4000.0)).fold(0.0, f64::max);
            let db = |hz: f64| 20.0 * (at(hz).abs() / most).log10();
            let below = |hz: usize| (0..hz / 10).map(|i| db(i as f64 * 10.0 + 3.0)).fold(f64::MIN, f64::max);
            println!("{rate}: up to 16 kHz {:.1} dB, 18 kHz {:.1}, 20 kHz {:.1}", below(16_000), below(18_000), below(20_000));
            assert!(below(16_000) < -90.0 && below(18_000) < -60.0);
            let past = (0..1000).map(|i| real / 2.0 + i as f64 * (rate - real) / 2000.0).filter(|_| rate > real).map(db).fold(f64::MIN, f64::max);
            assert!(past < -30.0, "{real}: {past} dB past half the rate");
            // Never clearly negative: the solver needs that.
            assert!((0..4000).all(|i| at(i as f64 * rate / 8000.0) > -1e-3 * most));
            // And no mean that says how low the level must be ever sees one.
            let m = mean(rate);
            let seen: f64 = m.iter().enumerate().map(|(i, m)| m * k.get(i.abs_diff(mean(rate).len() / 2)).unwrap_or(&0.0)).sum();
            assert!(seen.abs() < 0.01, "{seen}");
        }
        assert!(PULSE.below_half(44_100.0).is_none() && PULSE.below_half(48_000.0).is_none() && PULSE.below_half(f64::NAN).is_none());
    }
}
