// SPDX-License-Identifier: MIT
//! What the crate asks of a graphics card. `cuda.rs` answers it for NVIDIA cards; another maker's card needs only this.

use crate::host::Stage;
use std::{fmt, sync::Arc};

/// Why a card could not do something.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CardError(pub String);

impl fmt::Display for CardError { fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { f.write_str(&self.0) } }
impl std::error::Error for CardError {}

/// A card as the user sees it in a list.
#[derive(Clone, Debug)]
pub struct CardInfo {
    /// Number for [`Which::Number`](crate::Which::Number).
    pub number: u32,
    pub name: String,
    /// Compute capability times ten on NVIDIA cards.
    pub capability: u32,
    pub memory_total: u64,
    pub memory_free: u64,
}

/// An opened card. All calls come from the one worker thread that opened it.
pub trait Board {
    /// Card memory that `open` would take, in bytes.
    fn bytes(&self, stages: &[Arc<Stage>], channels: usize) -> u64;
    /// Card memory that is free now, in bytes.
    fn free_bytes(&self) -> Result<u64, CardError>;
    /// Loads a filter. All memory is taken here, none while streaming.
    fn open(&mut self, stages: &[Arc<Stage>], channels: usize, slots: usize) -> Result<Box<dyn BoardChain>, CardError>;
    /// Told about every buffer that will be passed to `start`, to page-lock it. Failure only costs speed.
    fn pin(&mut self, _memory: *mut f64, _len: usize) -> bool { false }
    fn unpin(&mut self, _memory: *mut f64) {}
    /// Makes trouble on purpose.
    fn drill(&mut self, drill: Drill) -> Result<(), CardError>;
}

/// A filter on a card.
pub trait BoardChain {
    /// Queues one cycle of `channel` and returns without waiting for it. `input` holds one old block and the new cycle;
    /// the result goes to `output`, or nowhere if that is null. `fresh` forgets all earlier input.
    ///
    /// # Safety
    /// Both buffers must stay valid and untouched until `poll` for this channel and slot returns something other
    /// than `Ok(false)`.
    unsafe fn start(&mut self, channel: usize, slot: usize, input: *const f64, output: *mut f64, fresh: bool) -> Result<(), CardError>;
    /// Whether the work of `slot` is finished.
    fn poll(&mut self, channel: usize, slot: usize) -> Result<bool, CardError>;
}

/// Trouble to rehearse: what the player does when it happens can be tried at home.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Drill {
    /// The card is held by other work for this many milliseconds.
    Busy(u32),
    /// The program's work on the card crashes; the card is lost to it until it is started again.
    Crash,
}
