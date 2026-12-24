// SPDX-License-Identifier: MIT
//! The engine's side of the ZeeFlow sender (`host/sender/include/zf_sender.h`).
//!
//! * `ffi`: the raw declarations, one for one with the header.
//! * `sender`: the safe wrapper (`Sender`, `Output`, the `Source` trait the pull callback becomes, `Listener`).
//! * `types`: errors, the output's options, events, the read-only `Status`.
//! * `fake` (only when the recording fake is linked): its script and record API, for tests.
//!
//! `build.rs` links `libzfsender.a` from `ZF_SENDER_LIB_DIR` when that is set; without it a debug build links the recording fake
//! (`LINKED_FAKE`), and a release build is refused unless `ZF_SENDER_ALLOW_FAKE=1` says the fake is meant. The interface has no volume
//! call and this crate adds none.

pub mod ffi;
pub mod sender;
pub mod types;

#[cfg(zf_fake)]
pub mod fake;

pub use sender::{CloseFailed, IgnoreEvents, Listener, Output, Pull, Sender, Source, library_api_version};
pub use types::{Error, Event, EventKind, Format, OutputOptions, Reason, Result, State, Status, check_abi_version};

/// True when the library behind this crate is the recording fake, not the product's sender.
pub const LINKED_FAKE: bool = cfg!(zf_fake);
