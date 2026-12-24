// SPDX-License-Identifier: MIT
//! From a pair of rates and a filter design to a plan, in one stage or two.

use dsp_api::{Fir, FirDesign};
use crate::light;
use crate::plan::{gcd, Options, Plan, PlanError};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Stages {
    /// The chosen filter does the whole conversion.
    One,
    /// The chosen filter works between the lower rate and one at least this many times higher; a
    /// light one does the rest. When no factor of 2 is left for the light one, this is `One`.
    Two { at_least: u32 },
    /// The chosen filter raises the rate `first` times, a [`light::bridge`] computes the output from there, at any ratio. So a
    /// filter that is only made for doublings also goes from 44.1 to 48, 192 or 768 kHz. On the way down the stages run in reverse order.
    Bridged { first: u32 },
}

/// First stage of the "-2s" form.
// SOURCE: public | HQPlayer Desktop manual 6.3.0, p. 37, row "*-2s": "at least a factor of 8"
pub const TWO_STAGE: Stages = Stages::Two { at_least: 8 };
/// First stage of the filters that always work in two stages towards DSD.
// SOURCE: public | same manual, section 4.6, e.g. p. 33: "two stages with minimum 16x intermediate rate"
pub const TWO_STAGE_FOR_DSD: Stages = Stages::Two { at_least: 16 };

/// Cross a rate family in either direction with a filter made only for doublings.
// SOURCE: own | why 8: docs/dsp/resampling.md "The bridge"
pub const BRIDGED: Stages = Stages::Bridged { first: 8 };

/// The light filter's factor: the largest power of two that leaves the chosen filter its share.
/// Powers of two keep the intermediate rate a usual one, which every design offers.
pub fn light_factor(source_hz: u32, output_hz: u32, stages: Stages) -> u32 {
    let Stages::Two { at_least } = stages else { return 1 };
    let (low, high) = (source_hz.min(output_hz) as u64, source_hz.max(output_hz) as u64);
    // the light filter is exact up to 1/8 of the intermediate rate, so the first stage is never below 8x
    // SOURCE: own | resampling-notes.md "Plan limits". With zero on both sides the divisibility loop has no end.
    if low == 0 { return 1; }
    let floor = low * at_least.max(8) as u64;
    let mut factor = 1u64;
    while high % (2 * factor) == 0 && high / (2 * factor) >= floor {
        factor *= 2;
    }
    factor as u32
}

/// The filters to run one after the other for this conversion.
pub fn chain(design: &dyn FirDesign, source_hz: u32, output_hz: u32, stages: Stages) -> Result<Vec<Fir>, PlanError> {
    if source_hz == 0 || output_hz == 0 { return Err(PlanError::Empty); }
    let ask = |from, to| design.design(from, to).ok_or(PlanError::NotOffered { source_hz: from, output_hz: to });
    if let Stages::Bridged { first } = stages {
        // SOURCE: common | transposition of cascaded interpolation and decimation. See resampling-notes.md "Reverse bridge".
        if output_hz < source_hz {
            let forward = chain(design, output_hz, source_hz, stages)?;
            return Ok(forward.iter().rev().map(reversed).collect());
        }
        let not_offered = PlanError::NotOffered { source_hz, output_hz };
        // the bridge is exact for signals oversampled 8 times
        let middle = source_hz.checked_mul(first.max(8)).filter(|_| output_hz > source_hz).ok_or(not_offered)?;
        if middle == output_hz {
            return Ok(vec![ask(source_hz, output_hz)?]);
        }
        let (up, down) = ratio(middle, output_hz);
        return Ok(vec![ask(source_hz, middle)?, light::bridge(up, down).ok_or(not_offered)?]);
    }
    let factor = light_factor(source_hz, output_hz, stages);
    // SOURCE: own | resampling-notes.md "Plan limits". 16 weights per phase, the same table budget as the bridge.
    if factor > 1 << 20 { return Err(PlanError::BadTaps); }
    Ok(if factor == 1 {
        vec![ask(source_hz, output_hz)?]
    } else if output_hz > source_hz {
        vec![ask(source_hz, output_hz / factor)?, light::upsampler(factor)]
    } else {
        vec![light::downsampler(factor), ask(source_hz / factor, output_hz)?]
    })
}

/// Designs, chooses how to run, and prepares a conversion.
pub fn convert(design: &dyn FirDesign, source_hz: u32, output_hz: u32, stages: Stages, options: &Options) -> Result<Arc<Plan>, PlanError> {
    let chain = chain(design, source_hz, output_hz, stages)?;
    Plan::new(&chain.iter().collect::<Vec<_>>(), options)
}

/// The filter for the opposite conversion. An upsampling filter from A to B Hz cuts at A/2 and runs
/// at a multiple of both rates; from B to A the same taps cut at A/2 again, which is the right
/// place to stop aliases. Only the scale differs.
// SOURCE: common | transposition of a multirate network turns an interpolator into a decimator
pub fn reversed(fir: &Fir) -> Fir {
    let scale = fir.down as f64 / fir.up as f64;
    Fir { up: fir.down, down: fir.up, taps: fir.taps.iter().map(|t| t * scale).collect(), ..fir.clone() }
}

/// `up / down` in lowest terms for a pair of rates.
pub fn ratio(source_hz: u32, output_hz: u32) -> (u32, u32) {
    let g = gcd(source_hz as usize, output_hz as usize).max(1) as u32;
    (output_hz / g, source_hz / g)
}
