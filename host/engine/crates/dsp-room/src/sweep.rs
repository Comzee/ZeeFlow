// SPDX-License-Identifier: MIT
//! The test file and what becomes of it: a slow glide of a tone through each loudspeaker, played by the host like any track,
//! recorded at every place, and turned back into an impulse response.
//!
//! Two short chirps from the left loudspeaker stand at the start and the end. They say where in the recording the file begins,
//! and how much faster or slower the clock of the microphone runs than that of the DAC. Without this the right loudspeaker, whose
//! sweep comes 15 s later, would be up to a millisecond out of step, and the sum of both could not be computed.

use num_complex::Complex64 as C;
use rustfft::FftPlannerScalar;
use std::f64::consts::{PI, TAU};

// SOURCE: own | docs/dsp/room-notes.md "The test file": bass to 1 kHz is over after 7 s, three seconds hold the ringing
const SWEEP_S: f64 = 12.0;
const REST_S: f64 = 3.0;
const CHIRP_S: f64 = 0.25;
const FROM_HZ: f64 = 10.0;
/// The same at every rate: the file may be played at one and recorded at another.
const TO_HZ: f64 = 19_000.0;
/// Seconds at which the parts begin.
const FIRST_CHIRP: f64 = 1.0;
const LEFT: f64 = 2.5;
const RIGHT: f64 = LEFT + SWEEP_S + REST_S;
const LAST_CHIRP: f64 = RIGHT + SWEEP_S + REST_S;
pub const LENGTH_S: f64 = LAST_CHIRP + CHIRP_S + 1.0;
/// Peak level: -12 dBFS.
const PEAK: f64 = 0.25;

/// Seconds until the sweep reaches `f`.
fn reaches(f: f64) -> f64 {
    SWEEP_S * (f / FROM_HZ).ln() / (TO_HZ / FROM_HZ).ln()
}
/// The exponential sweep, faded in and out, as a clock takes it down that runs `speed` times as fast: sampled that much finer.
/// Without that the treble, 12 s later than the bass, would come out up to a millisecond late.
// SOURCE: public | A. Farina, "Simultaneous measurement of impulse response and distortion with a swept-sine technique", AES 108th, 2000
fn glide(rate: u32, speed: f64) -> Vec<f64> {
    let fs = rate as f64 * speed;
    let n = (SWEEP_S * fs) as usize;
    let k = (TO_HZ / FROM_HZ).ln();
    // A slow rate holds only the first part.
    let end = reaches(0.45 * rate as f64).min(SWEEP_S);
    (0..n)
        .map(|i| {
            let t = i as f64 / fs;
            let ends = (t / 0.1).min((end - t) / 0.01).clamp(0.0, 1.0);
            PEAK * (TAU * FROM_HZ * SWEEP_S / k * (k * t / SWEEP_S).exp_m1()).sin() * (0.5 - 0.5 * (PI * ends).cos())
        })
        .collect()
}
fn chirp(rate: u32) -> Vec<f64> {
    let n = (CHIRP_S * rate as f64) as usize;
    (0..n)
        .map(|i| {
            let t = i as f64 / rate as f64;
            PEAK * (TAU * (800.0 * t + 0.5 * (5200.0 / CHIRP_S) * t * t)).sin() * (PI * i as f64 / n as f64).sin().powi(2)
        })
        .collect()
}

/// The test file, left and right.
pub fn signal(rate: u32) -> [Vec<f64>; 2] {
    let mut out = [0, 1].map(|_| vec![0.0; (LENGTH_S * rate as f64) as usize]);
    let mut put = |side: usize, at: f64, x: &[f64]| {
        let first = (at * rate as f64).round() as usize;
        out[side][first..first + x.len()].copy_from_slice(x);
    };
    let (g, c) = (glide(rate, 1.0), chirp(rate));
    put(0, FIRST_CHIRP, &c);
    put(0, LEFT, &g);
    put(1, RIGHT, &g);
    put(0, LAST_CHIRP, &c);
    out
}
/// The same as a WAV file of 24 bits.
pub fn wav(rate: u32) -> Vec<u8> {
    let [l, r] = signal(rate);
    let bytes = (l.len() * 6) as u32;
    let mut f = Vec::with_capacity(44 + bytes as usize);
    f.extend(b"RIFF");
    f.extend((36 + bytes).to_le_bytes());
    f.extend(b"WAVEfmt \x10\0\0\0\x01\0\x02\0");
    f.extend(rate.to_le_bytes());
    f.extend((rate * 6).to_le_bytes());
    f.extend(b"\x06\0\x18\0data");
    f.extend(bytes.to_le_bytes());
    for x in l.iter().zip(&r).flat_map(|(l, r)| [*l, *r]) {
        f.extend(&((x * 8_388_608.0).round() as i32).to_le_bytes()[..3]);
    }
    f
}

fn good_size(n: usize) -> usize {
    (n..).find(|n| [2, 3, 5].iter().fold(*n, |mut m, p| { while m % p == 0 { m /= p } m }) == 1).unwrap_or(n)
}
fn transform(x: impl Iterator<Item = f64>, n: usize) -> Vec<C> {
    let mut v: Vec<C> = x.map(|x| C::new(x, 0.0)).collect();
    v.resize(n, C::default());
    FftPlannerScalar::new().plan_fft_forward(n).process(&mut v);
    v
}
fn back(mut v: Vec<C>) -> Vec<f64> {
    let n = v.len();
    FftPlannerScalar::new().plan_fft_inverse(n).process(&mut v);
    v.into_iter().map(|c| c.re / n as f64).collect()
}
/// A response from a recording and the sweep that was played. Time zero is where `recording` begins; `BEFORE` seconds ahead of it
/// are kept at the start.
// SOURCE: common | division of spectra, held back where the sweep has no power
pub fn response(recording: &[f64], played: &[f64], rate: u32) -> Vec<f64> {
    let n = good_size(recording.len().max(played.len()) + rate as usize * 3);
    let (x, s) = (transform(recording.iter().copied(), n), transform(played.iter().copied(), n));
    let most = s.iter().map(|c| c.norm_sqr()).fold(0.0, f64::max);
    // The sweep's power falls by 3 dB an octave: at 20 kHz it is 30 dB lower than at 20 Hz.
    let mut h = back(x.iter().zip(&s).map(|(x, s)| x * s.conj() / (s.norm_sqr() + 1e-6 * most + 1e-300)).collect());
    let before = (BEFORE * rate as f64) as usize;
    h.rotate_right(before);
    h.truncate(before + (REST_S * rate as f64) as usize);
    h
}
pub const BEFORE: f64 = 0.05;

/// What a recording of the test file holds.
pub struct Taken {
    /// Responses of left and right. Both begin at the same moment after their sweep began, `BEFORE` seconds ahead of it.
    pub sides: [Option<Vec<f64>>; 2],
    /// How much faster the recorder's clock runs, if both chirps are there: then left and right are in step.
    pub drift: Option<f64>,
}

/// Finds the test file in a recording and takes the responses out of it. What the recording does not reach is missing.
pub fn take(recording: &[f64], rate: u32) -> Result<Taken, String> {
    let fs = rate as f64;
    if !(8_000..=768_000).contains(&rate) {
        return Err(format!("a sampling rate of {rate} Hz; 8000 to 768000 are possible"));
    }
    if recording.len() as f64 > 600.0 * fs {
        return Err("it is longer than ten minutes".into());
    }
    let c = chirp(rate);
    let n = good_size(recording.len() + c.len());
    let (x, y) = (transform(recording.iter().copied(), n), transform(c.iter().copied(), n));
    // Whitened: a slammed door is loud, but it is no chirp.
    // SOURCE: public | the phase transform: C. Knapp, G. Carter, IEEE Trans. ASSP 24(4), 1976
    let (lo, hi) = ((1000.0 / fs * n as f64) as usize, (3500.0f64.min(0.45 * fs) / fs * n as f64) as usize);
    let mean = x[lo..hi].iter().map(|c| c.norm()).sum::<f64>() / (hi - lo).max(1) as f64;
    let mut m: Vec<C> = vec![C::default(); n];
    (lo..hi).for_each(|k| m[k] = x[k] * y[k].conj() / (x[k].norm() + mean + 1e-300));
    let mut v = m;
    FftPlannerScalar::new().plan_fft_inverse(n).process(&mut v);
    let hit: Vec<f64> = v[..recording.len().min(n)].iter().map(|c| c.norm()).collect();
    let far = (LAST_CHIRP - FIRST_CHIRP) * fs;
    let slack = 2e-3 * far;
    let rms = (hit.iter().map(|h| h * h).sum::<f64>() / hit.len() as f64).sqrt();
    let fine = |i: usize| {
        // The top between samples, from three points.
        let (a, b, c) = (hit[i.saturating_sub(1)], hit[i], hit[(i + 1).min(hit.len() - 1)]);
        i as f64 + if a + c < 2.0 * b { 0.5 * (a - c) / (a - 2.0 * b + c) } else { 0.0 }
    };
    // A slammed door can look more like a chirp than the chirp does. But no two noises come as far apart as the two chirps: so
    // the pair is looked for, by its weaker half.
    let pair = later_top(&hit, (far - slack) as usize, (far + slack) as usize)
        .into_iter()
        .enumerate()
        .map(|(i, j)| (i, j, hit[i].min(hit[j])))
        .max_by(|x, y| x.2.total_cmp(&y.2))
        .filter(|p| p.2 > 8.0 * rms);
    let (start, drift) = match pair {
        Some((i, j, _)) => (fine(i), Some((fine(j) - fine(i)) / far - 1.0)),
        // Only one is there: the first, in a recording that was cut short.
        None => {
            let (at, size) = hit.iter().copied().enumerate().max_by(|x, y| x.1.total_cmp(&y.1)).filter(|h| h.1 > 0.0).ok_or("it is silent")?;
            if size < 12.0 * rms {
                return Err("the chirps of the test file are not in it".into());
            }
            (fine(at), None)
        }
    };
    // SOURCE: common | quartz clocks of sound devices differ by some tens of millionths, bad ones by 200; a lost piece of 8 ms is 250
    if drift.is_some_and(|d| d.abs() > 2.5e-4) {
        return Err("the two chirps are too far apart or too close: another file, or a piece of the recording was lost".into());
    }
    let speed = 1.0 + drift.unwrap_or(0.0);
    let g = glide(rate, speed);
    // Bass is over long before the sweep ends, so one that was cut short above 1 kHz still serves.
    let needed = reaches(1000.0) + 1.5;
    let sides = [LEFT, RIGHT].map(|s| {
        let first = start + (s - FIRST_CHIRP) * fs * speed;
        let whole = first.floor().max(0.0) as usize;
        let end = (whole + ((SWEEP_S + REST_S - 0.2) * fs) as usize).min(recording.len());
        if first < 0.0 || (end as f64) < first + needed * fs {
            return None;
        }
        let h = response(&recording[whole..end], &g, rate);
        // The part of a sample that is left over turns the phase; at 48 kHz it is below 21 microseconds and is taken off with the rest.
        Some(shifted(h, first - whole as f64))
    });
    if sides.iter().all(Option::is_none) {
        return Err("it ends before the first sweep does".into());
    }
    Ok(Taken { sides, drift })
}

/// For each place in `x` the index of the largest value from `from` to `to` places later, as long as that much is there.
fn later_top(x: &[f64], from: usize, to: usize) -> Vec<usize> {
    let mut best = std::collections::VecDeque::new();
    let mut out = Vec::new();
    for j in from..x.len() {
        while best.back().is_some_and(|b| x[*b] <= x[j]) {
            best.pop_back();
        }
        best.push_back(j);
        if j >= to {
            let i = j - to;
            while best.front().is_some_and(|b| *b < i + from) {
                best.pop_front();
            }
            out.extend(best.front());
        }
    }
    out
}

/// Moves a sound `d` of a sample (0 to 1) towards the start.
fn shifted(x: Vec<f64>, d: f64) -> Vec<f64> {
    if d < 1e-6 {
        return x;
    }
    let n = good_size(x.len() + 64);
    let len = x.len();
    let mut v = transform(x.into_iter(), n);
    for (k, c) in v.iter_mut().enumerate() {
        let k = if 2 * k > n { k as f64 - n as f64 } else { k as f64 };
        *c *= C::from_polar(1.0, TAU * k * d / n as f64);
    }
    let mut out = back(v);
    out.truncate(len);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The file is played at one rate and recorded at another: at every moment that both rates have a sample for, the signal is the
    /// same, up to where the slower one can no longer hold the tone.
    #[test]
    fn the_test_file_is_the_same_sound_at_every_rate() {
        let at = |rate: u32| signal(rate);
        let reference = at(48_000);
        for (rate, seconds) in [(44_100, 12.0), (96_000, 12.0), (8_000, 9.2), (32_000, 11.5)] {
            let other = at(rate);
            // Every 1/100 s.
            for i in 0..(LENGTH_S * 100.0) as usize {
                let t = i as f64 / 100.0;
                let into = [LEFT, RIGHT].map(|s| t - s).into_iter().find(|t| (0.0..SWEEP_S).contains(t));
                let chirp = [FIRST_CHIRP, LAST_CHIRP].iter().any(|s| (*s..s + CHIRP_S).contains(&t)) && rate < 16_000;
                if into.is_some_and(|t| t > seconds) || chirp {
                    continue;
                }
                for s in 0..2 {
                    let (a, b) = (reference[s][i * 480], other[s][i * rate as usize / 100]);
                    assert!((a - b).abs() < 1e-6, "{rate} Hz, {t} s, side {s}: {b} instead of {a}");
                }
            }
        }
    }

    /// A room of one echo, recorded late, by a clock that is off by 80 millionths, with a slammed door in it.
    #[test]
    fn a_response_comes_back_from_a_recording() {
        let rate = 48_000;
        let [l, r] = signal(rate);
        let speed = 1.0 + 80e-6;
        let mut noise = 1u64;
        let mut random = || {
            noise = noise.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (noise >> 40) as f64 / (1u64 << 23) as f64 - 1.0
        };
        let at = |x: &[f64], t: f64| {
            if t < 0.0 { return 0.0 }
            let i = t as usize;
            let a = t - i as f64;
            x.get(i).copied().unwrap_or(0.0) * (1.0 - a) + x.get(i + 1).copied().unwrap_or(0.0) * a
        };
        let rec: Vec<f64> = (0..l.len() + 90_000)
            .map(|i| {
                let t = (i as f64 - 30_000.0) / speed;
                let door = if (20 * 48_000..20 * 48_000 + 4000).contains(&i) { 0.3 * random() } else { 0.0 };
                0.5 * (at(&l, t - 300.0) + 0.6 * at(&l, t - 1500.0)) + 0.4 * at(&r, t - 340.0) + 1e-4 * random() + door
            })
            .collect();
        let taken = take(&rec, rate).unwrap();
        assert!((taken.drift.unwrap() - 80e-6).abs() < 2e-6, "{:?}", taken.drift);
        let [Some(l), Some(r)] = taken.sides else { panic!("a side is missing") };
        let peak = |h: &[f64]| h.iter().enumerate().max_by(|a, b| a.1.abs().total_cmp(&b.1.abs())).map(|(i, _)| i).unwrap();
        // Left's first sound is the zero of the clock, since the chirp took the same way.
        let zero = (BEFORE * rate as f64) as usize;
        assert!(peak(&l).abs_diff(zero) <= 1, "{}", peak(&l));
        assert!((peak(&r) as i64 - zero as i64 - 40).abs() <= 1, "{}", peak(&r));
        // Cut short in the treble of the right sweep: its bass is still whole. Cut in its bass: only the left is left.
        assert!(take(&rec[..27 * 48_000], rate).unwrap().sides.iter().all(Option::is_some));
        let short = take(&rec[..20 * 48_000], rate).unwrap();
        assert!(short.sides[0].is_some() && short.sides[1].is_none() && short.drift.is_none());
        assert!(take(&rec[..5 * 48_000], rate).is_err());
        // A sound device that lost 20 ms in the middle.
        let gap: Vec<f64> = rec[..16 * 48_000].iter().chain(&rec[16 * 48_000 + 960..]).copied().collect();
        assert!(take(&gap, rate).is_err_and(|e| e.contains("lost")));
        assert!(take(&vec![0.0; 40 * 48_000], rate).is_err());
        let hiss: Vec<f64> = (0..40 * 48_000).map(|_| random()).collect();
        assert!(take(&hiss, rate).is_err());
    }
}
