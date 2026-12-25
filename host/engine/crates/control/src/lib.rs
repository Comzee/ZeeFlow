// SPDX-License-Identifier: MIT
//! The host's control server: the interface of `player/control-api.md` over the player core.
//!
//! - [`engine`]: the [`engine::Engine`] trait the player core implements, and [`engine::activate`], the only way an output opens.
//! - [`host`]: the rules, without a socket: session, queue, levels, guards, status.
//! - [`request`], [`json`], [`http`]: what comes in, checked.
//! - [`trial`]: the blind listening test, which keeps its secret.
//! - `keep`: the file that keeps the DSP choices over a restart.
//! - [`server`]: the listeners, a fixed number of threads, the event streams.
//! - `fake` (feature `fake`): an engine without audio, for tests and for writing a player.

pub mod engine;
#[cfg(feature = "fake")]
pub mod fake;
pub mod host;
pub mod http;
pub mod json;
pub mod keep;
pub mod request;
pub mod server;
pub mod trial;
