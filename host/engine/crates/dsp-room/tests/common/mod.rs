// SPDX-License-Identifier: MIT
//! An invented room for the tests: resonances whose poles are the same at every place and whose strength is not, over a direct
//! sound that differs from place to place. Fast enough to be made anew in every test.
#![allow(dead_code)]

use std::f64::consts::TAU;
use std::path::{Path, PathBuf};

pub const RATE: u32 = 4000;

/// Random numbers from -1 to 1 that are the same on every run.
pub struct Random(pub u64);
impl Random {
    pub fn next(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 52) as f64 - 1.0
    }
}

/// A folder of its own under the target folder's temporary place, empty.
pub fn folder(name: &str) -> PathBuf {
    let f = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("room-{name}"));
    let _ = std::fs::remove_dir_all(&f);
    std::fs::create_dir_all(&f).unwrap();
    f
}
pub fn wav(path: &Path, rate: u32, x: &[f64]) {
    let bytes = (x.len() * 8) as u32;
    let mut f = Vec::with_capacity(44 + bytes as usize);
    f.extend(b"RIFF");
    f.extend((36 + bytes).to_le_bytes());
    f.extend(b"WAVEfmt \x10\0\0\0\x03\0\x01\0");
    f.extend(rate.to_le_bytes());
    f.extend((rate * 8).to_le_bytes());
    f.extend(b"\x08\0\x40\0data");
    f.extend(bytes.to_le_bytes());
    x.iter().for_each(|x| f.extend(x.to_le_bytes()));
    std::fs::write(path, f).unwrap();
}

/// Frequency and seconds to fall by 60 dB.
pub const MODES: [(f64, f64); 7] = [(31.0, 0.9), (43.5, 1.1), (58.0, 0.8), (71.0, 0.7), (88.0, 0.6), (113.0, 0.5), (137.0, 0.5)];

pub struct Room {
    /// [place][side]: how strongly each resonance is heard there.
    strength: Vec<[[f64; 7]; 2]>,
    late: Vec<[f64; 2]>,
}
impl Room {
    /// Places near each other: the strengths differ by some 20 %.
    pub fn new(seed: u64, places: usize) -> Room {
        let mut r = Random(seed * 7919 + 13);
        (0..20).for_each(|_| { r.next(); });
        let base: [[f64; 7]; 2] = [0, 1].map(|_| std::array::from_fn(|_| 0.03 * (0.4 + r.next().abs()) * if r.next() > 0.0 { 1.0 } else { -1.0 }));
        let strength = (0..places).map(|_| base.map(|b| b.map(|a| a * (1.0 + 0.2 * r.next())))).collect();
        Room { strength, late: (0..places).map(|_| [0, 1].map(|_| 0.007 + 0.0005 * r.next())).collect() }
    }
    /// Sound pressure `t` seconds after the pulse, without the direct sound.
    fn ringing(&self, place: usize, side: usize, t: f64) -> f64 {
        if t < 0.0 { return 0.0 }
        MODES.iter().zip(&self.strength[place][side]).map(|((f, t60), a)| a * (-6.9078 / t60 * t).exp() * (TAU * f * t).sin()).sum()
    }
    /// The impulse response: the direct sound with its band limited by a high-pass at 35 Hz, and the resonances.
    pub fn response(&self, place: usize, side: usize, rate: u32) -> Vec<f64> {
        let fs = rate as f64;
        let late = self.late[place][side];
        let mut x: Vec<f64> = (0..(2.5 * fs) as usize).map(|i| self.ringing(place, side, i as f64 / fs - late) * 4000.0 / fs).collect();
        let at = ((late * fs) as usize, (late * fs).fract());
        x[at.0] += 1.0 - at.1;
        x[at.0 + 1] += at.1;
        // Second order, Butterworth, as a closed box.
        let k = (std::f64::consts::PI * 35.0 / fs).tan();
        let n = 1.0 / (1.0 + 2f64.sqrt() * k + k * k);
        let (a1, a2) = (2.0 * (k * k - 1.0) * n, (1.0 - 2f64.sqrt() * k + k * k) * n);
        let (mut s1, mut s2) = (0.0, 0.0);
        for v in &mut x {
            let y = n * *v + s1;
            s1 = -2.0 * n * *v - a1 * y + s2;
            s2 = n * *v - a2 * y;
            *v = y;
        }
        x
    }
    pub fn write(&self, folder: &Path) {
        for p in 0..self.strength.len() {
            for (s, name) in ["left", "right"].iter().enumerate() {
                let mut r = Random((p * 2 + s) as u64 + 99);
                let x: Vec<f64> = self.response(p, s, RATE).iter().map(|x| x + 1e-5 * r.next()).collect();
                wav(&folder.join(format!("{name}-{}.wav", p + 1)), RATE, &x);
            }
        }
    }
}
/// A folder with a measured room of `places` places.
pub fn measured(name: &str, seed: u64, places: usize) -> PathBuf {
    let f = folder(name);
    Room::new(seed, places).write(&f);
    f
}

/// How far the measured levels of two folders lie apart in dB, twelfths of an octave from 25 to 280 Hz, after taking off one
/// common level: the mean (rms) and the largest. Curves of corrections are not compared: where the target does not care, two of
/// them may differ by a decibel or two and do the same.
pub fn responses_apart(a: (&Path, &dsp_room::Options), b: (&Path, &dsp_room::Options)) -> (f64, f64) {
    use dsp_room::{measure, spectrum::band_power};
    let [a, b] = [a, b].map(|(f, o)| measure::read(f, o).unwrap().spots);
    let mut d = Vec::new();
    for (p, q) in a.iter().zip(&b) {
        for (s, t) in p.sides.iter().zip(&q.sides) {
            for i in 0..42 {
                let level = |x: &measure::Side| 10.0 * band_power(&x.spectrum, 25.0 * 2f64.powf(i as f64 / 12.0), 1.0 / 12.0).log10();
                d.push(level(s) - level(t));
            }
        }
    }
    let mean = d.iter().sum::<f64>() / d.len() as f64;
    ((d.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / d.len() as f64).sqrt(), d.iter().map(|x| (x - mean).abs()).fold(0.0, f64::max))
}

/// What a setup does in the true room: rms deviation of the third octaves from 40 to 250 Hz from the level at 300 to 480 Hz, in dB.
/// One loudspeaker, and both. The bands are worked out here once more, apart from the crate.
pub fn evenness(room: &Path, tone: &str) -> [f64; 2] {
    use num_complex::Complex64 as C;
    let spots = dsp_room::measure::read(room, &dsp_room::Options { timing: dsp_room::Timing::Same, ..Default::default() }).unwrap().spots;
    let value = |band: &str, key: &str| band.split_whitespace().find_map(|w| w.strip_prefix(key)).unwrap().parse::<f64>().unwrap();
    let pipes: Vec<Vec<(f64, f64, f64)>> = tone.lines().filter(|l| l.starts_with("pipe")).map(|l| l.split('>').filter(|b| b.contains("peak")).map(|b| (value(b, "f="), value(b, "q="), value(b, "g="))).collect()).collect();
    let gain = |side: usize, f: f64| pipes[side].iter().map(|(at, q, g)| { let (s, a) = (C::new(0.0, f / at), 10f64.powf(g / 40.0)); (s * s + s * a / q + 1.0) / (s * s + s / (a * q) + 1.0) }).product::<C>();
    let mut sum = [0.0; 2];
    for p in &spots {
        let [l, r]: [Vec<C>; 2] = std::array::from_fn(|s| p.sides[s].spectrum.iter().enumerate().map(|(k, c)| c * gain(s, k as f64 * 0.25)).collect());
        let both: Vec<C> = l.iter().zip(&r).map(|(l, r)| 0.5 * (l + r)).collect();
        for (x, one) in [(&l, true), (&r, true), (&both, false)] {
            let level = |a: f64, b: f64| { let (a, b) = ((4.0 * a) as usize, (4.0 * b) as usize); 10.0 * (x[a..b].iter().map(|c| c.norm_sqr()).sum::<f64>() / (b - a) as f64).log10() };
            let middle = level(300.0, 480.0);
            let e = (0..9).map(|i| 40.0 * 2f64.powf(i as f64 / 3.0)).map(|f| (level(f * 0.891, f * 1.122) - middle).powi(2)).sum::<f64>() / 9.0;
            if one { sum[0] += 0.5 * e.sqrt() } else { sum[1] += e.sqrt() }
        }
    }
    sum.map(|s| s / spots.len() as f64)
}
