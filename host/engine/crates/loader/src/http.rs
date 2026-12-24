// SPDX-License-Identifier: MIT
//! The fetch: one plain HTTP/1.1 GET, the whole body into one buffer sized from `Content-Length`.
//!
//! `std::net` only: no TLS (the player's file listener is plain HTTP on the home network), no async
//! runtime, no redirect followed (a `Location` is never read), no keep-alive (`Connection: close`, one socket per track),
//! no `Range`. Three deadlines: connect, the response header (from the request sent), the body (from its first
//! byte wanted). Every wait is cut into slices of [`crate::POLL`] so a cancel is seen at once. Nothing is written to disk.
//!
//! What is an error, each of its own kind: a status but 200 (a 3xx is [`LoadError::Redirect`]), a missing or repeated or
//! non-numeric `Content-Length`, any `Transfer-Encoding`, a header over 16 KiB, a body over the cap or the RAM budget, a body that ends
//! before `Content-Length` bytes ([`LoadError::ShortBody`]), bytes after them ([`LoadError::LongBody`]).

use crate::url::Target;
use crate::{Budget, Cancel, Config, LoadError, POLL, Reservation};
use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// The response header's cap.
pub const HEADER_MAX: usize = 16 * 1024;

/// A fetched body and its claim on the RAM budget (released when the body is dropped).
pub struct Body {
    pub bytes: Vec<u8>,
    pub(crate) _reserved: Reservation,
}

/// The parts of a response header the loader acts on.
#[derive(Debug, PartialEq, Eq)]
pub struct Head {
    pub status: u16,
    pub content_length: Option<u64>,
    pub transfer_encoding: bool,
    /// Bytes of the header including the blank line.
    pub len: usize,
}

/// Parses the header at the start of `buf` (`None`: the blank line has not come yet).
pub fn parse_head(buf: &[u8]) -> Result<Option<Head>, LoadError> {
    let Some(end) = buf.windows(4).position(|w| w == b"\r\n\r\n").map(|p| p + 4) else {
        return if buf.len() >= HEADER_MAX { Err(LoadError::HeaderTooLarge) } else { Ok(None) };
    };
    if end > HEADER_MAX {
        return Err(LoadError::HeaderTooLarge);
    }
    let text = std::str::from_utf8(&buf[..end - 4]).map_err(|_| LoadError::BadResponse)?;
    if !text.is_ascii() {
        return Err(LoadError::BadResponse);
    }
    let mut lines = text.split("\r\n");
    let status_line = lines.next().ok_or(LoadError::BadResponse)?;
    // `HTTP/1.0 200 OK`: version, one space, three digits, then an optional reason.
    let rest = status_line.strip_prefix("HTTP/1.").ok_or(LoadError::BadResponse)?;
    let mut parts = rest.splitn(3, ' ');
    let minor = parts.next().ok_or(LoadError::BadResponse)?;
    if !matches!(minor, "0" | "1") {
        return Err(LoadError::BadResponse);
    }
    let code = parts.next().ok_or(LoadError::BadResponse)?;
    if code.len() != 3 || !code.bytes().all(|b| b.is_ascii_digit()) {
        return Err(LoadError::BadResponse);
    }
    let status: u16 = code.parse().map_err(|_| LoadError::BadResponse)?;
    let mut content_length = None;
    let mut transfer_encoding = false;
    for line in lines {
        // A folded header line (obs-fold) is a way to hide a field from one parser: refused.
        if line.starts_with([' ', '\t']) {
            return Err(LoadError::BadResponse);
        }
        let (name, value) = line.split_once(':').ok_or(LoadError::BadResponse)?;
        if name.is_empty() || name.bytes().any(|b| b <= b' ' || b == 0x7f) {
            return Err(LoadError::BadResponse);
        }
        let value = value.trim_matches([' ', '\t']);
        if name.eq_ignore_ascii_case("content-length") {
            if content_length.is_some() || value.is_empty() || value.len() > 19 || !value.bytes().all(|b| b.is_ascii_digit()) {
                return Err(LoadError::BadResponse);
            }
            content_length = Some(value.parse::<u64>().map_err(|_| LoadError::BadResponse)?);
        } else if name.eq_ignore_ascii_case("transfer-encoding") {
            transfer_encoding = true;
        } else if name.eq_ignore_ascii_case("content-encoding") && !value.eq_ignore_ascii_case("identity") {
            // A compressed body's length is not the track's length; we asked for `identity`.
            return Err(LoadError::BadResponse);
        }
    }
    Ok(Some(Head { status, content_length, transfer_encoding, len: end }))
}

/// Fetches `target` (already checked against the allow-list by the caller) into one buffer.
pub fn fetch(cfg: &Config, target: &Target, cancel: &Cancel, budget: &Arc<Budget>) -> Result<Body, LoadError> {
    fetch_progressive(cfg, target, cancel, budget, &mut |_, _| Ok(()))
}

/// As [`fetch`], and `on_data(body so far, Content-Length)` after every read of the body, on this thread (the progressive
/// load decodes there as the bytes arrive). An error from it ends the fetch with that error. The checks after the last
/// byte (the end of the stream, a surplus byte) are made after the last call, so a body `on_data` saw whole can still fail.
pub fn fetch_progressive(cfg: &Config, target: &Target, cancel: &Cancel, budget: &Arc<Budget>, on_data: &mut dyn FnMut(&[u8], u64) -> Result<(), LoadError>) -> Result<Body, LoadError> {
    let mut stream = connect(cfg, target, cancel)?;
    let _ = stream.set_nodelay(true);
    let request = format!(
        "GET {} HTTP/1.1\r\nHost: {}\r\nAccept: */*\r\nAccept-Encoding: identity\r\nConnection: close\r\n\r\n",
        target.path,
        target.origin.host_header()
    );
    let header_deadline = Instant::now() + cfg.header_timeout;
    write_all(&mut stream, request.as_bytes(), header_deadline, cancel)?;

    // The header: read until the blank line.
    let mut buf = Vec::with_capacity(1024);
    let mut chunk = [0u8; 4096];
    let head = loop {
        if let Some(head) = parse_head(&buf)? {
            break head;
        }
        let n = read_some(&mut stream, &mut chunk, header_deadline, cancel, LoadError::HeaderTimeout)?;
        if n == 0 {
            return Err(LoadError::BadResponse);
        }
        buf.extend_from_slice(&chunk[..n]);
    };
    match head.status {
        200 => {}
        300..=399 => return Err(LoadError::Redirect(head.status)),
        s => return Err(LoadError::Status(s)),
    }
    if head.transfer_encoding {
        return Err(LoadError::TransferEncoding);
    }
    let len = head.content_length.ok_or(LoadError::NoContentLength)?;
    if len > cfg.max_body_bytes {
        return Err(LoadError::TooLarge);
    }
    let reserved = budget.reserve(len).ok_or(LoadError::OverBudget)?;
    let len = usize::try_from(len).map_err(|_| LoadError::TooLarge)?;
    let mut body: Vec<u8> = Vec::new();
    body.try_reserve_exact(len).map_err(|_| LoadError::OutOfMemory)?;
    body.resize(len, 0);

    // Bytes that came with the header.
    let early = &buf[head.len..];
    if early.len() > len {
        return Err(LoadError::LongBody);
    }
    body[..early.len()].copy_from_slice(early);
    let mut filled = early.len();
    let declared = len as u64;
    if filled > 0 {
        on_data(&body[..filled], declared)?;
    }

    let body_deadline = Instant::now() + cfg.body_timeout;
    // The time `on_data` took on the read that completed the body: the decode of the last frames, which can now run
    // there. It is not the transfer's: the wait for the end of the stream below gets it back.
    let mut last_call = Duration::ZERO;
    while filled < len {
        let n = read_some(&mut stream, &mut body[filled..], body_deadline, cancel, LoadError::BodyTimeout)?;
        if n == 0 {
            return Err(LoadError::ShortBody);
        }
        filled += n;
        let t = Instant::now();
        on_data(&body[..filled], declared)?;
        if filled == len {
            last_call = t.elapsed();
        }
    }

    // `Content-Length` bytes are in. We sent `Connection: close`, so a server that is done closes at once: wait
    // for that, under the body deadline and the cancel flag. A byte now is a body longer than it declared; silence until the
    // deadline is `BodyTimeout`; a socket error is `Io`. None of them is taken as the end of the body. The deadline is moved
    // on by the last `on_data` call's time, so an end that arrived with the last bytes is read, however long their decode
    // took; the read stays bounded by the body's deadline otherwise.
    let mut extra = [0u8; 1];
    if read_some(&mut stream, &mut extra, body_deadline + last_call, cancel, LoadError::BodyTimeout)? > 0 {
        return Err(LoadError::LongBody);
    }
    Ok(Body { bytes: body, _reserved: reserved })
}

fn connect(cfg: &Config, target: &Target, cancel: &Cancel) -> Result<TcpStream, LoadError> {
    crate::sys::connect_cancellable(&target.origin.socket_addr(), cfg.connect_timeout, cancel)
}

fn write_all(stream: &mut TcpStream, mut data: &[u8], deadline: Instant, cancel: &Cancel) -> Result<(), LoadError> {
    while !data.is_empty() {
        if cancel.is_cancelled() {
            return Err(LoadError::Cancelled);
        }
        let now = Instant::now();
        if now >= deadline {
            return Err(LoadError::HeaderTimeout);
        }
        let _ = stream.set_write_timeout(Some((deadline - now).min(POLL)));
        match stream.write(data) {
            Ok(0) => return Err(LoadError::Io),
            Ok(n) => data = &data[n..],
            Err(e) if matches!(e.kind(), std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock | std::io::ErrorKind::Interrupted) => {}
            Err(_) => return Err(LoadError::Io),
        }
    }
    Ok(())
}

/// One read into `buf`, in slices of [`POLL`] until `deadline` (then `on_timeout`) or a cancel.
fn read_some(stream: &mut TcpStream, buf: &mut [u8], deadline: Instant, cancel: &Cancel, on_timeout: LoadError) -> Result<usize, LoadError> {
    loop {
        if cancel.is_cancelled() {
            return Err(LoadError::Cancelled);
        }
        let now = Instant::now();
        if now >= deadline {
            return Err(on_timeout);
        }
        let _ = stream.set_read_timeout(Some((deadline - now).min(POLL)));
        match stream.read(buf) {
            Ok(n) => return Ok(n),
            Err(e) if matches!(e.kind(), std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock | std::io::ErrorKind::Interrupted) => {}
            Err(_) => return Err(LoadError::Io),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn head(s: &str) -> Result<Option<Head>, LoadError> {
        parse_head(s.as_bytes())
    }

    #[test]
    fn a_plain_python_servers_header() {
        let h = head("HTTP/1.0 200 OK\r\nServer: BaseHTTP/0.6 Python/3.13\r\nContent-Length: 1234\r\nAccept-Ranges: bytes\r\nContent-Type: audio/flac\r\n\r\nBODY").unwrap().unwrap();
        assert_eq!((h.status, h.content_length, h.transfer_encoding), (200, Some(1234), false));
        assert_eq!(&b"HTTP/1.0 200 OK\r\nServer: BaseHTTP/0.6 Python/3.13\r\nContent-Length: 1234\r\nAccept-Ranges: bytes\r\nContent-Type: audio/flac\r\n\r\nBODY"[h.len..], b"BODY");
    }

    #[test]
    fn incomplete_header_waits_and_a_huge_one_fails() {
        assert_eq!(head("HTTP/1.0 200 OK\r\nContent-Len"), Ok(None));
        assert_eq!(head("HTTP/1.0 200 OK\r\nContent-Length: 5\r\n\r"), Ok(None));
        let huge = format!("HTTP/1.1 200 OK\r\nX: {}", "a".repeat(HEADER_MAX));
        assert_eq!(head(&huge), Err(LoadError::HeaderTooLarge));
        let huge_done = format!("HTTP/1.1 200 OK\r\nX: {}\r\n\r\n", "a".repeat(HEADER_MAX));
        assert_eq!(head(&huge_done), Err(LoadError::HeaderTooLarge));
    }

    #[test]
    fn malformed_headers_are_refused() {
        for bad in [
            "HTTP/2 200 OK\r\n\r\n",
            "HTTP/1.2 200 OK\r\n\r\n",
            "FTP/1.0 200 OK\r\n\r\n",
            "HTTP/1.1 2000 OK\r\n\r\n",
            "HTTP/1.1 20 OK\r\n\r\n",
            "HTTP/1.1 +20 OK\r\n\r\n",
            "HTTP/1.1\r\n\r\n",
            "HTTP/1.1 200 OK\r\nContent-Length: 5\r\nContent-Length: 5\r\n\r\n",
            "HTTP/1.1 200 OK\r\nContent-Length: -5\r\n\r\n",
            "HTTP/1.1 200 OK\r\nContent-Length: 0x5\r\n\r\n",
            "HTTP/1.1 200 OK\r\nContent-Length:\r\n\r\n",
            "HTTP/1.1 200 OK\r\nContent-Length: 99999999999999999999\r\n\r\n",
            "HTTP/1.1 200 OK\r\nno colon here\r\n\r\n",
            "HTTP/1.1 200 OK\r\nContent-Length: 5\r\n folded\r\n\r\n",
            "HTTP/1.1 200 OK\r\nBad Name: x\r\n\r\n",
            "HTTP/1.1 200 OK\r\nContent-Encoding: gzip\r\n\r\n",
            "HTTP/1.1 200 OK\r\nX: caf\u{e9}\r\n\r\n",
        ] {
            assert_eq!(head(bad), Err(LoadError::BadResponse), "{bad:?}");
        }
        assert!(head("HTTP/1.1 200 OK\r\nContent-Encoding: identity\r\nTRANSFER-ENCODING: chunked\r\ncontent-length: 7\r\n\r\n").unwrap().unwrap().transfer_encoding);
    }
}
