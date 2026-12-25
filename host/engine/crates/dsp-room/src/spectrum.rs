// SPDX-License-Identifier: MIT
//! One grid for everything: the bass of a measurement as complex values every quarter of a hertz from 0 to 500 Hz, which is the
//! same as four seconds of sound at 1 kHz.

use num_complex::Complex64 as C;
use rustfft::FftPlannerScalar;
use std::f64::consts::TAU;

/// Hertz between two values. Four seconds hold the end of a resonance of 2 s.
pub const STEP: f64 = 0.25;
pub const BINS: usize = 2000;
/// Samples a second, and their number, in the form in time.
pub const RATE: f64 = 1000.0;
pub const SAMPLES: usize = 4000;

pub fn hz(bin: usize) -> f64 {
    bin as f64 * STEP
}

/// The bass of a sound at `rate`, with time zero at sample `origin` (which may lie between two samples or before the start). What
/// is longer than four seconds fades out in the last quarter.
pub fn bass(x: &[f64], rate: u32, origin: f64) -> Vec<C> {
    // Bins of a quarter of a hertz need a transform of four seconds.
    let n = 4 * rate as usize;
    let first = origin.floor();
    let rest = origin - first;
    let mut v: Vec<C> = (0..n)
        .map(|i| {
            let at = first + i as f64;
            let s = if at >= 0.0 { x.get(at as usize).copied().unwrap_or(0.0) } else { 0.0 };
            let fade = ((n - i) as f64 / (n / 4) as f64).min(1.0);
            C::new(s * (0.5 - 0.5 * (std::f64::consts::PI * fade).cos()), 0.0)
        })
        .collect();
    FftPlannerScalar::new().plan_fft_forward(n).process(&mut v);
    v.truncate(BINS.min(n / 2));
    v.resize(BINS, C::default());
    let w = TAU * STEP / rate as f64;
    v.iter_mut().enumerate().for_each(|(k, c)| *c *= C::from_polar(1.0, w * k as f64 * rest));
    v
}

/// The sound of a spectrum on this grid, and back.
pub fn to_time(spectrum: &[C]) -> Vec<f64> {
    let mut v = vec![C::default(); SAMPLES];
    v[..BINS].copy_from_slice(spectrum);
    v[0].im = 0.0;
    (1..BINS).for_each(|k| v[SAMPLES - k] = v[k].conj());
    FftPlannerScalar::new().plan_fft_inverse(SAMPLES).process(&mut v);
    v.into_iter().map(|c| c.re / SAMPLES as f64).collect()
}
pub fn to_spectrum(sound: &[f64]) -> Vec<C> {
    let mut v: Vec<C> = sound.iter().map(|x| C::new(*x, 0.0)).collect();
    FftPlannerScalar::new().plan_fft_forward(SAMPLES).process(&mut v);
    v.truncate(BINS);
    v
}

/// Cuts a response off where it sinks into its own noise, so that four seconds of rumble are not taken for the room. Returns the
/// seconds that are left, and the power of the noise inside them, bin by bin.
pub fn without_tail(spectrum: &mut Vec<C>) -> (f64, Vec<f64>) {
    const BLOCK: usize = 50;
    const LAST: usize = 3000;
    const AHEAD: usize = SAMPLES - 200;
    // The pulse of a band that ends at a wall rings through all four seconds, before the pulse as well, which is the end of the
    // buffer. A fade over the last 15 Hz, which nothing uses, keeps it within 0.2 s; those before the pulse are left as they are.
    let edge = (15.0 / STEP) as usize;
    let top = spectrum.len();
    for (i, c) in spectrum[top - edge..].iter_mut().enumerate() {
        *c *= 0.5 + 0.5 * (std::f64::consts::PI * (i as f64 + 0.5) / edge as f64).cos();
    }
    let mut x = to_time(spectrum);
    let power: Vec<f64> = x.chunks(BLOCK).map(|b| b.iter().map(|v| v * v).sum::<f64>()).collect();
    // The noise: what sounds from 2.2 to 2.9 s, before the fade at the end begins.
    let quiet = 2200..2900;
    let blocks = &power[quiet.start / BLOCK..quiet.end / BLOCK];
    let noise = blocks.iter().sum::<f64>() / blocks.len() as f64;
    let last = power[..LAST / BLOCK].iter().rposition(|p| *p > 4.0 * noise).unwrap_or(0);
    let end = ((last + 2) * BLOCK).clamp(400, LAST);
    let mut late = vec![0.0; SAMPLES];
    let long = quiet.len() as f64;
    for i in quiet {
        late[i] = x[i] * (std::f64::consts::PI * (i - 2200) as f64 / long).sin();
    }
    // The window keeps half the energy of its 0.7 s.
    let scale = (end + SAMPLES - AHEAD) as f64 / (0.5 * long);
    let floor = to_spectrum(&late).iter().map(|c| c.norm_sqr() * scale).collect();
    let fade = 200;
    for (i, v) in x.iter_mut().enumerate().skip(end).take(AHEAD - end) {
        *v *= if i < end + fade { 0.5 + 0.5 * (std::f64::consts::PI * (i - end) as f64 / fade as f64).cos() } else { 0.0 };
    }
    *spectrum = to_spectrum(&x);
    (end as f64 / RATE, floor)
}

/// Mean power of the bins in a band of `octaves` around `centre`.
pub fn band_power(spectrum: &[C], centre: f64, octaves: f64) -> f64 {
    let (a, b) = band(centre, octaves);
    spectrum[a..b].iter().map(|c| c.norm_sqr()).sum::<f64>() / (b - a) as f64
}
pub fn band(centre: f64, octaves: f64) -> (usize, usize) {
    let a = ((centre * 2f64.powf(-octaves / 2.0) / STEP).ceil() as usize).min(BINS - 1);
    (a, ((centre * 2f64.powf(octaves / 2.0) / STEP).ceil() as usize).clamp(a + 1, BINS))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One resonance and a pulse in noise: the end is found where the resonance sinks into the noise, and what is left is closer
    /// to the truth than before. The pulse is not touched: without noise nothing changes.
    #[test]
    fn the_noise_after_the_end_is_taken_out_and_nothing_else() {
        let clean: Vec<f64> = (0..12_000).map(|i| i as f64 / 4000.0 - 0.0053).map(|t| if t < 0.0 { 0.0 } else { 0.05 * (-t * 14.0).exp() * (TAU * 40.0 * t).sin() + if t < 0.00025 { 1.0 } else { 0.0 } }).collect();
        let mut state = 9u64;
        let mut random = || {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (state >> 40) as f64 / (1u64 << 23) as f64 - 1.0
        };
        let noisy: Vec<f64> = clean.iter().map(|x| x + 1e-3 * random()).collect();
        let truth = bass(&clean, 4000, 0.0);
        let error = |x: &[C]| (80..1900).map(|k| (x[k] - truth[k]).norm_sqr()).sum::<f64>().sqrt();
        let mut same = truth.clone();
        without_tail(&mut same);
        assert!((80..1900).all(|k| (same[k] - truth[k]).norm() < 1e-3 * truth[k].norm()));
        let before = bass(&noisy, 4000, 0.0);
        let mut after = before.clone();
        let (seconds, noise) = without_tail(&mut after);
        assert!((0.4..0.9).contains(&seconds), "{seconds}");
        assert!(error(&after) < 0.65 * error(&before), "{} {}", error(&after), error(&before));
        // The noise that is told is the noise that is left.
        let told = noise[80..1900].iter().sum::<f64>().sqrt();
        assert!((0.7..1.4).contains(&(told / error(&after))), "{told} {}", error(&after));
    }
}
