// SPDX-License-Identifier: MIT
//! How long a change must take for the music at hand.
//!
//! What a change throws onto other frequencies depends on what is there: a loud organ note needs 80 ms, a hi-hat 6. [`Ear`] looks at the difference
//! between the old and the new signal over the next 90 ms, band by band, and takes the shortest of nine lengths at which all bands together stay under
//! the threshold of hearing by 3 dB. Masking by the music is not counted on: whatever goes on around it, the change alone could not be heard.

use std::f64::consts::TAU;

/// The longest a change ever takes: enough to go unheard at 100 dB SPL from a bass tone at full scale to its opposite. To turn one off, 80 ms do.
pub const LONGEST_S: f64 = 0.090;

const LENGTHS: [f64; 9] = [0.006, 0.010, 0.015, 0.022, 0.032, 0.045, 0.060, 0.080, LONGEST_S];
const BANDS: usize = 17;
const EDGES: [f64; BANDS + 1] = [0.0, 50.0, 100.0, 150.0, 200.0, 300.0, 400.0, 550.0, 750.0, 1000.0, 1400.0, 2000.0, 2800.0, 4000.0, 5600.0, 8000.0, 11000.0, 16000.0];
/// For each length the loudest tone (dB, 0 = a sine at full scale) in each band that it hides.
// SOURCE: own | design/lengths.py, from the threshold of ISO 389-7 at 100 dB SPL for full scale and the curve of curve.rs
#[rustfmt::skip]
const LEVELS: [[f32; BANDS]; LENGTHS.len()] = [
    [-51.6, -57.5, -61.2, -63.6, -66.1, -67.0, -67.0, -66.7, -64.7, -61.6, -57.6, -53.0, -38.6, -11.9, 4.8, 19.2, 25.0], // 6 ms
    [-49.3, -56.2, -60.0, -62.1, -64.0, -64.2, -64.1, -62.5, -58.5, -52.4, -41.4, -14.7, -8.4, 4.4, 6.7, 18.4, 26.4], // 10 ms
    [-47.5, -54.6, -58.0, -59.5, -60.3, -60.3, -59.1, -55.2, -47.2, -33.4, -10.4, -3.5, 1.7, 1.8, 6.4, 19.9, 28.7], // 15 ms
    [-45.1, -51.6, -54.1, -54.7, -54.7, -53.3, -49.5, -40.0, -16.6, -5.6, 1.6, -0.7, -0.7, 2.0, 8.7, 22.9, 31.8], // 22 ms
    [-40.8, -45.8, -46.8, -46.7, -45.4, -38.7, -25.7, -11.4, -4.5, 3.8, 0.6, -0.4, 0.3, 4.3, 10.9, 24.4, 34.8], // 32 ms
    [-33.5, -35.7, -35.7, -32.7, -25.8, -10.2, -5.3, 1.2, 4.9, 3.8, 1.5, 1.1, 2.4, 6.7, 14.2, 28.6, 37.8], // 45 ms
    [-21.6, -21.7, -16.7, -6.0, -5.0, -2.7, 1.9, 3.0, 3.0, 4.1, 3.0, 2.7, 2.3, 6.5, 16.0, 31.4, 40.7], // 60 ms
    [2.4, 2.4, 1.8, 1.6, 4.6, 4.2, 2.4, 2.0, 2.8, 5.1, 4.0, 2.7, 6.8, 11.2, 19.0, 33.5, 43.1], // 80 ms
    [8.4, 5.9, 4.7, 6.4, 5.4, 3.4, 2.0, 2.0, 3.2, 5.6, 3.8, 5.4, 7.9, 12.4, 17.1, 34.6, 44.5], // 90 ms
];

/// How much of its share a change still takes from another one that begins `seconds` later.
// SOURCE: own | the ear gathers sound over some 0.2 s, the ruler (design/heard.py) over half a second with soft ends; whole for half of that
pub fn left_of(seconds: f64) -> f64 {
    ((0.5 - seconds) / 0.25).clamp(0.0, 1.0)
}

/// Points of the transform: 46 to 93 ms, depending on the rate.
const POINTS: usize = 4096;

/// Listens to what a change takes away and brings, and says how long it must last. Allocates only in [`Ear::new`].
pub struct Ear {
    rate_hz: f64,
    /// Samples that are averaged into one: what is left has 44.1 to 88.2 thousand a second.
    every: usize,
    window: Vec<f64>,
    turn: Vec<(f64, f64)>,
    re: Vec<f64>,
    im: Vec<f64>,
    /// Loudest share of what each length allows, over what was heard since [`Ear::clear`].
    needed: [f64; LENGTHS.len()],
}

impl Ear {
    pub fn new(rate_hz: u32) -> Ear {
        let every = (rate_hz as usize / 44_100).max(1);
        Ear {
            rate_hz: rate_hz as f64,
            every,
            // SOURCE: common | the Hann window
            window: (0..POINTS).map(|i| 0.5 - 0.5 * (TAU * (i as f64 + 0.5) / POINTS as f64).cos()).collect(),
            turn: (0..POINTS / 2).map(|i| (TAU * i as f64 / POINTS as f64).sin_cos()).map(|(s, c)| (c, -s)).collect(),
            re: vec![0.0; POINTS],
            im: vec![0.0; POINTS],
            needed: [0.0; LENGTHS.len()],
        }
    }

    /// Samples it wants to hear: the longest change.
    pub fn span(&self) -> usize {
        (self.rate_hz * LONGEST_S) as usize
    }

    pub fn clear(&mut self) {
        self.needed = [0.0; LENGTHS.len()];
    }

    /// One channel's difference between the old and the new: `difference(i)` for samples 0 to `n`. A channel at a time; the worst one counts.
    pub fn hear(&mut self, n: usize, difference: impl Fn(usize) -> f64) {
        let points = (n / self.every).min(POINTS);
        self.re.fill(0.0);
        self.im.fill(0.0);
        // What there is lies in the middle of the window. A piece shorter than that looks wider in the spectrum: on the safe side.
        let from = (POINTS - points) / 2;
        let mut sound = true;
        for p in 0..points {
            let sum: f64 = (0..self.every).map(|k| difference(p * self.every + k)).sum();
            sound &= sum.is_finite();
            self.re[from + p] = sum / self.every as f64 * self.window[from + p];
        }
        if !sound {
            // No number: as long as can be.
            self.needed = [f64::INFINITY; LENGTHS.len()];
            return;
        }
        transform(&mut self.re, &mut self.im, &self.turn);
        let hz = self.rate_hz / self.every as f64 / POINTS as f64;
        // A sine of size 1 has its energy in three points under this window: 3/8 x POINTS^2 / 4 in all.
        let one = 0.375 * (POINTS * POINTS) as f64 / 4.0;
        let mut shares = [0.0; LENGTHS.len()];
        for (band, edge) in EDGES.windows(2).enumerate() {
            let points = |hz_at: f64| ((hz_at / hz).ceil() as usize).min(POINTS / 2);
            let energy: f64 = (points(edge[0])..points(edge[1])).map(|k| self.re[k] * self.re[k] + self.im[k] * self.im[k]).sum::<f64>() / one;
            for (share, levels) in shares.iter_mut().zip(&LEVELS) {
                *share += energy / 10f64.powf(levels[band] as f64 / 10.0);
            }
        }
        self.needed.iter_mut().zip(shares).for_each(|(n, s)| *n = n.max(s));
    }

    /// The length in samples, and the share it takes of what goes unheard, as an amplitude: 1 is all of it but the margin. `spent`: the share that the changes
    /// just before have taken ([`left_of`]). In the ear they add up, at worst in step. If nothing is left the change takes its longest time.
    pub fn length(&self, spent: f64) -> (usize, f64) {
        let i = self.needed.iter().position(|n| n.sqrt() + spent <= 1.0).unwrap_or(LENGTHS.len() - 1);
        ((LENGTHS[i] * self.rate_hz) as usize, self.needed[i].sqrt().min(10.0))
    }

    /// Whether a jump would be heard: the shortest length on offer hides less than a jump needs, so this asks for the energy above it.
    pub fn is_quiet(&self) -> bool {
        self.needed[0] <= 1.0
    }
}

/// The discrete Fourier transform in place, length a power of two.
// SOURCE: common | Cooley and Tukey, radix 2
fn transform(re: &mut [f64], im: &mut [f64], turn: &[(f64, f64)]) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut half = 1;
    while half < n {
        let step = n / (2 * half);
        for start in (0..n).step_by(2 * half) {
            for k in 0..half {
                let (c, s) = turn[k * step];
                let (a, b) = (start + k, start + k + half);
                let (x, y) = (re[b] * c - im[b] * s, re[b] * s + im[b] * c);
                (re[b], im[b]) = (re[a] - x, im[a] - y);
                (re[a], im[a]) = (re[a] + x, im[a] + y);
            }
        }
        half *= 2;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn needs(rate: u32, tones: &[(f64, f64)]) -> f64 {
        let mut ear = Ear::new(rate);
        ear.hear(ear.span(), |i| tones.iter().map(|(hz, db)| 10f64.powf(db / 20.0) * (TAU * hz * i as f64 / rate as f64 + hz).sin()).sum());
        ear.length(0.0).0 as f64 / rate as f64
    }

    /// Small steps are short alone. One behind the other they would add up to a sound: together they stay within what one may take.
    #[test]
    fn steps_that_follow_each_other_share_what_goes_unheard() {
        for hz in [40.0, 100.0, 400.0, 1000.0, 4000.0] {
            let mut ear = Ear::new(44_100);
            let (mut steps, mut lengths) = (Vec::new(), Vec::new());
            for n in 0..30 {
                // 3 dB down each time, from full scale on, ten a second.
                let size = 10f64.powf(-3.0 * n as f64 / 20.0) * (1.0 - 10f64.powf(-3.0 / 20.0));
                ear.clear();
                ear.hear(ear.span(), |i| size * (TAU * hz * i as f64 / 44_100.0).sin());
                let now = n as f64 / 10.0;
                let spent = steps.iter().map(|(at, share)| share * left_of(now - at)).sum::<f64>();
                let (length, share) = ear.length(spent);
                steps.push((now, share));
                lengths.push(length);
                // 3 dB of margin are 1.41.
                assert!(spent + share < 1.3, "{hz} Hz, step {n}: {}", spent + share);
            }
            assert!(lengths[2] >= lengths[0] && lengths[29] < lengths[0], "{hz} Hz: {lengths:?}");
        }
        assert_eq!((left_of(0.1), left_of(0.5), left_of(9.0)), (1.0, 0.0, 0.0));
    }

    #[test]
    fn a_bass_note_takes_long_and_a_hi_hat_does_not() {
        for rate in [44_100, 48_000, 96_000, 352_800, 705_600, 768_000] {
            assert_eq!((needs(rate, &[(40.0, 0.0)]) * 1000.0).round(), 80.0, "{rate}");
            assert_eq!((needs(rate, &[(300.0, 0.0)]) * 1000.0).round(), 80.0, "{rate}");
            assert_eq!((needs(rate, &[(40.0, 5.0)]) * 1000.0).round(), 90.0, "one bass tone and its opposite, {rate}");
            assert!(needs(rate, &[(1000.0, -10.0)]) < 0.033, "{rate}");
            assert!(needs(rate, &[(9000.0, 0.0)]) < 0.0101, "{rate}: {}", needs(rate, &[(9000.0, 0.0)]));
            assert!(needs(rate, &[(200.0, -70.0), (5000.0, -30.0)]) < 0.0101, "{rate}");
            assert!(needs(rate, &[]) < 0.007);
            // The bass decides, whatever lies over it.
            assert_eq!((needs(rate, &[(9000.0, -3.0), (60.0, -6.0)]) * 1000.0).round(), 80.0);
        }
    }

    #[test]
    fn more_level_never_takes_less_time() {
        for hz in [25.0, 47.0, 99.0, 210.0, 640.0, 1700.0, 5200.0, 15_000.0] {
            let times: Vec<f64> = (-90..=0).step_by(5).map(|db| needs(96_000, &[(hz, db as f64)])).collect();
            assert!(times.windows(2).all(|w| w[1] >= w[0]), "{hz}: {times:?}");
        }
    }

    #[test]
    fn what_is_no_number_takes_as_long_as_can_be() {
        for bad in [f64::NAN, f64::INFINITY, 1e300] {
            let mut ear = Ear::new(48_000);
            ear.hear(ear.span(), |i| if i == 77 { bad } else { 0.0 });
            assert_eq!(ear.length(0.0).0, 4320, "{bad}");
            assert!(ear.length(0.0).1.is_finite());
        }
        let mut ear = Ear::new(48_000);
        ear.hear(0, |_| panic!("nothing to ask for"));
        assert_eq!(ear.length(0.0), (288, 0.0));
    }

    #[test]
    fn the_transform_is_the_sum_it_stands_for() {
        let mut ear = Ear::new(48_000);
        let x: Vec<f64> = (0..POINTS).map(|i| ((i * i) as f64 * 0.37).sin()).collect();
        ear.re.copy_from_slice(&x);
        transform(&mut ear.re, &mut ear.im, &ear.turn);
        for k in [0usize, 1, 5, 700, 2048, 4095] {
            let (mut re, mut im) = (0.0, 0.0);
            x.iter().enumerate().for_each(|(i, x)| {
                let (s, c) = (TAU * ((i * k) % POINTS) as f64 / POINTS as f64).sin_cos();
                (re, im) = (re + x * c, im - x * s);
            });
            assert!((ear.re[k] - re).abs() < 1e-9 && (ear.im[k] - im).abs() < 1e-9, "{k}");
        }
    }
}
