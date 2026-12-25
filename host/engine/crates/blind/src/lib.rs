// SPDX-License-Identifier: MIT
//! A blind listening test for one person, without any sound: who may know what, when it ends, and what the answers show.
//! The page is docs/dsp/listening-test.md.
//!
//! * [`Session`]: the check of ear and system, the rounds, the answers. It holds the key, and gives it out only when all is over.
//! * [`Limits`]: when a test may end. Tables from a linear program; every figure told to the listener is computed from them exactly.
//! * [`Key`]: the hidden order, drawn before the first round and sealed with a checksum that is shown at once.
//!
//! `std` only, no clock, no thread: the caller brings the time and the random bits, so a simulated listener runs the same code.

mod limits;
mod sealed;
mod session;
mod sha256;
mod share;

pub use limits::{Interval, Limits, NEVER, Rates, Stop};
pub use sealed::{Coins, Key, SystemCoins};
pub use session::{Button, CONTROL_ROUNDS, Control, Outcome, Phase, Plan, Refused, Round, Session, Side, Task, Verdict, control_pass_rate};
pub use sha256::sha256_hex;
pub use share::expected_share;
