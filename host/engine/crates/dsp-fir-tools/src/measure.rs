// SPDX-License-Identifier: MIT
//! What a finished filter does, measured on its taps.
//!
//! Levels are in dB relative to the level at DC, frequencies in Hz, times in ms. Time figures follow the definitions of a
//! public set of measurements, so that they can be laid beside it: the filter's impulse at half of full scale is stored in
//! 32 bits, and ringing counts from the edge of the main lobe.
// SOURCE: public | Sautium, HQPlayer atlas v1 (2026), method page, https://sautium.net/hqplayer/atlas/method/

use crate::exact::{cos_turn, sin_turn, sum};
use realfft::RealFftPlanner;
use dsp_api::Fir;

#[derive(Clone, Debug)]
pub struct Figures {
    pub taps: usize,
    /// From the first tap to `centre`.
    pub delay_ms: f64,
    /// The last frequency at which the response still is above -0.1, -3, -6, -100 and -240 dB.
    pub edges: [f64; 5],
    /// Highest minus lowest response between 20 Hz and 20 kHz, or 0.9 of the lower Nyquist frequency if that is lower.
    pub ripple: f64,
    /// Highest level from the lower Nyquist frequency upwards: what is left of the worst image or alias.
    pub images: f64,
    /// Highest lobe after the first null of the stopband. An FFT in 64 bits sees no deeper than about -300 dB.
    pub lobes: f64,
    /// Ringing above -60, -100 and -140 dB of the peak, before and after the main lobe.
    pub before: [f64; 3],
    pub after: [f64; 3],
    /// First to last sample that is not zero in 32 bits.
    pub nonzero_ms: f64,
}

fn db(gain: f64) -> f64 {
    20.0 * gain.abs().max(1e-30).log10()
}

/// Magnitude at one frequency, 1 at DC, by a direct compensated sum. `table_hz` is source rate * up.
pub fn gain(fir: &Fir, hz: f64, table_hz: f64) -> f64 {
    let step = (hz / table_hz * 2f64.powi(64)) as u64; // turns per tap
    let part = |f: fn(u64) -> f64| sum(fir.taps.iter().zip(0u64..).map(|(h, n)| h * f(step.wrapping_mul(n))));
    part(cos_turn).hypot(part(sin_turn)) / fir.up as f64
}

/// Magnitude in dB at k * table_hz / size, k = 0..=size/2.
pub fn spectrum(fir: &Fir, size: usize) -> Vec<f64> {
    let fft = RealFftPlanner::new().plan_fft_forward(size);
    let mut x = fir.taps.clone();
    x.resize(size, 0.0);
    let mut y = fft.make_output_vec();
    fft.process(&mut x, &mut y).expect("sizes match");
    y.iter().map(|v| db(v.norm() / fir.up as f64)).collect()
}

/// The top of a lobe from three levels in dB around it: its place in grid steps from the middle one, and its level.
/// With four points per lobe the level is right to about 0.03 dB.
// SOURCE: common | the vertex of the parabola through three points
fn lobe_top(three: &[f64]) -> (f64, f64) {
    let [a, b, c] = [three[0], three[1], three[2]].map(|v| 10f64.powf((v - three[1]) / 20.0));
    let offset = 0.5 * (a - c) / (a - 2.0 * b + c);
    (offset, three[1] + db(b - 0.25 * (a - c) * offset))
}

pub fn figures(fir: &Fir, source_hz: u32) -> Figures {
    let table_hz = source_hz as f64 * fir.up as f64;
    let nyquist = source_hz as f64 / 2.0 * (fir.up as f64 / fir.down as f64).min(1.0);

    // SOURCE: common | zero-padding: at least four points per lobe, so that none is missed
    let size = (4 * fir.taps.len()).next_power_of_two();
    let s = spectrum(fir, size);
    let hz = |bin: usize| bin as f64 / size as f64 * table_hz;
    let bin = |hz: f64| ((hz / table_hz * size as f64) as usize).min(size / 2);
    let top = |v: &[f64]| v.iter().fold(f64::NEG_INFINITY, |a, &b| a.max(b));

    // The FFT finds the bin; bisection with direct sums finds the place in it, to a hundredth of a hertz.
    let level_at = |hz: f64| db(gain(fir, hz, table_hz));
    let edge = |level: f64| {
        let k = s.iter().rposition(|&v| v > level).unwrap_or(0);
        let (mut lo, mut hi) = (hz(k), hz(k + 1));
        // A later lobe may pass the level between two points of the grid.
        let peaks = (k + 1..s.len() - 1).rev().filter(|&p| s[p] >= s[p - 1] && s[p] > s[p + 1]);
        if let Some((p, (offset, _))) = peaks.map(|p| (p, lobe_top(&s[p - 1..=p + 1]))).find(|(_, top)| top.1 > level) {
            let null = p + s[p..].windows(2).position(|w| w[1] > w[0]).unwrap_or(1);
            (lo, hi) = (hz(p) + offset * hz(1), hz(null));
        }
        while hi - lo > 0.01 {
            let mid = 0.5 * (lo + hi);
            if level_at(mid) > level { lo = mid } else { hi = mid }
        }
        0.5 * (lo + hi)
    };
    let stop = s.iter().rposition(|&v| v > -100.0).unwrap_or(0) + 1;
    let null = stop + s[stop.min(s.len())..].windows(2).position(|w| w[1] > w[0]).unwrap_or(0);
    let pass = &s[bin(20.0).max(1)..=bin(20_000f64.min(0.9 * nyquist))];

    let stored: Vec<f64> = fir.taps.iter().map(|v| (v * 2f64.powi(30)).round()).collect();
    let peak = (0..stored.len()).max_by(|&a, &b| stored[a].abs().total_cmp(&stored[b].abs())).unwrap_or(0);
    let outside = |i: &usize| stored[*i] * stored[peak] <= 0.0;
    let lobe_start = (0..peak).rev().find(outside).map_or(0, |i| i + 1);
    let lobe_end = (peak..stored.len()).find(outside).map_or(stored.len() - 1, |i| i - 1);
    let above = |least: f64| {
        let first = stored.iter().position(|v| v.abs() >= least).unwrap_or(peak);
        (first, stored.iter().rposition(|v| v.abs() >= least).unwrap_or(peak))
    };
    let ms = |samples: usize| samples as f64 / table_hz * 1e3;
    let ringing = [-60.0, -100.0, -140.0].map(|level: f64| above(stored[peak].abs() * 10f64.powf(level / 20.0)));
    let (first, last) = above(1.0);

    Figures {
        taps: fir.taps.len(),
        delay_ms: fir.centre / table_hz * 1e3,
        edges: [-0.1, -3.0, -6.0, -100.0, -240.0].map(edge),
        ripple: top(pass) + top(&pass.iter().map(|v| -v).collect::<Vec<_>>()),
        images: top(&s[bin(nyquist)..]),
        lobes: if null + 1 < s.len() { top(&s[null..]) } else { f64::NEG_INFINITY },
        before: ringing.map(|p| ms(lobe_start.saturating_sub(p.0))),
        after: ringing.map(|p| ms(p.1.saturating_sub(lobe_end))),
        nonzero_ms: ms(last - first + 1),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dsp_api::Phase;

    /// Linear interpolation: every figure can be written down.
    #[test]
    fn a_triangle() {
        let up = 4;
        let taps = [1.0, 2.0, 3.0, 4.0, 3.0, 2.0, 1.0].map(|v| v / 4.0).to_vec();
        let fir = Fir { name: "triangle", up, down: 1, taps, centre: 3.0, phase: Phase::Linear };
        let f = figures(&fir, 48_000);
        assert_eq!((f.taps, f.before, f.after), (7, [0.0; 3], [0.0; 3]));
        assert!((f.delay_ms - 3.0 / 192.0).abs() < 1e-12 && (f.nonzero_ms - 7.0 / 192.0).abs() < 1e-12);
        // (sin(4x) / (4 sin x))^2 with x = pi f / 192 kHz
        let exact = |hz: f64| {
            let x = std::f64::consts::PI * hz / 192_000.0;
            ((4.0 * x).sin() / (4.0 * x.sin())).powi(2)
        };
        for hz in [1.0, 1_000.0, 20_000.0, 50_000.0, 90_000.0] {
            assert!((gain(&fir, hz, 192_000.0) - exact(hz)).abs() < 1e-15);
        }
        assert!((db(exact(f.edges[1])) + 3.0).abs() < 1e-5);
        assert!((f.images - db(exact(24_000.0))).abs() < 0.3); // the grid is coarse for seven taps
    }
}
