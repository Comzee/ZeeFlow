// SPDX-License-Identifier: MIT
//! From the listener's filter to the DSD modulator's rate.
//!
//! The chosen filter shapes the sound and brings the music to 705.6 or 768 kHz ([`intermediate_rate`]). The steps here take
//! it from there to DSD64 .. DSD2048 (2.8 to 98.3 MHz), in either rate family, without a sound of their own.
//!
//! * [`filter`] makes the whole way, chosen filter included, one part for the registry. Everything runs in one
//!   [`dsp_convolver::Plan`], so the delay is taken off and lengths are exact.
//! * [`steps`] gives the filters alone, for a host that puts its own chain together.
//!
//! * [`options`] names the methods, for a setting of the host, with the text a listener reads.
//!
//! Which [`Method`], figures and reasons: docs/dsp/dsd-oversampling.md.

pub mod comb;
mod trig;

use comb::{SpreadComb, WIDEST_BAND, comb_gain, flatten, flatten_fir, order_for};
use dsp_api::registry::MakeFilter;
use dsp_api::{About, Cost, Fir, FirDesign, Resampler};
use dsp_convolver::{Options, Plan, light, route};
use std::sync::Arc;

/// How the points between the samples are computed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Method {
    /// Deep only where the images of the music are, and falling gently above the music. The recommended one.
    SpreadComb,
    /// The polynomial through 16 to 40 neighbours: flat far above the music, but it also keeps more of what does not belong.
    Polynomial,
}

/// The methods by name, for the host's setting.
// SOURCE: own | the times: `cargo run --release --example routes`, 44.1 kHz to DSD256 (docs/dsp/dsd-oversampling.md)
pub fn options() -> [(&'static str, Method, About); 2] {
    let works = |source_hz: u32, dsd_hz: u32| intermediate_rate(source_hz).and_then(|from_hz| rates(from_hz, dsd_hz)).is_some();
    [
        (
            "spread-comb",
            Method::SpreadComb,
            About::new("Spread comb", "Quietens what a gentle filter leaves above 100 kHz, and is light with every source. Lowers the range above 100 kHz a little.", Cost::Low)
                .offers(works).measured_ns(0.67).recommended(),
        ),
        (
            "polynomial",
            Method::Polynomial,
            About::new("Polynomial", "Keeps your filter's own samples, and nearly everything up to 250 kHz. About twice the load with hi-res music.", Cost::Low)
                .offers(works).measured_ns(0.61),
        ),
    ]
}

/// DSD64 of the two families.
// SOURCE: public | DSD64 is 64 x 44.1 kHz (Scarlet Book); the 48 kHz family by analogy
const DSD64: [u32; 2] = [2_822_400, 3_072_000];

/// DSD64 of the family, if this is a DSD rate up to DSD2048.
fn dsd_base(hz: u32) -> Option<u32> {
    DSD64.into_iter().find(|&b| (0..=5).any(|k| b << k == hz))
}

/// The chosen filter should reach at least this rate ..
// SOURCE: public | HQPlayer Desktop manual 6.3.0, section 4.6, "minimum 16x intermediate rate" (16 x 44.1 kHz)
const LOWEST_INTERMEDIATE: u32 = 705_600;

/// .. and multiply the rate of its source by at least this.
// SOURCE: own | docs/dsp/dsd-oversampling.md "The rate in between": follows from `WIDEST_BAND`
const LOWEST_FIRST_RATIO: u32 = 4;

/// The rate the chosen filter should produce for a source of `source_hz`: 705.6 or 768 kHz for sources up to 192 kHz, four
/// times the source above that. [`steps`] takes any higher rate too, 16x of a 192 kHz source for example. `None` for a rate of
/// zero or one so high that it would not fit.
pub fn intermediate_rate(source_hz: u32) -> Option<u32> {
    let mut rate = source_hz.checked_mul(LOWEST_FIRST_RATIO).filter(|&r| r > 0)?;
    while rate < LOWEST_INTERMEDIATE {
        rate *= 2;
    }
    Some(rate)
}

/// The rates on the way: one step inside a family. Into the other family first to the lowest DSD rate that is not below
/// `from_hz`, so that the table of the fraction stays small.
// SOURCE: own | docs/dsp/dsd-oversampling.md "One step", "The other family"
fn rates(from_hz: u32, dsd_hz: u32) -> Option<Vec<u32>> {
    let base = dsd_base(dsd_hz)?;
    // Down only from one family's DSD64 to the other's: further would fold back what the chosen filter left over.
    if from_hz == 0 || (dsd_hz as f64) < 0.9 * from_hz as f64 {
        return None;
    }
    let mut rates = vec![from_hz];
    if dsd_hz % from_hz != 0 {
        rates.push((0..=5).map(|k| base << k).find(|&r| r >= from_hz || r == dsd_hz)?);
    }
    if rates[rates.len() - 1] != dsd_hz {
        rates.push(dsd_hz);
    }
    Some(rates)
}

/// The error a polynomial step may leave, 310 dB down.
// SOURCE: own | docs/dsp/dsd-oversampling.md "The polynomial"
const POLYNOMIAL_ERROR: f64 = 3.2e-16;

/// The filters to run one after the other on the output of the chosen filter, at `from_hz`, for music from a source of
/// `source_hz`. Empty when `from_hz` is the modulator's rate already.
///
/// `None` if `dsd_hz` is not DSD64 to DSD2048 of either family, or `from_hz` is below 4x the source or has no simple ratio to it.
///
/// Where the chain cannot go to 4x, as with a 352.8 kHz source at 705.6 kHz, give `source_hz.min(from_hz / 4)`: the images of
/// everything up to 88 kHz are then 300 dB down, those of what lies above less and less.
pub fn steps(method: Method, source_hz: u32, from_hz: u32, dsd_hz: u32) -> Option<Vec<Fir>> {
    let rates = rates(from_hz, dsd_hz)?;
    let content_hz = source_hz as f64 / 2.0;
    if source_hz == 0 || content_hz > from_hz as f64 * WIDEST_BAND {
        return None;
    }
    let pairs = rates.windows(2).map(|r| (r[0], r[1]));
    match method {
        Method::SpreadComb => {
            let design = SpreadComb { content_hz };
            let combs = pairs.clone().map(|(a, b)| design.design(a, b)).collect::<Option<Vec<_>>>()?;
            if combs.is_empty() {
                return Some(combs);
            }
            // one flattening filter, at the lowest rate, for all steps together
            let droop = |f: f64| {
                pairs.clone().map(|(a, b)| {
                    let (band, (up, _)) = (content_hz / a as f64, route::ratio(a, b));
                    comb_gain(f * from_hz as f64 / a as f64, up, order_for(band, up), band)
                }).product::<f64>()
            };
            let flat = flatten_fir(&flatten(droop, content_hz / from_hz as f64));
            Some(std::iter::once(flat).chain(combs).collect())
        }
        Method::Polynomial => pairs
            .map(|(a, b)| {
                let points = (4..=40).step_by(4).find(|&n| light::polynomial_error(n, content_hz / a as f64) <= POLYNOMIAL_ERROR)?;
                let (up, down) = route::ratio(a, b);
                (up <= comb::MOST_PHASES).then(|| light::polynomial(points, up, down))?
            })
            .collect(),
    }
}

/// The whole way from a source to the output as one part for [`Registry::add_filter`](dsp_api::Registry::add_filter). To a DSD
/// rate: `design` up to [`intermediate_rate`], then [`steps`]. To any other rate: `design` alone.
///
/// Whatever the output family is, `design` is only asked for a doubling of its own source rate.
pub fn filter(design: Arc<dyn FirDesign + Send + Sync>, method: Method, options: Options) -> MakeFilter {
    Arc::new(move |source_hz, output_hz, channels| {
        let mut chain = Vec::new();
        if dsd_base(output_hz).is_some() {
            let from_hz = intermediate_rate(source_hz)?;
            chain.push(design.design(source_hz, from_hz)?);
            chain.extend(steps(method, source_hz, from_hz, output_hz)?);
        } else {
            chain.push(design.design(source_hz, output_hz)?);
        }
        let plan = Plan::new(&chain.iter().collect::<Vec<_>>(), &options).ok()?;
        Some((0..channels).map(|_| Box::new(plan.channel()) as Box<dyn Resampler>).collect())
    })
}
