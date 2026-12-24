// SPDX-License-Identifier: MIT
//! Impulse responses: loading, moving to another sampling rate, joining, measuring.

use crate::fft::{bin, forward, inverse};
use crate::phase::TRIM;
use crate::{err, to_db, wav, Result};
use num_complex::Complex64 as C;
use std::f64::consts::{PI, TAU};
use std::path::Path;

/// A FIR filter. `taps[lead]` is time zero: `lead` samples sound before the event and are the filter's delay.
#[derive(Clone, Debug, PartialEq)]
pub struct Ir {
    pub rate: u32,
    pub taps: Vec<f64>,
    pub lead: usize,
}

/// How loud a filter can get.
#[derive(Clone, Copy, Debug)]
pub struct Gain {
    /// Highest gain at any frequency, and where. This is the figure to take off as "gain compensation".
    pub peak_db: f64,
    pub peak_hz: f64,
    /// No signal whatever can gain more than this.
    pub bound_db: f64,
}

/// Rises smoothly from 0 at `a` to 1 at `b`, with all derivatives.
// SOURCE: common | smooth partition of unity made of exp(-1/x)
pub(crate) fn smooth_step(x: f64, a: f64, b: f64) -> f64 {
    let t = (x - a) / (b - a);
    if t <= 0.0 {
        0.0
    } else if t >= 1.0 {
        1.0
    } else {
        1.0 / (1.0 + (1.0 / t - 1.0 / (1.0 - t)).exp())
    }
}

/// Width of the zone below a band edge where a response may be bent, as a part of that edge: 20.5 to 22.05 kHz.
// SOURCE: own | tests/impulse.rs and design/rescale_study.py, docs/dsp/tone-notes.md "Moving an impulse response"
const EDGE: f64 = 0.93;
/// Band whose level and delay are continued upwards.
// SOURCE: own | design/rescale_study.py, docs/dsp/tone-notes.md "Moving an impulse response"
const HELD: (f64, f64) = (0.88, 0.98);

/// Longest transform for a change of rate.
// SOURCE: own | a complex array of this size takes 256 MiB: docs/dsp/tone-notes.md "Time origin"
const LARGEST: usize = 1 << 24;

impl Ir {
    /// Time zero must lie inside, and no sample may be broken or above +120 dB.
    // SOURCE: own | docs/dsp/tone-notes.md "Finite levels"
    pub(crate) fn check(&self) -> Result<()> {
        if self.rate == 0 || self.lead >= self.taps.len() || self.taps.iter().any(|t| !(t.abs() <= crate::SAMPLE_LIMIT)) {
            return err("invalid impulse response, time origin or level above +120 dB");
        }
        Ok(())
    }

    pub fn unit(rate: u32) -> Ir {
        Ir { rate, taps: vec![1.0], lead: 0 }
    }

    pub fn from_wav(path: &Path, channel: usize) -> Result<Ir> {
        let w = wav::read(path, channel)?;
        if w.samples.iter().all(|x| *x == 0.0) {
            return err(format!("{}: the impulse response is silent", path.display()));
        }
        Ok(Ir { rate: w.rate, taps: w.samples, lead: 0 })
    }

    /// From a periodic response of which the first `after` samples follow time zero and the rest come before it; drops
    /// what is negligible at both ends.
    pub(crate) fn from_circular(rate: u32, h: &[f64], after: usize, drop: f64) -> Ir {
        let n = h.len();
        let allowed = drop * h.iter().map(|x| x.abs()).sum::<f64>();
        let keep = |far_to_near: &mut dyn Iterator<Item = f64>, count: usize| {
            let mut sum = 0.0;
            count - far_to_near.take_while(|x| { sum += x.abs(); sum <= allowed }).count()
        };
        let lead = keep(&mut h[after..].iter().copied(), n - after);
        let tail = keep(&mut h[..after].iter().rev().copied(), after).max(1);
        Ir { rate, taps: h[n - lead..].iter().chain(&h[..tail]).copied().collect(), lead }
    }

    /// The same filter for another sampling rate.
    ///
    /// Going down, everything above the new band is dropped. Going up, the response either ends where the file's band
    /// ends (`expand` false), or carries on level from there: same gain, same delay (`expand` true).
    // SOURCE: public | what "Expand HF" must do: J. Laako, Roon forum 241958/379, 2024-07-02, quoted in
    // section 7
    // SOURCE: common | rate change by cutting or extending the discrete spectrum
    // SOURCE: own | the treatment of the band edges, design/rescale_study.py, docs/dsp/tone-notes.md "Moving an impulse response"
    pub fn at_rate(&self, rate: u32, expand: bool) -> Result<Ir> {
        self.check()?;
        if rate == self.rate {
            return Ok(self.clone());
        }
        if rate == 0 {
            return err("a sampling rate of 0 Hz");
        }
        let g = gcd(rate, self.rate);
        let (p, q) = ((self.rate / g) as usize, (rate / g) as usize);
        // Room for the ringing of the band edge on both sides: 4096 samples of the slower rate.
        let guard = (8192 * p).div_ceil(q).max(8192);
        let m = (self.taps.len() + guard).div_ceil(p).next_power_of_two();
        let (n1, n2) = (p * m, q * m);
        if n1.max(n2) > LARGEST {
            return err(format!("the impulse response is too long to be moved from {} to {rate} Hz", self.rate));
        }
        let mut x = forward(&self.taps, n1);
        // Bin k is the same frequency at both rates. Put time zero at index 0.
        for (k, x) in x.iter_mut().enumerate() {
            *x *= C::from_polar(1.0, bin(k * self.lead % n1, n1));
        }
        let top = n2 / 2; // last bin of the new band
        let held;
        if n2 < n1 {
            held = Held::from_band(&x, top, n1);
            x.truncate(top + 1);
        } else {
            let own = n1 / 2;
            held = if expand { Held::from_band(&x, own, n1) } else { None };
            x.resize(top + 1, C::new(0.0, 0.0));
            for k in (EDGE * own as f64) as usize..=top {
                let new = smooth_step(k as f64, EDGE * own as f64, own as f64);
                let above = held.as_ref().map_or(C::new(0.0, 0.0), |h| h.at(bin(k, n1)));
                x[k] = x[k] * (1.0 - new) + above * new;
            }
        }
        if let Some(h) = &held {
            land(&mut x, n2, (h.delay * q as f64 / p as f64).round());
        }
        let after = (self.taps.len() - self.lead + guard / 2) as f64 * q as f64 / p as f64;
        Ok(Ir::from_circular(rate, &inverse(x, n2), after as usize, TRIM))
    }

    /// [`Ir::at_rate`] with a sharp edge: true to the original right up to the end of the file's band, where the response stops
    /// at once, or (`expand`) goes on level from its last point. For files that are clean up to their last hertz. The price
    /// of the sharp end is ringing at that frequency, and a file that falls off at the top goes on at that low level.
    // SOURCE: public | "extends flat from the last point": J. Laako, https://community.roonlabs.com/t/241958/379, 2024-07-02
    // SOURCE: common | rate change by cutting or extending the discrete spectrum
    // SOURCE: own | guards, the turn to a real value at the top: docs/dsp/tone-notes.md "Moving an impulse response"
    pub fn at_rate_sharp(&self, rate: u32, expand: bool) -> Result<Ir> {
        self.check()?;
        if rate == self.rate {
            return Ok(self.clone());
        }
        if rate == 0 {
            return err("a sampling rate of 0 Hz");
        }
        let g = gcd(rate, self.rate);
        let (p, q) = ((rate / g) as usize, (self.rate / g) as usize);
        let guard = (512 * p).div_ceil(q).max(512);
        let body = (self.taps.len() * p).div_ceil(q);
        let m = (body + 2 * guard).div_ceil(p).max(2).next_power_of_two();
        let (n1, n2) = (q * m, p * m);
        if n1.max(n2) > LARGEST {
            return err(format!("the impulse response is too long to be moved from {} to {rate} Hz", self.rate));
        }
        let mut x = forward(&self.taps, n1);
        if n2 > n1 {
            let last = x[n1 / 2].re;
            if expand {
                let peak = (0..self.taps.len()).max_by(|a, b| self.taps[*a].abs().total_cmp(&self.taps[*b].abs())).unwrap_or(0);
                x.extend((1..=(n2 - n1) / 2).map(|i| C::from_polar(last, -TAU * (peak * i % n1) as f64 / n1 as f64)));
            } else {
                x[n1 / 2] *= 0.5;
                x.resize(n2 / 2 + 1, C::new(0.0, 0.0));
            }
        } else {
            x.truncate(n2 / 2 + 1);
        }
        // Time zero falls between two samples of the new rate; the spectrum takes up the fraction that `lead` cannot hold.
        // SOURCE: common | a shift in time is a phase that grows with frequency
        // SOURCE: own | docs/dsp/tone-notes.md "Time origin"
        let origin = self.lead as f64 * p as f64 / q as f64;
        let fraction = origin - origin.round();
        if fraction != 0.0 {
            x.iter_mut().enumerate().for_each(|(k, v)| *v *= C::from_polar(1.0, bin(k, n2) * fraction));
        }
        // A real filter is real at half its rate: the phase left there is turned away over the last few bins.
        let (turn, _) = nearest_real(x[n2 / 2].arg());
        let width = (n2 / (guard / 4)).max(1).min(n2 / 2);
        for i in 0..width {
            x[n2 / 2 - i] *= C::from_polar(1.0, turn * 0.5 * (1.0 + (PI * i as f64 / width as f64).cos()));
        }
        let h = inverse(x, n2);
        let taps = (0..body + 2 * guard).map(|i| h[(i + n2 - guard) % n2] * fade(guard.saturating_sub(i) + i.saturating_sub(guard + body - 1), guard)).collect();
        Ok(Ir { rate, taps, lead: guard + origin.round() as usize })
    }

    /// Both filters in one.
    // SOURCE: common | convolution by multiplication of spectra
    pub fn join(&self, other: &Ir) -> Ir {
        let len = self.taps.len() + other.taps.len() - 1;
        let n = len.next_power_of_two().max(2);
        let b = forward(&other.taps, n);
        let x = forward(&self.taps, n).into_iter().zip(b).map(|(a, b)| a * b).collect();
        let mut taps = inverse(x, n);
        taps.truncate(len);
        Ir { rate: self.rate, taps, lead: self.lead + other.lead }
    }

    /// Complex gain at `f` Hz, time zero at `lead`.
    // SOURCE: common | Horner's rule on the unit circle
    pub fn response(&self, f: f64) -> C {
        let w = TAU * f / self.rate as f64;
        let step = C::from_polar(1.0, -w);
        let sum = self.taps.iter().rev().fold(C::new(0.0, 0.0), |s, t| s * step + t);
        sum * C::from_polar(1.0, w * self.lead as f64)
    }

    // SOURCE: common | spectrum of the zero-padded response, parabola through the highest bin; bound = sum of |taps|
    pub fn gain(&self) -> Gain {
        // SOURCE: own | four times the length: twice missed 0.025 dB of a narrow peak between two bins (tests/headphone.rs)
        let n = (4 * self.taps.len()).next_power_of_two().max(8192);
        let db: Vec<f64> = forward(&self.taps, n).iter().map(|c| to_db(c.norm().max(1e-300))).collect();
        let top = (0..db.len()).max_by(|a, b| db[*a].total_cmp(&db[*b])).unwrap_or(0);
        let (mut at, mut peak) = (top as f64, db[top]);
        if top > 0 && top + 1 < db.len() {
            let (l, r) = (db[top - 1], db[top + 1]);
            let bend = l - 2.0 * peak + r;
            if bend < 0.0 {
                let shift = 0.5 * (l - r) / bend;
                at += shift;
                peak -= 0.25 * (l - r) * shift;
            }
        }
        let bound = self.taps.iter().map(|t| t.abs()).sum::<f64>();
        Gain { peak_db: peak, peak_hz: at * self.rate as f64 / n as f64, bound_db: to_db(bound) }
    }
}

/// 1 at `i` = 0, 0 at `i` = `len`, very smooth in between.
// SOURCE: own | the integral of t^6 (1 - t)^6, scaled to 1: docs/dsp/tone-notes.md "Moving an impulse response"
fn fade(i: usize, len: usize) -> f64 {
    let t = i as f64 / len as f64;
    let x = t.min(1.0 - t);
    let ramp = x.powi(7) * (1716.0 + x * (-9009.0 + x * (20020.0 + x * (-24024.0 + x * (16380.0 + x * (-6006.0 + x * 924.0))))));
    if t < 0.5 { 1.0 - ramp } else { ramp }
}

/// A plain delayed pulse that continues the top of a band: `gain` (may be negative), `delay` in samples.
struct Held {
    gain: f64,
    delay: f64,
}

impl Held {
    fn at(&self, w: f64) -> C {
        C::from_polar(self.gain, -w * self.delay)
    }

    /// Looks at the top of the band: when does it sound, and how loud?
    // SOURCE: common | the envelope of a band-limited response peaks at its delay
    // SOURCE: own | shifting the delay so that the phase meets a real pulse: docs/dsp/tone-notes.md "Moving an impulse response"
    fn from_band(x: &[C], own: usize, n: usize) -> Option<Held> {
        let (from, to) = ((HELD.0 * own as f64) as usize, (HELD.1 * own as f64) as usize);
        let level = (x[from..=to].iter().map(|c| c.norm_sqr()).sum::<f64>() / (to - from + 1) as f64).sqrt();
        if level == 0.0 {
            return None;
        }
        // Envelope of the band alone: transform of its one-sided spectrum. cos and sin parts are two real sequences.
        let mut re = vec![C::new(0.0, 0.0); n / 2 + 1];
        re[from..=to].copy_from_slice(&x[from..=to]);
        let im = re.iter().map(|c| c * C::new(0.0, -1.0)).collect();
        let (re, im) = (inverse(re, n), inverse(im, n));
        let peak = (0..n).max_by(|a, b| (re[*a].hypot(im[*a])).total_cmp(&re[*b].hypot(im[*b])))?;
        let delay = if peak > n / 2 { peak as f64 - n as f64 } else { peak as f64 };
        // Phase that is left at the middle of the crossover, once that delay is taken out.
        let centre = 0.5 * (EDGE + 1.0) * own as f64;
        let width = 0.02 * own as f64;
        let sum: C = ((centre - width) as usize..=(centre + width) as usize).map(|k| x[k] * C::from_polar(1.0, bin(k, n) * delay)).sum();
        let w = bin(1, n) * centre;
        let (angle, sign) = nearest_real(sum.arg());
        Some(Held { gain: sign * level, delay: delay + angle / w })
    }
}

/// Splits an angle into what is missing to a real number, and that number's sign.
fn nearest_real(angle: f64) -> (f64, f64) {
    if angle.abs() <= 0.5 * PI {
        (-angle, 1.0)
    } else {
        (PI.copysign(angle) - angle, -1.0)
    }
}

/// Lets a spectrum arrive at half the sampling rate as every real filter must: as a real number and without a slope.
/// It turns into a pulse at a whole sample there, phase first, then level. Without this, a delay by a fraction of a
/// sample or a sloping curve would ring on for thousands of samples.
// SOURCE: own | design/rescale_study.py, docs/dsp/tone-notes.md "Moving an impulse response"
fn land(x: &mut [C], n: usize, delay: f64) {
    let top = x.len() - 1;
    let near = &x[(HELD.1 * top as f64) as usize..];
    let level = (near.iter().map(|c| c.norm_sqr()).sum::<f64>() / near.len() as f64).sqrt();
    let pulse = |k: usize| C::from_polar(1.0, -bin(k, n) * delay);
    let (turn, sign) = nearest_real((x[top] * pulse(top).conj()).arg());
    let zone = |part: f64| (EDGE + part * (1.0 - EDGE)) * top as f64;
    for k in zone(0.0) as usize..=top {
        let turned = smooth_step(k as f64, zone(0.0), zone(0.65));
        let new = smooth_step(k as f64, zone(0.35), zone(1.0));
        x[k] = x[k] * C::from_polar(1.0, turn * turned) * (1.0 - new) + pulse(k) * sign * level * new;
    }
}

fn gcd(a: u32, b: u32) -> u32 {
    if b == 0 { a } else { gcd(b, a % b) }
}
