// SPDX-License-Identifier: MIT
//! Long FIR filters and convolution for audio, in 64-bit, on a graphics card, with the processor as a stand-in that
//! takes over without a click. When it pays, and all figures: docs/dsp/graphics-card.md.
//!
//! * [`shared`]: what a player uses. It puts the card behind the ordinary convolution engine.
//! * [`Offload`]: the same by hand, with every setting.
//! * `card/card.cu`: the kernels. [`board`]: what another maker's card would have to answer.
//!
//! Without the feature `cuda` nothing of NVIDIA's is needed, neither to build nor to run, and all work stays on the processor.
//! With it the program still starts and plays on a computer without a card.

pub mod board;
#[cfg(feature = "cuda")]
mod cuda;
pub mod host;
pub mod layout;
mod offload;
pub mod shared;
mod stream;
#[cfg_attr(not(feature = "cuda"), allow(dead_code))]  // only the card needs its own tables; the tests always run
mod twiddle;
mod worker;

pub use offload::{cards, Offload, Opened, Outcome, Place, Placement, Settings, Which, Work};
pub use stream::{Channel, Counts};
pub use worker::OpenBoard;
