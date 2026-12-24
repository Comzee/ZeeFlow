// SPDX-License-Identifier: MIT
//! A cancellable connect: a non-blocking `connect(2)` polled on the caller's own thread.
//!
//! `std` has only blocking connects (`TcpStream::connect_timeout` cannot be cancelled and restarting it every poll restarts
//! the handshake), and the loader's rule is that a cancelled load leaves nothing behind (no thread, no pending socket). So the
//! three libc calls that make a non-blocking connect are declared here directly (the C library is already linked by `std`; no
//! crate). Linux only: the constants are Linux's, identical on x86-64 and aarch64.

use crate::{Cancel, LoadError, POLL};
use std::net::{SocketAddr, TcpStream};
use std::os::fd::{FromRawFd, OwnedFd};
use std::time::{Duration, Instant};

const AF_INET: i32 = 2;
const AF_INET6: i32 = 10;
const SOCK_STREAM: i32 = 1;
const SOCK_NONBLOCK: i32 = 0o4000;
const SOCK_CLOEXEC: i32 = 0o2000000;
const SOL_SOCKET: i32 = 1;
const SO_ERROR: i32 = 4;
const POLLOUT: i16 = 4;
const EINPROGRESS: i32 = 115;
const EINTR: i32 = 4;

#[repr(C)]
struct PollFd {
    fd: i32,
    events: i16,
    revents: i16,
}

unsafe extern "C" {
    fn socket(domain: i32, ty: i32, protocol: i32) -> i32;
    fn connect(fd: i32, addr: *const u8, len: u32) -> i32;
    fn poll(fds: *mut PollFd, n: u64, timeout_ms: i32) -> i32;
    fn getsockopt(fd: i32, level: i32, name: i32, value: *mut i32, len: *mut u32) -> i32;
}

/// `sockaddr_in` / `sockaddr_in6` as bytes.
fn sockaddr(addr: &SocketAddr) -> (i32, Vec<u8>) {
    match addr {
        SocketAddr::V4(a) => {
            let mut b = vec![0u8; 16];
            b[..2].copy_from_slice(&(AF_INET as u16).to_ne_bytes());
            b[2..4].copy_from_slice(&a.port().to_be_bytes());
            b[4..8].copy_from_slice(&a.ip().octets());
            (AF_INET, b)
        }
        SocketAddr::V6(a) => {
            let mut b = vec![0u8; 28];
            b[..2].copy_from_slice(&(AF_INET6 as u16).to_ne_bytes());
            b[2..4].copy_from_slice(&a.port().to_be_bytes());
            b[4..8].copy_from_slice(&a.flowinfo().to_ne_bytes());
            b[8..24].copy_from_slice(&a.ip().octets());
            b[24..28].copy_from_slice(&a.scope_id().to_ne_bytes());
            (AF_INET6, b)
        }
    }
}

/// Connects to `addr`: one attempt, polled every [`POLL`] for completion, a cancel or `timeout`. The socket is closed on every
/// way out but success; on this thread, before this returns.
pub fn connect_cancellable(addr: &SocketAddr, timeout: Duration, cancel: &Cancel) -> Result<TcpStream, LoadError> {
    let deadline = Instant::now() + timeout;
    let (family, sa) = sockaddr(addr);
    // SAFETY: plain system calls on a descriptor this function owns (wrapped in `OwnedFd` at once, so every return closes it);
    // `sa` outlives the call and its length is passed with it; `PollFd` and the option value are valid for the calls' duration.
    unsafe {
        let fd = socket(family, SOCK_STREAM | SOCK_NONBLOCK | SOCK_CLOEXEC, 0);
        if fd < 0 {
            return Err(LoadError::Connect);
        }
        let owned = OwnedFd::from_raw_fd(fd);
        if connect(fd, sa.as_ptr(), sa.len() as u32) != 0 {
            match std::io::Error::last_os_error().raw_os_error() {
                Some(EINPROGRESS) | Some(EINTR) => {}
                _ => return Err(LoadError::Connect),
            }
            loop {
                if cancel.is_cancelled() {
                    return Err(LoadError::Cancelled);
                }
                let now = Instant::now();
                if now >= deadline {
                    return Err(LoadError::ConnectTimeout);
                }
                let ms = (deadline - now).min(POLL).as_millis().max(1) as i32;
                let mut p = PollFd { fd, events: POLLOUT, revents: 0 };
                let n = poll(&mut p, 1, ms);
                if n < 0 {
                    if std::io::Error::last_os_error().raw_os_error() == Some(EINTR) {
                        continue;
                    }
                    return Err(LoadError::Connect);
                }
                if n > 0 {
                    // writable or hung up: the handshake is over, one way or the other
                    let mut err = 0i32;
                    let mut len = 4u32;
                    if getsockopt(fd, SOL_SOCKET, SO_ERROR, &mut err, &mut len) != 0 || err != 0 {
                        return Err(LoadError::Connect);
                    }
                    break;
                }
            }
        }
        let stream = TcpStream::from(owned);
        stream.set_nonblocking(false).map_err(|_| LoadError::Connect)?;
        Ok(stream)
    }
}
