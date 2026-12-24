// SPDX-License-Identifier: MIT
//! Low-pass filters for upsampling: a sinc shaped by a Kaiser window.
//!
//! Upsampling by L puts L - 1 zeros after each sample, which leaves copies ("images") of the music above half the source
//! rate. The filter removes them. The ideal one is an endless sinc; the window ends it, and Kaiser's formulas give the
//! length and the shape for a wanted attenuation and transition width (J. F. Kaiser, 1974; also in Oppenheim and Schafer,
//! "Discrete-Time Signal Processing").

use std::f64::consts::PI;
use dsp_api::{Fir, FirDesign, Phase};

/// One design rule for every rate: all three figures scale with the source rate.
#[derive(Clone, Copy, Debug)]
pub struct Kaiser {
    pub name: &'static str,
    /// The end of the flat part and the start of full attenuation, as a share of the source rate.
    pub pass: f64,
    pub stop: f64,
    /// Kaiser's formulas are approximations: at the very edge of the stop band it is up to 3 dB less.
    pub attenuation_db: f64,
}

/// Flat to 20 kHz at 44.1 kHz, everything from 22.05 kHz removed. About 200 taps for each step of the factor.
pub const KAISER: Kaiser = Kaiser { name: "kaiser", pass: 0.4535, stop: 0.5, attenuation_db: 140.0 };
/// Flat to 21.6 kHz at 44.1 kHz.
pub const KAISER_LONG: Kaiser = Kaiser { name: "kaiser-long", pass: 0.49, stop: 0.5, attenuation_db: 140.0 };

/// The modified Bessel function I0, by its power series.
fn bessel_i0(x: f64) -> f64 {
    let (mut sum, mut term, mut k) = (1.0, 1.0, 1.0);
    while term > sum * 1e-17 {
        term *= (x / (2.0 * k)) * (x / (2.0 * k));
        sum += term;
        k += 1.0;
    }
    sum
}

impl FirDesign for Kaiser {
    fn name(&self) -> &'static str {
        self.name
    }

    /// Offers a whole factor of 2, 4, 8, 16, 32 or 64.
    fn design(&self, source_hz: u32, output_hz: u32) -> Option<Fir> {
        if source_hz == 0 || output_hz % source_hz != 0 {
            return None;
        }
        let up = output_hz / source_hz;
        if !matches!(up, 2 | 4 | 8 | 16 | 32 | 64) {
            return None;
        }
        // Frequencies as a share of the output rate.
        let (pass, stop) = (self.pass / up as f64, self.stop / up as f64);
        let a = self.attenuation_db;
        let beta = 0.1102 * (a - 8.7);
        let order = ((a - 7.95) / (2.285 * 2.0 * PI * (stop - pass))).ceil() as usize;
        // An even order: an odd number of taps, so the centre is a whole sample.
        let order = order + order % 2;
        let centre = order as f64 / 2.0;
        let cutoff = pass + stop;
        let mut taps: Vec<f64> = (0..=order)
            .map(|n| {
                let t = n as f64 - centre;
                let sinc = if t == 0.0 { cutoff } else { (PI * cutoff * t).sin() / (PI * t) };
                sinc * bessel_i0(beta * (1.0 - (t / centre).powi(2)).max(0.0).sqrt())
            })
            .collect();
        let scale = up as f64 / taps.iter().sum::<f64>();
        taps.iter_mut().for_each(|t| *t *= scale);
        Some(Fir { name: self.name, up, down: 1, taps, centre, phase: Phase::Linear })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The gain in dB at `hz`, straight from the definition.
    fn gain_db(f: &Fir, hz: f64, rate: f64) -> f64 {
        let (mut re, mut im) = (0.0, 0.0);
        for (n, t) in f.taps.iter().enumerate() {
            let a = 2.0 * PI * hz / rate * (n as f64 - f.centre);
            re += t * a.cos();
            im += t * a.sin();
        }
        20.0 * (re.hypot(im) / f.up as f64).log10()
    }

    #[test]
    fn the_response_is_what_the_table_says() {
        for (d, source, output) in [(KAISER, 44_100, 705_600), (KAISER, 48_000, 96_000), (KAISER, 192_000, 768_000), (KAISER_LONG, 44_100, 352_800)] {
            let f = d.design(source, output).unwrap();
            let (fs, rate) = (source as f64, output as f64);
            assert_eq!(f.taps.len() % 2, 1);
            assert!((f.taps.iter().sum::<f64>() - f.up as f64).abs() < 1e-9);
            for i in 0..=60 {
                let g = gain_db(&f, d.pass * fs * i as f64 / 60.0, rate);
                assert!(g.abs() < 1e-5, "{} {source}: {g} dB in the pass band", d.name);
                let g = gain_db(&f, d.stop * fs + (rate / 2.0 - d.stop * fs) * i as f64 / 60.0, rate);
                assert!(g < -137.0, "{} {source}: {g} dB in the stop band", d.name);
            }
        }
    }

    #[test]
    fn other_ratios_are_not_offered() {
        for (s, o) in [(44_100, 768_000), (44_100, 44_100), (48_000, 144_000), (96_000, 48_000), (0, 48_000)] {
            assert!(KAISER.design(s, o).is_none(), "{s} to {o}");
        }
    }
}
