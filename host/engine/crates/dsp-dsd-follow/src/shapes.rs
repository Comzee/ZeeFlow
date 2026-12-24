// SPDX-License-Identifier: MIT
//! The five shapes: where the zeros and poles of each noise transfer function are, for quiet and for loud music, and how much dither it gets.
use crate::chain::{Chain, Poles, Vec8, dot};

/// The modulators, by name.
pub const ALL: [&str; 5] = ["five-follow", "five-follow-deep", "seven-follow", "seven-follow-deep", "seven-follow-wide"];

/// The shape for one DSD rate, or `None` for an unknown name or a rate at which it is not offered. DSD64 to DSD2048 in both families.
///
/// From DSD128 up a shape is the same picture at every rate, stretched in frequency: all angles are per sample, and twice the rate gives twice the quiet bandwidth. At DSD64 there is no bandwidth
/// to spare, and the zeros go where the audio band is quietest.
// SOURCE: public | that a shape may simply scale with the rate, and that some change their zeros at the lowest: curves of the Sautium HQPlayer atlas v1, 2026, CC BY 4.0, https://sautium.net/hqplayer/atlas/
// SOURCE: own | docs/dsp/dsd-follow-notes.md "The shapes": what the zeros for DSD64 gain, and the lowest rates
pub fn shape(name: &str, dsd_hz: u32) -> Option<Shape> {
    let multiple = [44_100, 48_000].iter().find(|base| dsd_hz % *base == 0).map(|base| dsd_hz / base).filter(|m| m.is_power_of_two() && (64..=2048).contains(m))?;
    let (shape, lowest) = match name {
        "five-follow" => (FIVE, 64),
        "five-follow-deep" => (FIVE_DEEP, 256),
        "seven-follow" => (SEVEN, 64),
        "seven-follow-deep" => (SEVEN_DEEP, 256),
        "seven-follow-wide" => (SEVEN_WIDE, 128),
        _ => return None,
    };
    let zeros = if multiple == 64 { AUDIO_ZEROS[shape.zeros.len() - 2] } else { shape.zeros };
    (multiple >= lowest).then_some(Shape { zeros, ..shape })
}

/// One noise transfer function, or a row of them for rising input level.
#[derive(Clone, Copy, Debug)]
pub struct Shape {
    /// Angles of the zero pairs, radians per sample: two for fifth order, three for seventh. One more zero is at DC.
    pub zeros: &'static [f64],
    /// Half-width of the uniform dither at the quantiser, whose output is ±1.
    pub dither: f64,
    /// (modulation up to which this loop is meant to work, its poles), quiet to loud, evenly spaced.
    pub steps: &'static [(f64, Poles)],
}

/// Zeros for DSD64 that make the noise from 0 to 20 kHz least, for fifth and seventh order.
// SOURCE: common | the roots of the Legendre polynomials P5 and P7 (0.538469, 0.906180; 0.405845, 0.741531, 0.949108) times the band edge, 2π · 20 kHz / 2.8224 MHz; R. Schreier, Delta-Sigma Toolbox, `ds_optzeros`
const AUDIO_ZEROS: [&[f64]; 2] = [&[0.023975, 0.040346], &[0.018070, 0.033016, 0.042258]];

/// Loops made between each two steps.
// SOURCE: own | docs/dsp/dsd-follow-notes.md "Following the level": with 4 or fewer the change of weights itself upsets a loud loop; 64 are not much better
const BETWEEN: usize = 16;

/// The states are held within this many times their rms value.
// SOURCE: own | docs/dsp/dsd-follow-notes.md "Overload": 3.5 trips in normal use, from 6 up a real overload does more harm
const HOLD: f64 = 4.5;

impl Shape {
    /// First and last modulation of the row.
    pub fn levels(&self) -> (f64, f64) { (self.steps[0].0, self.steps[self.steps.len() - 1].0) }

    /// Poles and state limits of every loop, evenly spaced in modulation.
    pub fn loops(&self) -> Vec<(Poles, Vec8)> {
        let chain = Chain::new(self.zeros);
        let between = self.steps.windows(2).flat_map(|s| (0..BETWEEN).map(move |i| s[0].1.towards(&s[1].1, i as f64 / BETWEEN as f64)));
        between.chain([self.steps[self.steps.len() - 1].1]).map(|p| (p, limits(&chain, &p))).collect()
    }
}

/// `HOLD` times the rms value of each state in the linear loop whose quantiser adds white noise; no limit for the first.
// SOURCE: common | linear model of the loop: the power of a state is the energy of its response to one unit of quantiser error
fn limits(chain: &Chain, poles: &Poles) -> Vec8 {
    let w = chain.weights(poles);
    let mut x = chain.advance(&[0.0; 8], 1.0);
    let mut energy = [0.0; 8];
    for _ in 0..20_000 {
        for (e, x) in energy.iter_mut().zip(&x) { *e += x * x; }
        x = chain.advance(&x, -dot(&w, &x));
    }
    std::array::from_fn(|i| if i == 0 { f64::INFINITY } else { HOLD * QUANTISER_ERROR * energy[i].sqrt() })
}

/// Rms error of a one-bit quantiser with a Gaussian input at half modulation, seen as gain plus noise.
// SOURCE: public | L. Risbo, "Sigma-Delta Modulators: Stability Analysis and Optimization", PhD thesis, DTU, 1994, eq. 6.15, https://orbit.dtu.dk/files/5274022/Binder1.pdf
const QUANTISER_ERROR: f64 = 0.6;

const fn poles(real: f64, a: (f64, f64), b: (f64, f64), c: (f64, f64)) -> Poles { Poles { real, pairs: [a, b, c] } }
const NONE: (f64, f64) = (0.0, 0.0);
// SOURCE: own | design/fit.py found zeros and poles by running this code against the masks, design/constants.py printed them; docs/dsp/dsd-follow-notes.md "The shapes"
// SOURCE: public | the masks: idle noise curves of the Sautium HQPlayer atlas v1, 2026, CC BY 4.0, https://sautium.net/hqplayer/atlas/, listed in design/masks.py
// SOURCE: own | dither: docs/dsp/dsd-follow-notes.md "Dither"
const FIVE_DEEP: Shape = Shape {
    zeros: &[0.005245, 0.011034],
    dither: 0.08,
    steps: &[
        (0.4, poles(0.942616, (0.738014, 0.334706), (0.975497, 0.192949), NONE)),
        (0.8, poles(0.892012, (0.825494, 0.374683), (0.995621, 0.051116), NONE)),
    ],
};
const SEVEN_WIDE: Shape = Shape {
    zeros: &[0.015763, 0.030611, 0.055986],
    dither: 0.04,
    steps: &[
        (0.4, poles(0.791131, (0.821076, 0.258236), (0.968328, 0.172469), (0.923334, 0.040766))),
        (0.8, poles(0.92537, (0.937162, 0.130511), (0.991926, 0.080689), (0.924286, 0.037952))),
    ],
};
const SEVEN_DEEP: Shape = Shape {
    zeros: &[0.002753, 0.006635, 0.027549],
    dither: 0.04,
    steps: &[
        (0.4, poles(0.790087, (0.810702, 0.271517), (0.964998, 0.169859), (0.939235, 0.033544))),
        (0.8, poles(0.929706, (0.904058, 0.156381), (0.991401, 0.07751), (0.943664, 0.053227))),
    ],
};
const FIVE: Shape = Shape {
    zeros: &[0.010984, 0.039448],
    dither: 0.08,
    steps: &[
        (0.0, poles(0.594897, (0.818059, 0.350492), (0.955516, 0.16637), NONE)),
        (0.4, poles(0.620394, (0.844937, 0.312627), (0.950652, 0.15469), NONE)),
        (0.8, poles(0.839202, (0.919036, 0.175743), (0.98281, 0.085222), NONE)),
    ],
};
const SEVEN: Shape = Shape {
    zeros: &[0.013895, 0.027823, 0.041316],
    dither: 0.04,
    steps: &[
        (0.0, poles(0.889864, (0.740594, 0.369005), (0.96984, 0.153512), (0.935562, 0.137087))),
        (0.4, poles(0.892385, (0.764735, 0.329832), (0.963573, 0.158939), (0.936267, 0.108014))),
        (0.8, poles(0.938647, (0.89203, 0.146838), (0.972295, 0.081625), (0.98611, 0.077129))),
    ],
};
