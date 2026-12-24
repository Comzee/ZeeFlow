// SPDX-License-Identifier: MIT
//! The six shapes: where the zeros and poles of each noise transfer function are, how much calmer it gets for loud music, and how much dither it has.
use crate::chain::{Chain, Poles, Vec8, dot};
use crate::modulator::INPUT_LIMIT;

/// The modulators, by name. All are run by [`Follow`](crate::Follow), only the last by [`Twin`](crate::Twin).
pub const ALL: [&str; 6] = ["five-follow", "five-follow-deep", "seven-follow", "seven-follow-deep", "seven-follow-wide", TWIN];
pub const TWIN: &str = "seven-twin";

/// The shape for one DSD rate, or `None` for an unknown name or a rate at which it is not offered. DSD64 to DSD2048 in both families.
///
/// A shape is the same picture at every rate, stretched in frequency: all angles are per sample, and twice the rate gives twice the quiet bandwidth. Only the zeros move at the lowest rates.
// SOURCE: public | that shapes scale with the rate, where their zeros are, and that some move them at DSD128: curves of the Sautium HQPlayer atlas v1, 2026, CC BY 4.0, https://sautium.net/hqplayer/atlas/
// SOURCE: own | docs/dsp/dsd-follow-notes.md "The rates": what the zeros for DSD64 and DSD128 gain, and the lowest rates
pub fn shape(name: &str, dsd_hz: u32) -> Option<Shape> {
    let multiple = [44_100, 48_000].iter().find(|base| dsd_hz % *base == 0).map(|base| dsd_hz / base).filter(|m| m.is_power_of_two() && (64..=2048).contains(m))?;
    let (shape, lowest) = match name {
        "five-follow" => (FIVE, 64),
        "five-follow-deep" => (FIVE_DEEP, 256),
        "seven-follow" => (SEVEN, 64),
        "seven-follow-deep" => (SEVEN_DEEP, 256),
        "seven-follow-wide" => (SEVEN_WIDE, 64),
        TWIN => (SEVEN_TWIN, 256),
        _ => return None,
    };
    let zeros = match (name, multiple) {
        ("five-follow", 64) => FIVE_AUDIO,
        ("seven-follow", 64) => SEVEN_AUDIO,
        ("seven-follow", 128) => SEVEN_128,
        _ => shape.zeros,
    };
    (multiple >= lowest).then_some(Shape { zeros, ..shape })
}

/// One noise transfer function, and how it calms down with rising input level.
#[derive(Clone, Copy, Debug)]
pub struct Shape {
    /// Angles of the zero pairs, radians per sample: two for fifth order, three for seventh. One more zero is at DC.
    pub zeros: &'static [f64],
    /// Half-width of the uniform dither at the quantiser, whose output is ±1: up to a modulation of `CALM_FROM`, and above.
    pub dither: [f64; 2],
    /// For quiet music, before [`calm`](Shape::calm) is applied.
    pub poles: Poles,
    /// How far out the poles still are at a modulation of `CALM_FROM` and every `CALM_STEP` above it; see [`Poles::calmed`].
    pub calm: &'static [f64],
}

/// Zeros for DSD64 that make the noise from 0 to 20 kHz least.
// SOURCE: common | the roots of the Legendre polynomials P5 and P7 (0.538469, 0.906180; 0.405845, 0.741531, 0.949108) times the band edge, 2π · 20 kHz / 2.8224 MHz; R. Schreier, Delta-Sigma Toolbox, `ds_optzeros`
const FIVE_AUDIO: &[f64] = &[0.023975, 0.040346];
const SEVEN_AUDIO: &[f64] = &[0.018070, 0.033016, 0.042258];
/// Zeros for DSD128.
// SOURCE: public | the notches of ASDM7 at DSD128, 13.6, 28.1 and 37.6 kHz, in the curve of the Sautium HQPlayer atlas v1, 2026, CC BY 4.0, https://sautium.net/hqplayer/atlas/
// SOURCE: own | docs/dsp/dsd-follow-notes.md "The rates": 6 to 13 dB less noise from 27 to 35 kHz for 0.2 to 0.5 dB more in the audio band
const SEVEN_128: &[f64] = &[0.01516, 0.0313, 0.0418];

/// Modulation up to which the poles for quiet music serve, -4.4 dBFS, and the distance of the numbers in a row.
// SOURCE: own | docs/dsp/dsd-follow-notes.md "Following the level": loops that begin to calm down at 0.4 run away under steady tones of 0.35 to 0.45
const CALM_FROM: f64 = 0.3;
const CALM_STEP: f64 = 0.1;
/// The rows for fifth order, for seventh, and for the wide seventh, 0.3 to 0.8.
// SOURCE: own | docs/dsp/dsd-follow-notes.md "Following the level": rows with which no loop slipped in 2.6·10^10 bits of music and tones within full scale, nor in 10^9 bits and more of hard signals at each level. The wide loop slips with the poles for quiet music as well, so its row starts below 1
const CALM_5: &[f64] = &[1.0, 0.94, 0.84, 0.68, 0.56, 0.5];
const CALM_7: &[f64] = &[1.0, 0.93, 0.84, 0.7, 0.55, 0.5];
const CALM_WIDE: &[f64] = &[0.97, 0.9, 0.82, 0.68, 0.55, 0.5];

/// Loops from one number of the row to the next.
// SOURCE: own | docs/dsp/dsd-follow-notes.md "Following the level": the step from loop to loop is 0.025, four times that upsets a loud loop
const BETWEEN: usize = 4;

/// The states are held within this many times their rms value.
// SOURCE: own | docs/dsp/dsd-follow-notes.md "Overload": 3.5 trips in normal use, from 6 up a real overload does more harm
const HOLD: f64 = 4.5;

impl Shape {
    /// The loop for a modulation; may lie beyond the last one.
    #[inline(always)]
    pub(crate) fn index(level: f64) -> usize { ((level - CALM_FROM) * (BETWEEN as f64 / CALM_STEP)) as usize } // a negative number becomes 0
    /// The largest modulation that loop `index` meets.
    pub(crate) fn served(index: usize) -> f64 { (CALM_FROM + CALM_STEP / BETWEEN as f64 * (index + 1) as f64).min(INPUT_LIMIT) }

    /// Poles and state limits of every loop, quiet to loud.
    pub fn loops(&self) -> Vec<(Poles, Vec8)> {
        let chain = Chain::new(self.zeros);
        let between = self.calm.windows(2).flat_map(|c| (0..BETWEEN).map(move |i| c[0] + (c[1] - c[0]) * i as f64 / BETWEEN as f64));
        between.chain(self.calm.last().copied()).map(|c| self.poles.calmed(c)).map(|p| (p, limits(&chain, &p))).collect()
    }
}

/// `HOLD` times the rms value of each state in the linear loop whose quantiser adds white noise; no limit for the first.
// SOURCE: common | linear model of the loop: the power of a state is the energy of its response to one unit of quantiser error
fn limits(chain: &Chain, poles: &Poles) -> Vec8 {
    let w = chain.weights(poles);
    let mut x = chain.advance(&[0.0; 8], 1.0);
    let mut energy = [0.0; 8];
    // the slowest poles have a radius of 0.991: after 4000 samples 1e-16 is left; far more would only grind through denormal numbers
    for _ in 0..4000 {
        for (e, x) in energy.iter_mut().zip(&x) { *e += x * x; }
        x = chain.advance(&x, -dot(&w, &x));
    }
    std::array::from_fn(|i| if i == 0 { f64::INFINITY } else { HOLD * QUANTISER_ERROR * energy[i].sqrt() })
}

/// Rms error of a one-bit quantiser with a Gaussian input at half modulation, seen as gain plus noise.
// SOURCE: public | L. Risbo, "Sigma-Delta Modulators: Stability Analysis and Optimization", PhD thesis, DTU, 1994, eq. 6.15, https://orbit.dtu.dk/files/5274022/Binder1.pdf
const QUANTISER_ERROR: f64 = 0.6;

const NONE: (f64, f64) = (0.0, 0.0);
// SOURCE: public | zeros: the notches in the idle noise of ASDM5, DSD5v2 256+fs, ASDM7, DSD7 256+fs and DSD7, in this order, in curves of the Sautium HQPlayer atlas v1, 2026, CC BY 4.0, https://sautium.net/hqplayer/atlas/
// SOURCE: own | the lower zeros of the two deep ones, which the published curves show as one wide notch from 0 Hz: docs/dsp/dsd-follow-notes.md "The shapes", 4 to 5 dB less noise in the audio band than with all of them at 0 Hz
// SOURCE: own | poles: design/fit.py found them by running this code against the same curves, design/constants.py printed them; docs/dsp/dsd-follow-notes.md "The shapes"
// SOURCE: own | dither: docs/dsp/dsd-follow-notes.md "Dither": more makes the loops slip, with less when loud the plain fifth order freezes at steady levels
const FIVE: Shape = Shape { zeros: &[0.01077, 0.03524], dither: [0.04, 0.04], poles: Poles { real: 0.605987, pairs: [(0.831248, 0.347987), (0.93708, 0.11762), NONE] }, calm: CALM_5 };
const FIVE_DEEP: Shape = Shape { zeros: &[0.005245, 0.01077], dither: [0.05, 0.05], poles: Poles { real: 0.815109, pairs: [(0.76025, 0.393089), (0.916432, 0.118258), NONE] }, calm: CALM_5 };
const SEVEN: Shape = Shape { zeros: &[0.01357, 0.02797, 0.0472], dither: [0.03, 0.015], poles: Poles { real: 0.762896, pairs: [(0.754912, 0.38532), (0.960887, 0.154112), (0.96716, 0.085706)] }, calm: CALM_7 };
const SEVEN_DEEP: Shape = Shape { zeros: &[0.002753, 0.006635, 0.02799], dither: [0.03, 0.015], poles: Poles { real: 0.762952, pairs: [(0.752071, 0.388511), (0.964666, 0.174281), (0.976657, 0.044228)] }, calm: CALM_7 };
const SEVEN_WIDE: Shape = Shape { zeros: &[0.0181, 0.03615, 0.0564], dither: [0.03, 0.015], poles: Poles { real: 0.762196, pairs: [(0.744352, 0.395972), (0.965249, 0.179374), (0.976004, 0.084006)] }, calm: CALM_WIDE };
/// For each of the two loops of [`Twin`](crate::Twin), which run at half the bit rate: angles per bit of its own.
// SOURCE: public | zeros: the notches of AMSDM7 512+fs, read as those of a loop at half the bit rate, same curves
// SOURCE: own | poles of `SEVEN`: docs/dsp/dsd-follow-notes.md "Two loops in turn"
const SEVEN_TWIN: Shape = Shape { zeros: &[0.0143, 0.0288, 0.0456], ..SEVEN };
