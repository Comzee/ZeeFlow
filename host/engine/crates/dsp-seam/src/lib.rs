// SPDX-License-Identifier: MIT
//! Changes in the middle of the music, without a gap and without a click. What each is for, with figures:
//! docs/dsp/chain-changes.md.
//!
//! * [`Seam`]: one channel's filter that can be exchanged while the music runs, for another filter or for the filter of a track
//!   with another source rate, as long as the output rate stays.
//! * [`Between`]: from one version of the same music to another, for blind listening tests (docs/dsp/listening-test.md).
//! * [`end_dsd`]: ends a 1-bit stream so that the change to the silence pattern is not heard.

mod between;
mod filter;
mod quiet_end;

pub use between::Between;
pub use filter::{Next, Seam};
pub use quiet_end::{end as end_dsd, end_bytes, SILENCE_BYTE};
