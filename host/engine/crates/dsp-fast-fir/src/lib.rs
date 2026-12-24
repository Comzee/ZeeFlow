// SPDX-License-Identifier: MIT
//! The adjustable convolver: a filter run by a plan of your choice, or by the cheapest one for a wait you allow.
//!
//! For every day there is `dsp-convolver`, which needs no choices. This one is for
//!
//! * **a long filter that must answer at once**: a million taps after 6 ms at a tenth of what equal blocks cost,
//! * **exact sums**: in double-double every output sample is the true sum, correctly rounded,
//! * **playing with the lengths**: transform, block, overlap-add or -save, blocks per cycle, threads.
//!
//! [`convolver`]`(settings)` fits into the registry like `dsp_convolver::convolver`, and keeps the same promises: the delay of
//! the filter is taken off, `n` inputs give exactly `ceil(n * up / down)` outputs. [`processes`] is for a filter at one rate.
//! [`options`] names two settings for the host to offer. Below them [`stream::FastFir`] gives the whole convolution as it is.
//!
//! | plan | meaning |
//! |---|---|
//! | `direct` | the plain sum; no waiting, the load grows with the taps |
//! | `save:TRANSFORM:BLOCK:BLOCKS` | overlap-save; as many partitions as the filter needs, `BLOCKS` blocks per cycle |
//! | `add:TRANSFORM:BLOCK:BLOCKS` | overlap-add, the same otherwise |
//! | `graded-save:BLOCK:GROWTH`, `graded-add:..` | small blocks first, then `GROWTH` times larger ones, and so on: short wait, moderate load |
//!
//! Which to take, with figures: docs/dsp/convolver.md.
//!
//! ```
//! use dsp_api::{Fir, Phase};
//! use dsp_fast_fir::{Settings, convolver};
//! let fir = Fir { name: "lines", up: 2, down: 1, taps: vec![0.5, 1.0, 0.5], centre: 1.0, phase: Phase::Linear };
//! let settings = Settings { plan: Some("save:64:32:1".parse().unwrap()), ..Settings::default() };
//! let mut left = convolver(settings)(&fir, 1).unwrap().remove(0);
//! let mut out = Vec::new();
//! left.process(&[0.0, 1.0, 0.0], &mut out);
//! left.flush(&mut out);
//! assert!(out.iter().zip([0.0, 0.5, 1.0, 0.5, 0.0, 0.0]).all(|(a, b)| (a - b).abs() < 1e-15) && out.len() == 6);
//! ```

mod aligned;
mod direct;
mod engine;
pub mod exact;
pub mod measure;
pub mod num;
pub mod plan;
pub mod pool;
pub mod roots;
mod simd;
pub mod spectrum;
pub mod stream;
pub mod transform;

pub use aligned::{Settings, convolver, options, processes};
