// SPDX-License-Identifier: MIT
//! [`Board`] for NVIDIA cards, through the C interface of `card/card.h`.

use crate::{board::*, host::Stage, twiddle};
use realfft::num_complex::Complex;
use std::{ffi::{c_char, c_int, c_ulonglong, c_void, CStr}, ptr, sync::Arc};

#[repr(C)]
struct RawInfo { name: [c_char; 128], uuid: [u8; 16], capability: c_int, integrated: c_int, memory_total: c_ulonglong, memory_free: c_ulonglong }
#[repr(C)]
struct RawStage { up: c_int, down: c_int, log_block: c_int, parts: c_int, blocks_per_cycle: c_int, spectra: *const Complex<f64>, forward: *const Complex<f64>, inverse: *const Complex<f64> }

unsafe extern "C" {
    fn card_count(count: *mut c_int) -> c_int;
    fn card_describe(index: c_int, info: *mut RawInfo) -> c_int;
    fn card_error_text(error: c_int) -> *const c_char;
    fn card_open(index: c_int, urgent: c_int, out: *mut *mut c_void) -> c_int;
    fn card_close(card: *mut c_void);
    fn card_chain_bytes(stages: *const RawStage, count: c_int, channels: c_int) -> c_ulonglong;
    fn card_chain_open(card: *mut c_void, stages: *const RawStage, count: c_int, rows: *const Complex<f64>, channels: c_int, slots: c_int, out: *mut *mut c_void) -> c_int;
    fn card_chain_close(chain: *mut c_void);
    fn card_pin(memory: *mut c_void, bytes: c_ulonglong) -> c_int;
    fn card_unpin(memory: *mut c_void);
    fn card_start(chain: *mut c_void, channel: c_int, slot: c_int, input: *const f64, output: *mut f64, fresh: c_int) -> c_int;
    fn card_poll(chain: *mut c_void, channel: c_int, slot: c_int) -> c_int;
    fn card_drill(card: *mut c_void, kind: c_int, amount: c_int) -> c_int;
}

fn check(error: c_int) -> Result<(), CardError> {
    if error == 0 { return Ok(()); }
    // SAFETY: the function returns a constant, zero-terminated text for every number.
    let text = unsafe { CStr::from_ptr(card_error_text(error)) };
    Err(CardError(format!("CUDA error {error}: {}", text.to_string_lossy())))
}

/// The cards of this computer. An old or missing driver gives an error, not a crash.
pub fn cards() -> Result<Vec<CardInfo>, CardError> {
    let mut count = 0;
    // SAFETY: plain out parameters.
    check(unsafe { card_count(&mut count) })?;
    (0..count).map(|number| {
        // SAFETY: RawInfo is plain data, for which zeros are valid.
        let mut raw: RawInfo = unsafe { std::mem::zeroed() };
        // SAFETY: as above; the callee writes one RawInfo.
        check(unsafe { card_describe(number, &mut raw) })?;
        // SAFETY: the callee leaves the last byte zero.
        let name = unsafe { CStr::from_ptr(raw.name.as_ptr()) }.to_string_lossy().into_owned();
        Ok(CardInfo { number: number as u32, name, capability: raw.capability as u32, memory_total: raw.memory_total, memory_free: raw.memory_free })
    }).collect()
}

pub struct Cuda { card: *mut c_void, number: c_int }

impl Cuda {
    /// Opens a card for the calling thread. `urgent` work goes before other work of this program.
    pub fn open(number: u32, urgent: bool) -> Result<Cuda, CardError> {
        let mut card = ptr::null_mut();
        // SAFETY: plain values and an out parameter.
        check(unsafe { card_open(number as c_int, urgent as c_int, &mut card) })?;
        Ok(Cuda { card, number: number as c_int })
    }
}

impl Drop for Cuda {
    // SAFETY: `card` came from card_open and is closed once.
    fn drop(&mut self) { unsafe { card_close(self.card) } }
}

/// Everything a stage needs on the card, in the order the kernels expect.
struct Tables { spectra: Vec<Complex<f64>>, forward: Vec<Complex<f64>>, inverse: Vec<Complex<f64>> }

fn raw(stage: &Stage, tables: Option<&Tables>) -> RawStage {
    let l = stage.layout;
    let at = |t: Option<&Vec<Complex<f64>>>| t.map_or(ptr::null(), |v| v.as_ptr());
    RawStage {
        up: l.up as c_int, down: l.down as c_int, log_block: l.block.trailing_zeros() as c_int,
        parts: l.parts as c_int, blocks_per_cycle: l.blocks_per_cycle as c_int,
        spectra: at(tables.map(|t| &t.spectra)), forward: at(tables.map(|t| &t.forward)), inverse: at(tables.map(|t| &t.inverse)),
    }
}

impl Board for Cuda {
    fn bytes(&self, stages: &[Arc<Stage>], channels: usize) -> u64 {
        let raw: Vec<RawStage> = stages.iter().map(|s| raw(s, None)).collect();
        // SAFETY: the callee reads only the numbers, not the tables.
        unsafe { card_chain_bytes(raw.as_ptr(), raw.len() as c_int, channels as c_int) }
    }

    fn free_bytes(&self) -> Result<u64, CardError> {
        // SAFETY: as in `cards`.
        let mut info: RawInfo = unsafe { std::mem::zeroed() };
        check(unsafe { card_describe(self.number, &mut info) })?;
        Ok(info.memory_free)
    }

    fn open(&mut self, stages: &[Arc<Stage>], channels: usize, slots: usize) -> Result<Box<dyn BoardChain>, CardError> {
        let tables: Vec<Tables> = stages.iter().map(|s| Tables {
            spectra: s.card_spectra(),
            forward: twiddle::node_table(s.layout.block),
            inverse: twiddle::natural_table(s.layout.block),
        }).collect();
        let raw: Vec<RawStage> = stages.iter().zip(&tables).map(|(s, t)| raw(s, Some(t))).collect();
        let rows = twiddle::natural_table(1024);
        let mut chain = ptr::null_mut();
        // SAFETY: the tables have the sizes card.h asks for and outlive the call, which copies them.
        check(unsafe { card_chain_open(self.card, raw.as_ptr(), raw.len() as c_int, rows.as_ptr(), channels as c_int, slots as c_int, &mut chain) })?;
        Ok(Box::new(CudaChain(chain)))
    }

    fn pin(&mut self, memory: *mut f64, len: usize) -> bool {
        // SAFETY: the worker passes a buffer it keeps alive until `unpin`.
        unsafe { card_pin(memory.cast(), (len * 8) as c_ulonglong) == 0 }
    }
    // SAFETY: only called for buffers that `pin` accepted.
    fn unpin(&mut self, memory: *mut f64) { unsafe { card_unpin(memory.cast()) } }

    fn drill(&mut self, drill: Drill) -> Result<(), CardError> {
        let (kind, amount) = match drill { Drill::Busy(ms) => (1, ms as c_int), Drill::Crash => (2, 0) };
        // SAFETY: plain values.
        check(unsafe { card_drill(self.card, kind, amount) })
    }
}

struct CudaChain(*mut c_void);

impl BoardChain for CudaChain {
    unsafe fn start(&mut self, channel: usize, slot: usize, input: *const f64, output: *mut f64, fresh: bool) -> Result<(), CardError> {
        // SAFETY: the caller keeps the buffers alive (contract of the trait).
        check(unsafe { card_start(self.0, channel as c_int, slot as c_int, input, output, fresh as c_int) })
    }
    fn poll(&mut self, channel: usize, slot: usize) -> Result<bool, CardError> {
        // SAFETY: plain values; the chain is alive.
        match unsafe { card_poll(self.0, channel as c_int, slot as c_int) } { -1 => Ok(false), e => check(e).map(|_| true) }
    }
}

impl Drop for CudaChain {
    // SAFETY: closed once.
    fn drop(&mut self) { unsafe { card_chain_close(self.0) } }
}
