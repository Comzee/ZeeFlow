// SPDX-License-Identifier: MIT
//! The filter `clear`: a low-pass whose fall is drawn by many small steps.
//!
//! With t in samples of the lower of the two rates and |t| <= HALF,
//!
//! ```text
//! h(t) = g * I0(BETA sqrt(1 - (t / HALF)^2)) * sum of  weight_j * sin(pi cut_j t) / (pi t)
//! ```
//!
//! Each term alone is a windowed sinc whose response falls from 1 to 0 within a narrow, smooth step at `cut_j`. All weights are
//! positive and add up to 1, so the whole response only ever falls: it is never above 0 dB. How the weight is spread over the
//! steps decides how fast the ringing dies away; design/edge.py finds the spread with the shortest ringing.

use dsp_api::{Fir, FirDesign, Phase};
use dsp_fir_tools::exact::{ratio, sin_turn, sum};
use dsp_fir_tools::wide::{Double, Real, bessel_i0_of_square};
use std::f64::consts::PI;

/// The window on each side of the peak, in samples of the lower rate: 60 ms at 44.1 kHz.
// SOURCE: own | docs/dsp/clear.md "How it works"
pub const HALF: f64 = 2646.0;
/// Shape of the Kaiser window: a stopband under the rounding of 64-bit taps.
pub const BETA: f64 = 40.0;

/// The steps lie evenly between these two, in Hz for a lower rate of 44,100 Hz. The last one ends at 22,050 Hz.
// SOURCE: own | design/edge.py: half the width of a step, sqrt(BETA^2 + pi^2) / (2 pi 60 ms) = 106.4 Hz, inside 20,900 and 22,050 Hz
pub const FIRST_HZ: f64 = 21_006.430_041_520_416;
pub const LAST_HZ: f64 = 21_943.569_958_479_584;
pub const STEPS: u32 = 124;

/// (number of the step, its weight); the others have none.
// SOURCE: own | printed by design/edge.py
#[rustfmt::skip]
const WEIGHTS: [(u32, f64); 82] = [
    (0, 7.2670624891670044e-06), (3, 8.759083543748242e-06), (4, 3.743676645942812e-05), (7, 9.712219698919527e-05), (8, 6.769640795266695e-05),
    (10, 0.00010124026248907888), (11, 0.0003311323995773604), (13, 4.485515586093538e-05), (14, 0.0008649670635814137), (17, 0.001698497525279482),
    (19, 9.794425139660569e-05), (20, 0.00283634312396097), (22, 0.0005017254635313809), (23, 0.004267427826944187), (25, 0.001389039780993322),
    (26, 0.005960672590967306), (28, 0.0029342192234106117), (29, 0.007855501399573714), (31, 0.005305391754668282), (32, 0.009828679989791745),
    (34, 0.008692764719110619), (35, 0.011634909449423005), (37, 0.013374730865611889), (38, 0.01279613372959104), (40, 0.01997988273036924),
    (41, 0.012132761978152284), (43, 0.03156073833574907), (44, 0.0010714893763650469), (45, 0.01438586481871631), (46, 0.028861876100001762),
    (48, 0.024864538426262364), (49, 0.025133807280351396), (51, 0.03805961401490996), (52, 0.012133240595850485), (53, 0.012161859525123022),
    (54, 0.04089702824555843), (56, 0.03392467497805263), (57, 0.025132392685295716), (58, 0.0051935298460870005), (59, 0.04739355807254699),
    (61, 0.03472274979080336), (62, 0.02700318534969853), (63, 0.003746045947272223), (64, 0.04916655898353301), (66, 0.030571246381794308),
    (67, 0.031284955017105945), (69, 0.04259825022392813), (70, 0.011187243086217208), (71, 0.012399175401249742), (72, 0.03879995785778334),
    (74, 0.02493488661818173), (75, 0.025831054861695513), (77, 0.02852686519664553), (78, 0.015933071591214883), (80, 0.032736767855405746),
    (82, 0.012243513757361593), (83, 0.020584205823827022), (85, 0.013143172944276325), (86, 0.013753841721658838), (88, 0.012054735009183179),
    (89, 0.008941206587211207), (91, 0.010230729184000347), (92, 0.0054807882220565644), (94, 0.008182074558624984), (95, 0.0030774267729108736),
    (97, 0.0061864170026566315), (98, 0.0015175837237403184), (100, 0.004405828831407163), (101, 0.0006072651355939812), (103, 0.0029185322335791492),
    (104, 0.00017078153957503418), (106, 0.001746137939953375), (107, 4.44664044376547e-05), (109, 0.000889170621772835),
    (110, 7.091373621266408e-05), (112, 0.0003399583492804953), (113, 0.00011683653220645358), (115, 6.862079959598588e-05),
    (116, 0.00010563111327961023), (119, 3.947236302406612e-05), (120, 9.673157155967151e-06), (123, 7.686670299616567e-06),
];

/// The filter.
#[derive(Clone, Copy, Debug)]
pub struct Clear;

/// Not normalised. In 64 bits the rounding of the series alone would lift the stopband from -315 to -294 dB.
fn window(u: f64) -> f64 {
    let u = Double::from(u);
    bessel_i0_of_square((Double::from(1.0) - u * u) * (BETA * BETA).into()).value()
}

/// A single table longer than this (2 GB) is refused; `stages` needs far less.
const MAX_TAPS: u64 = 1 << 28;

impl FirDesign for Clear {
    fn name(&self) -> &'static str {
        "clear"
    }

    /// The whole conversion in one table, for any two rates. Equal rates give a single tap: nothing to do.
    fn design(&self, source_hz: u32, output_hz: u32) -> Option<Fir> {
        let (up, down) = ratio(source_hz, output_hz)?;
        if up == down {
            return Some(Fir { name: "clear", up, down, taps: vec![1.0], centre: 0.0, phase: Phase::Linear });
        }
        let steps = up.max(down); // table steps per sample of the lower rate
        if 2 * HALF as u64 * steps as u64 > MAX_TAPS {
            return None;
        }
        let centre = HALF as usize * steps as usize;
        // Angles as fractions of a turn, 2^64 = one turn: the last tap is as exact as the first.
        // SOURCE: own | sin(pi cut t) with cut = hz / 22,050 turns by hz / 44,100 per sample
        let turn = |hz: f64| hz / 44_100.0 / steps as f64 * 2f64.powi(64);
        let (first, step) = (turn(FIRST_HZ) as u64, turn((LAST_HZ - FIRST_HZ) / (STEPS - 1) as f64) as u64);
        let mut taps = vec![0.0; 2 * centre + 1];
        for n in 1..=centre {
            let kernel = WEIGHTS.iter().map(|&(j, w)| w * sin_turn((first + step * j as u64).wrapping_mul(n as u64))).sum::<f64>();
            let tap = kernel * steps as f64 / (PI * n as f64) * window(n as f64 / centre as f64);
            taps[centre + n] = tap;
            taps[centre - n] = tap;
        }
        // At t = 0 a term is its cut.
        let cut = |j: u32| (FIRST_HZ + (LAST_HZ - FIRST_HZ) * j as f64 / (STEPS - 1) as f64) / 22_050.0;
        taps[centre] = WEIGHTS.iter().map(|&(j, w)| w * cut(j)).sum::<f64>() * window(0.0);
        let gain = up as f64 / sum(taps.iter().copied());
        taps.iter_mut().for_each(|t| *t *= gain);
        Some(Fir { name: "clear", up, down, taps, centre: centre as f64, phase: Phase::Linear })
    }
}
