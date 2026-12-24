// SPDX-License-Identifier: MIT
//! The raw declarations of `host/sender/include/zf_sender.h`, one for one (tests/header.rs compares names, layouts and symbols).

use core::ffi::{c_char, c_int, c_void};

pub const ZF_SENDER_API_VERSION: u32 = 3;
pub const ZF_FRAME_BYTES: usize = 8;
pub const ZF_MAX_BLOCK_BYTES: usize = 4 << 20;

pub const ZF_FORMAT_PCM_S32: u32 = 1;
pub const ZF_FORMAT_DSD_U32: u32 = 2;
pub const ZF_FORMAT_DOP: u32 = 3;

pub const ZF_OK: c_int = 0;
pub const ZF_E_ARG: c_int = -1;
pub const ZF_E_STATE: c_int = -2;
pub const ZF_E_THREAD: c_int = -3;
pub const ZF_E_FORMAT: c_int = -4;
pub const ZF_E_CONNECT: c_int = -5;
pub const ZF_E_NOMEM: c_int = -6;
pub const ZF_E_INTERNAL: c_int = -7;

pub const ZF_PULL_BLOCK: c_int = 0;
pub const ZF_PULL_END: c_int = 1;

pub const ZF_REASON_NONE: i32 = 0;
pub const ZF_REASON_LOCAL_STOP: i32 = 1;
pub const ZF_REASON_SOURCE_END: i32 = 2;
pub const ZF_REASON_RECEIVER_LOST: i32 = 3;
pub const ZF_REASON_RECEIVER_CLOSED: i32 = 4;
pub const ZF_REASON_SEND_ERROR: i32 = 5;
pub const ZF_REASON_BAD_BLOCK: i32 = 6;

pub const ZF_EVENT_CONNECTED: u32 = 1;
pub const ZF_EVENT_DISCONNECTED: u32 = 2;
pub const ZF_EVENT_UNDERRUN: u32 = 3;

pub const ZF_STATE_OPEN: u32 = 0;
pub const ZF_STATE_CONFIGURED: u32 = 1;
pub const ZF_STATE_STARTED: u32 = 2;
pub const ZF_STATE_LOST: u32 = 3;

#[repr(C)]
pub struct ZfSender {
    _private: [u8; 0],
}

#[repr(C)]
pub struct ZfOutput {
    _private: [u8; 0],
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ZfOutputOptions {
    pub struct_size: u32,
    pub realtime: u32,
    pub stream_cpu: i32,
    pub event_cpu: i32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ZfBlock {
    pub data: *const c_void,
    pub bytes: usize,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ZfEvent {
    pub kind: u32,
    pub reason: i32,
    pub count: u64,
}

pub type ZfPull = unsafe extern "C" fn(user: *mut c_void, hint_bytes: usize, block: *mut ZfBlock) -> c_int;
pub type ZfEventFn = unsafe extern "C" fn(user: *mut c_void, event: *const ZfEvent);

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ZfCallbacks {
    pub struct_size: u32,
    pub reserved: u32,
    pub pull: Option<ZfPull>,
    pub event: Option<ZfEventFn>,
    pub user: *mut c_void,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct ZfOutputStatus {
    pub state: u32,
    pub last_reason: i32,
    pub blocks: u64,
    pub bytes: u64,
    pub underruns: u64,
    pub connects: u64,
    pub disconnects: u64,
    pub queued_frames: u64,
}

unsafe extern "C" {
    pub fn zf_api_version() -> u32;
    pub fn zf_result_name(code: c_int) -> *const c_char;
    pub fn zf_fill_silence(format: u32, dst: *mut c_void, frames: usize);
    pub fn zf_pack_dsd(format: u32, left: *const u8, right: *const u8, dst: *mut c_void, frames: usize);
    pub fn zf_sender_create(out: *mut *mut ZfSender) -> c_int;
    pub fn zf_sender_destroy(sender: *mut ZfSender) -> c_int;
    pub fn zf_output_open(
        sender: *mut ZfSender,
        endpoint: *const c_char,
        options: *const ZfOutputOptions,
        callbacks: *const ZfCallbacks,
        out: *mut *mut ZfOutput,
    ) -> c_int;
    pub fn zf_output_set_format(output: *mut ZfOutput, format: u32, rate_hz: u32) -> c_int;
    pub fn zf_output_start(output: *mut ZfOutput) -> c_int;
    pub fn zf_output_stop(output: *mut ZfOutput) -> c_int;
    pub fn zf_output_close(output: *mut ZfOutput) -> c_int;
    pub fn zf_output_get_status(output: *const ZfOutput, status: *mut ZfOutputStatus) -> c_int;
}
