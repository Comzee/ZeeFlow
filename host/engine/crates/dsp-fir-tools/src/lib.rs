// SPDX-License-Identifier: MIT
//! What the FIR design crates share.
//!
//! * [`exact`]: sine, sinc, exponential and sums from `+ - * /` only, so that a table has the same bits on every machine.
//! * [`stages`]: large and odd conversion ratios in two steps with small tables.
//! * [`wide`]: the same functions in 106 bits, and a plain FFT for both kinds of number.
//! * [`window`]: the Kaiser window and a low-pass made with it.
//! * [`phase`]: minimum- and mixed-phase versions of a linear-phase low-pass.
//! * [`measure`]: one way to measure a finished [`dsp_api::Fir`], so that figures of different filters compare.
//!
//! Every formula and constant has a `SOURCE:` line: `public` (a paper, a standard, a page), `common` (any textbook) or
//! `own` (worked out here; the line says where).

pub mod exact;
pub mod measure;
pub mod phase;
pub mod stages;
pub mod wide;
pub mod window;
