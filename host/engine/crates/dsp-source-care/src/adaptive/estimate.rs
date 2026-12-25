// SPDX-License-Identifier: MIT
//! Reconstruction of one frame. Only nonnegative additions to magnitude are
//! carried into overlap-add, never a copy of a reliable input sample.
// SOURCE: own | docs/dsp/adaptive-declip.md, design/adaptive_check.py

use super::{HOP, N, Model};
use crate::declip::Solver;
use num_complex::Complex64;
use realfft::{ComplexToReal, RealFftPlanner, RealToComplex};
use std::sync::Arc;

pub(super) struct Estimator {
    solver: Solver,
    window: Vec<f64>,
    phases: Vec<[f64; 16]>,
    fft: Arc<dyn RealToComplex<f64>>,
    ifft: Arc<dyn ComplexToReal<f64>>,
    scratch: Vec<Complex64>,
    spectrum: Vec<Complex64>,
    time: Vec<f64>,
    current: Vec<f64>,
    next: Vec<f64>,
    ar: Vec<f64>,
    lift: Vec<f64>,
}

impl Estimator {
    pub fn new(stride: usize) -> Self {
        let mut planner = RealFftPlanner::new();
        let fft = planner.plan_fft_forward(N);
        let ifft = planner.plan_fft_inverse(N);
        let size = fft.get_scratch_len().max(ifft.get_scratch_len());
        let fade = |i| (std::f64::consts::PI * i as f64 / N as f64).sin().powi(2);
        Self {
            solver: Solver::new(N),
            window: (0..N).map(fade).collect(),
            // SOURCE: common | Kaiser-windowed sinc. Eight samples per
            // side at 88.2/96 kHz leave room for the transition above 20 kHz.
            phases: (0..stride).map(|p| {
                let mut taps = std::array::from_fn(|i| {
                    let d = i as f64 - 7.0 - p as f64 / stride as f64;
                    crate::dsp::sinc(d) * crate::dsp::kaiser(d / 8.0, 11.0)
                });
                let sum = taps.iter().sum::<f64>();
                taps.iter_mut().for_each(|v| *v /= sum);
                taps
            }).collect(),
            spectrum: fft.make_output_vec(),
            time: fft.make_input_vec(),
            scratch: vec![Complex64::default(); size],
            fft, ifft,
            current: vec![0.0; N],
            next: vec![0.0; N],
            ar: vec![0.0; N],
            lift: vec![0.0; N],
        }
    }

    pub fn corrections(&self, x: &[f64], i: usize, stride: usize, model: Model) -> (f64, f64) {
        if matches!(model, Model::None) { return (0.0, 0.0); }
        let correction = |j: usize| {
            let a = x[j].abs();
            let at = j / stride;
            let t = (j % stride) as f64 / stride as f64;
            let interpolate = |v: &[f64]| {
                let b = if at + 1 < N { v[at+1] } else { 0.0 };
                v[at] + t * (b - v[at])
            };
            if let Model::Soft { knee, radius, .. } = model {
                let u = (a - knee) / radius;
                if u <= 0.21 { return 0.0; }
                // Fade in the correction above the uncertain knee.
                let ramp = ((u - 0.21) * 4.0).min(1.0);
                let amount = 0.5 - 0.5 * (std::f64::consts::PI * ramp).cos();
                return interpolate(&self.window) * amount * radius * (u.atanh() - u);
            }
            if !model.missing(a) { return 0.0; }
            let phase = j % stride;
            if phase == 0 { return self.lift[at]; }
            if at < 7 || at + 8 >= N { return interpolate(&self.lift); }
            // A correction has corners where a gap starts and ends. Instead
            // interpolate the restored, windowed signal between observations.
            // Project onto the actual native contact, including its sign.
            let mut value = 0.0;
            let taps = &self.phases[phase * (self.phases.len() / stride)];
            for (k, tap) in taps.iter().enumerate() {
                let n = at - 7 + k;
                let v = x[n * stride];
                value += tap * (self.window[n] * v + self.lift[n].copysign(v));
            }
            (value * x[j].signum() - a * interpolate(&self.window)).max(0.0)
        };
        (correction(i), correction(i + HOP * stride))
    }

    pub fn estimate(&mut self, x: &[f64], model: Model) -> f32 {
        if matches!(model, Model::None | Model::Soft { .. }) { return model.confidence(); }
        self.lift.fill(0.0);
        let peak = x.iter().fold(0.0_f64, |m, v| m.max(v.abs()));
        let exact_or_cluster = matches!(model, Model::Hard { .. } | Model::Partial { .. });
        if exact_or_cluster && !model.missing(peak) { return 0.0; }
        let ar = &mut self.solver;
        if exact_or_cluster && ar.resonance(x) {
            for &i in &ar.missing {
                self.lift[i] = self.window[i] * (ar.x[i].abs() - x[i].abs());
            }
            return 1.0;
        }
        if matches!(model, Model::Partial { .. }) { return 0.0; }
        ar.missing.clear();
        ar.missing.extend((0..N).filter(|&i| model.missing(x[i].abs())));
        if ar.missing.is_empty() || ar.missing.len() > N * 2 / 3 { return 0.0; }
        ar.rebuild(x);
        let mut energy = 0.0;
        let mut weight = 0.0;
        for &i in &ar.missing {
            let h = (ar.x[i].abs() - x[i].abs()).max(0.0);
            self.ar[i] = self.window[i] * h;
            energy += self.ar[i].powi(2);
            weight += self.window[i].powi(2);
        }
        let rms = (energy / (weight + 1e-15)).sqrt();
        let noise = self.innovations(x, peak);
        let roughness = x.windows(3).map(|v| (v[2]-2.0*v[1]+v[0]).powi(2)).sum::<f64>();
        let long = self.solver.missing.windows(64).any(|r| r[63] - r[0] == 63);
        let predictable = noise < 1e-6 * peak || (long && roughness < 0.0001 * peak * peak * N as f64);
        let mix = if predictable { 0.0 } else { self.sparse(x, peak, rms) };
        let weak = (rms + noise) < 0.003 * peak;
        let mut used = false;
        for &i in &self.solver.missing {
            let h = (self.next[i].abs() - self.window[i] * x[i].abs()).max(0.0);
            let predicted = self.ar[i] + mix * (h - self.ar[i]);
            self.lift[i] = predicted.max(self.lift[i]);
            used |= self.lift[i] > 0.0;
        }
        if !used { return 0.0; }
        model.confidence() * if weak { 0.65 } else if noise > rms { 0.8 } else { 0.96 }
    }

    /// With a broad spectrum, least squares can put *all* unknowns back
    /// on the bound. Estimate the unobserved positive tail in that case.
    fn innovations(&mut self, x: &[f64], peak: f64) -> f64 {
        let ar = &mut self.solver;
        let b = ar.model();
        if b[0] <= 0.0 { return 0.0; }
        let mut variance = 0.0;
        for i in 32..N-32 {
            let mut error = b[0] * ar.x[i];
            for k in 1..=32 { error += b[k] * (ar.x[i-k] + ar.x[i+k]); }
            self.time[i] = error / b[0];
            variance += (self.time[i] * self.window[i]).powi(2);
        }
        let sigma = (variance / (N as f64 * 0.375)).sqrt();
        if sigma < 0.005 * peak { return sigma; }
        // Approximate mean of a normal conditional on exceeding a bound.
        // Use nearby innovations for a transient, cap a noise-only guess.
        for &i in &ar.missing {
            if !(32..N-32).contains(&i) { continue; }
            let local = &self.time[i.saturating_sub(80).max(32)..(i+81).min(N-32)];
            let s = (crate::dsp::dot(local, local) / local.len() as f64).sqrt();
            let d = self.time[i] * x[i].signum() - (ar.x[i].abs() - x[i].abs());
            let tail = s * s / (1.26 * s + d.max(0.0) + 1e-15);
            self.lift[i] = self.window[i] * tail.min(0.125 * peak);
        }
        sigma
    }

    /// Accelerated projected shrinkage with a decreasing scale. Compare
    /// spectral concentration against the AR start before trusting the result.
    fn sparse(&mut self, x: &[f64], peak: f64, rms: f64) -> f64 {
        for i in 0..N {
            self.current[i] = self.window[i] * self.solver.x[i];
        }
        self.next.copy_from_slice(&self.current);
        let mut scale = N as f64 * peak * 0.015;
        let mut reference = 0.0;
        let mut treble = 0.0;
        let mut total = 0.0;
        const ROUNDS: usize = 50;
        for j in 0..=ROUNDS {
            self.time.copy_from_slice(&self.current);
            self.fft.process_with_scratch(&mut self.time, &mut self.spectrum, &mut self.scratch).unwrap();
            if j == 0 || j == ROUNDS {
                let score: f64 = self.spectrum.iter().map(|v| v.norm_sqr().sqrt().sqrt()).sum();
                // A lower global score can hide a new band of noise above
                // 10 kHz. Reject a doubling of upper octave power. On broad
                // transients, short holes favour the local predictor.
                let high: f64 = self.spectrum[480..].iter().map(|v| v.norm_sqr()).sum();
                if j == ROUNDS {
                    let better = (reference - score) / (reference + 1e-15);
                    if high > 2.0 * treble + total * 1e-12 { return 0.0; }
                    if treble > total * 0.000025 && rms > peak * 0.08 &&
                        !self.solver.missing.windows(12).any(|r| r[11] - r[0] == 11) {
                        return ((better - 0.04) / 0.04).clamp(0.0, 1.0);
                    }
                    let gate = if rms < peak * 0.045 { 0.006 } else { 0.018 };
                    return ((better - 0.001) / gate).clamp(0.0, 1.0);
                }
                reference = score;
                treble = high;
                total = self.spectrum.iter().map(|v| v.norm_sqr()).sum();
            }
            for v in &mut self.spectrum {
                *v *= scale * scale / ((scale * scale + v.norm_sqr()) * N as f64);
            }
            self.ifft.process_with_scratch(&mut self.spectrum, &mut self.time, &mut self.scratch).unwrap();
            for &i in &self.solver.missing {
                let bound = x[i].abs() * self.window[i];
                let v = ((self.current[i] - self.time[i]) * x[i].signum()).clamp(bound, 2.0 * bound).copysign(x[i]);
                self.current[i] = if j+1 == ROUNDS { v } else { v + 0.8 * (v - self.next[i]) };
                self.next[i] = v;
            }
            scale *= 0.86;
        }
        0.0
    }
}
