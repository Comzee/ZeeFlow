// SPDX-License-Identifier: MIT
//! The script and record side of the recording fake (`host/sender/fake/zf_sender_fake.h`): what the receiver does, and what an output was asked and
//! handed. Present only when the fake is linked (cfg `zf_fake`).

use crate::ffi::{ZfOutput, ZfSender};
use crate::sender::{Output, Sender};
use crate::types::{Error, Format, Reason, Result, check};
use core::ffi::{CStr, c_char, c_int};

#[repr(C)]
struct RawOptions {
    struct_size: u32,
    manual_clock: u32,
    burst_ms: u32,
    queue_ms: u32,
    capture_bytes: u64,
}

#[repr(C)]
struct RawCall {
    name: *const c_char,
    serial: u32,
    result: i32,
    rate_hz: u32,
    format: u32,
    endpoint: [c_char; 64],
}

unsafe extern "C" {
    fn zf_fake_sender_create(options: *const RawOptions, out: *mut *mut ZfSender) -> c_int;
    fn zf_fake_output_serial(o: *const ZfOutput) -> u32;
    fn zf_fake_advance(s: *mut ZfSender, ns: u64) -> c_int;
    fn zf_fake_jump(s: *mut ZfSender, ns: u64) -> c_int;
    fn zf_fake_refuse_rate(s: *mut ZfSender, rate_hz: u32) -> c_int;
    fn zf_fake_refuse_connects(s: *mut ZfSender, n: u32) -> c_int;
    fn zf_fake_fail_opens(s: *mut ZfSender, n: u32) -> c_int;
    fn zf_fake_drop(s: *mut ZfSender, serial: u32, reason: i32) -> c_int;
    fn zf_fake_call_count(s: *mut ZfSender) -> usize;
    fn zf_fake_call_get(s: *mut ZfSender, index: usize, out: *mut RawCall) -> c_int;
    fn zf_fake_blocks(s: *mut ZfSender, serial: u32, blocks: *mut u64, bytes: *mut u64) -> c_int;
    fn zf_fake_stream_bytes(s: *mut ZfSender, serial: u32, out: *mut u8, capacity: usize, copied: *mut usize) -> c_int;
}

/// What is fixed when a fake sender is made (`Sender::new_fake`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct FakeOptions {
    /// The clock stands still until `Fake::advance`: every count of a test is then exact. Off: the system's clock.
    pub manual_clock: bool,
    /// What the receiver asks for at a time and what its queue holds, in ms of audio (0: the product's receivers', 100 and 400).
    pub burst_ms: u32,
    pub queue_ms: u32,
    /// The first bytes of every output kept for `Fake::stream_bytes`.
    pub capture_bytes: u64,
}

impl FakeOptions {
    /// The manual clock, what most tests want.
    pub fn manual() -> FakeOptions {
        FakeOptions { manual_clock: true, ..FakeOptions::default() }
    }
}

/// A control call that got past its thread rules.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallRecord {
    /// "open", "set_format", "start", "stop" or "close".
    pub name: String,
    /// The output (0 for an open that failed).
    pub serial: u32,
    pub result: Result<()>,
    /// The output's rate after the call.
    pub rate_hz: u32,
    /// And its format.
    pub format: Format,
    pub endpoint: String,
}

/// The fake's controls and records for one sender. The calls that change what the receiver does fail with `Error::Thread` inside a callback.
pub struct Fake<'a> {
    raw: *mut ZfSender,
    _sender: &'a Sender,
}

impl Sender {
    /// A sender on the recording fake with these options (`Sender::new` makes one with the defaults: the system's clock).
    pub fn new_fake(options: &FakeOptions) -> Result<Sender> {
        let raw = RawOptions {
            struct_size: core::mem::size_of::<RawOptions>() as u32,
            manual_clock: u32::from(options.manual_clock),
            burst_ms: options.burst_ms,
            queue_ms: options.queue_ms,
            capture_bytes: options.capture_bytes,
        };
        // SAFETY: valid pointers for the call.
        Sender::create(|out| unsafe { zf_fake_sender_create(&raw, out) })
    }

    pub fn fake(&self) -> Fake<'_> {
        Fake { raw: self.raw(), _sender: self }
    }
}

impl Output {
    /// The n-th output its sender opened, from 1: the key of the fake's records.
    pub fn serial(&self) -> u32 {
        // SAFETY: a live output.
        unsafe { zf_fake_output_serial(self.raw_output()) }
    }
}

// SAFETY of every call below: `raw` is the live sender `_sender` holds, and the out pointers are valid for the call.
impl Fake<'_> {
    /// Moves the manual clock and returns when every stream has pulled what the new time allows. `advance(0)` only waits for that.
    pub fn advance(&self, ns: u64) -> Result<()> {
        check(unsafe { zf_fake_advance(self.raw, ns) })
    }

    /// Moves the manual clock without waiting (from inside `pull`: "this took ns").
    pub fn jump(&self, ns: u64) -> Result<()> {
        check(unsafe { zf_fake_jump(self.raw, ns) })
    }

    /// The receiver refuses streams of this rate from now on: a start fails with `Error::Format`.
    pub fn refuse_rate(&self, rate_hz: u32) -> Result<()> {
        check(unsafe { zf_fake_refuse_rate(self.raw, rate_hz) })
    }

    /// The receiver takes every rate again.
    pub fn accept_rates(&self) -> Result<()> {
        self.refuse_rate(0)
    }

    /// The next `n` starts find no receiver (`Error::Connect`).
    pub fn refuse_connects(&self, n: u32) -> Result<()> {
        check(unsafe { zf_fake_refuse_connects(self.raw, n) })
    }

    /// The next `n` opens fail with `Error::NoMem`.
    pub fn fail_opens(&self, n: u32) -> Result<()> {
        check(unsafe { zf_fake_fail_opens(self.raw, n) })
    }

    /// The output's stream ends now, for `reason`: it is `Lost` when this returns. `Error::State` without a stream.
    pub fn drop_connection(&self, serial: u32, reason: Reason) -> Result<()> {
        check(unsafe { zf_fake_drop(self.raw, serial, reason.code()) })
    }

    /// Every control call so far, in the order they ended.
    pub fn calls(&self) -> Vec<CallRecord> {
        let text = |p: *const c_char| unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned();
        (0..unsafe { zf_fake_call_count(self.raw) })
            .map(|i| {
                let mut c = RawCall { name: core::ptr::null(), serial: 0, result: 0, rate_hz: 0, format: 0, endpoint: [0; 64] };
                check(unsafe { zf_fake_call_get(self.raw, i, &mut c) }).expect("a recorded call");
                CallRecord { name: text(c.name), serial: c.serial, result: check(c.result), rate_hz: c.rate_hz, format: Format::from_code(c.format).expect("a format"), endpoint: text(c.endpoint.as_ptr()) }
            })
            .collect()
    }

    /// (blocks, bytes) the output's pulls handed out so far.
    pub fn block_count(&self, serial: u32) -> Result<(u64, u64)> {
        let (mut blocks, mut bytes) = (0u64, 0u64);
        check(unsafe { zf_fake_blocks(self.raw, serial, &mut blocks, &mut bytes) })?;
        Ok((blocks, bytes))
    }

    /// The captured prefix of the output's stream (`FakeOptions::capture_bytes`), at most `len` bytes.
    pub fn stream_bytes(&self, serial: u32, len: usize) -> Result<Vec<u8>> {
        let mut buf = vec![0u8; len];
        let mut got = 0usize;
        check(unsafe { zf_fake_stream_bytes(self.raw, serial, buf.as_mut_ptr(), len, &mut got) })?;
        buf.truncate(got);
        Ok(buf)
    }

    /// The endpoint an output was opened on.
    pub fn endpoint(&self, serial: u32) -> Result<String> {
        self.calls().into_iter().find(|c| c.name == "open" && c.serial == serial && serial != 0).map(|c| c.endpoint).ok_or(Error::Arg)
    }
}
