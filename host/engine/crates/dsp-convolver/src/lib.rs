// SPDX-License-Identifier: MIT
//! The engine's one convolver: runs any [`Fir`] at any whole-number rate ratio, up, down or 1:1, on a stream.
//!
//! What a filter crate and the host need is this:
//!
//! * [`resamplers`]`(&fir, channels)`: one [`Resampler`] per channel. Its type is that of a
//!   [`Convolver`](dsp_api::registry::Convolver), so `registry.add_fir(design, Arc::new(dsp_convolver::resamplers))` is all
//!   it takes to put a design into the registry.
//! * [`convolver`]`(options)`: the same with a limit on the block, or with the filter's delay left in.
//! * [`two_stage`]`(design, stages, options)`: a filter for the registry that works in two stages, the chosen filter first
//!   and a light one after it. For high output rates, and with [`BRIDGED`] for going from the 44.1 to the 48 kHz family with a
//!   design that only offers doublings.
//! * [`processes`]`(&fir, channels, options)`: a filter at one rate (an equaliser, a room correction) as a [`Process`].
//!
//! Output `m` belongs to input time `m * down / up`, and `n` inputs give exactly `ceil(n * up / down)` outputs: the filter's
//! delay is already taken off, for every ratio. Channels share the tables. After the making nothing allocates, locks or
//! calls the system, and the size of the blocks fed in changes no bit of the output.
//!
//! How it works, how fast it is and what to choose: docs/dsp/resampling.md.
//!
//! ```
//! use dsp_api::{Fir, Phase};
//! // a (poor) filter that doubles the rate: straight lines between the samples
//! let fir = Fir { name: "lines", up: 2, down: 1, taps: vec![0.5, 1.0, 0.5], centre: 1.0, phase: Phase::Linear };
//! let mut left = dsp_convolver::resamplers(&fir, 1).unwrap().remove(0);
//! let mut out = Vec::new();
//! left.process(&[0.0, 1.0, 0.0], &mut out);
//! left.flush(&mut out);
//! assert_eq!(out, [0.0, 0.5, 1.0, 0.5, 0.0, 0.0]);
//! ```

pub mod cost;
mod direct;
mod kernels;
pub mod light;
pub mod plan;
pub mod route;
mod same_rate;
mod transform;

use dsp_api::registry::{Convolver, MakeFilter};
use dsp_api::{Fir, FirDesign, Process, Resampler};
use std::sync::Arc;

pub use plan::{Channel, Options, Plan, PlanError, Run, Timing};
pub use route::{BRIDGED, Stages, TWO_STAGE, TWO_STAGE_FOR_DSD};
pub use same_rate::SameRate;

fn channels_of(plan: &Arc<Plan>, channels: usize) -> Vec<Box<dyn Resampler>> {
    (0..channels).map(|_| Box::new(plan.channel()) as Box<dyn Resampler>).collect()
}

/// One resampler per channel for `fir`, run the fastest way, delay taken off. `None` for a filter that is empty or has a
/// number in it that is not finite; [`Plan::new`] says which.
pub fn resamplers(fir: &Fir, channels: usize) -> Option<Vec<Box<dyn Resampler>>> {
    Some(channels_of(&Plan::new(&[fir], &Options::default()).ok()?, channels))
}

/// [`resamplers`] with other options.
pub fn convolver(options: Options) -> Convolver {
    Arc::new(move |fir, channels| Some(channels_of(&Plan::new(&[fir], &options).ok()?, channels)))
}

/// A filter for [`Registry::add_filter`](dsp_api::Registry::add_filter): `design` does the band edge, a light filter the
/// rest of the way to the output rate. With [`Stages::One`] the same as a design with a [`convolver`].
pub fn two_stage(design: Arc<dyn FirDesign + Send + Sync>, stages: Stages, options: Options) -> MakeFilter {
    Arc::new(move |source_hz, output_hz, channels| Some(channels_of(&route::convert(&*design, source_hz, output_hz, stages, &options).ok()?, channels)))
}

/// One [`Process`] per channel for a filter at one rate. `None` for a filter that changes the rate, or a bad one.
/// Set `options.max_block` where a short delay counts: what a transform collects is delay here.
pub fn processes(fir: &Fir, channels: usize, options: &Options) -> Option<Vec<Box<dyn Process>>> {
    let plan = Plan::new(&[fir], &Options { timing: Timing::Whole, ..*options }).ok()?;
    (0..channels).map(|_| SameRate::new(&plan).map(|p| Box::new(p) as Box<dyn Process>)).collect()
}
