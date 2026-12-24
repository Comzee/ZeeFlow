// SPDX-License-Identifier: MIT
//! The HTTP/1.1 the interface needs: one request head, strictly, and one answer. A body has a `Content-Length` or there is none.

use crate::request::Refusal;
use std::net::IpAddr;

/// Longest request head, and longest body: a list of 256 rows with long names fits.
pub const HEAD_MAX: usize = 8 * 1024;
pub const BODY_MAX: usize = 512 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Head {
    pub method: String,
    pub path: String,
    pub query: String,
    pub host: Option<String>,
    pub origin: bool,
    /// The token of `Authorization: Bearer`.
    pub bearer: Option<String>,
    pub json: bool,
    pub content_length: Option<usize>,
    pub expects_continue: bool,
    pub close: bool,
    /// Bytes of the head, the blank line included.
    pub len: usize,
}

fn bad(status: u16, detail: &str) -> Refusal {
    Refusal::new(status, "bad_request", detail)
}

/// The head at the start of `buf`; `None` while its blank line has not come. After an error the connection is closed: nobody knows
/// where the next request would begin.
pub fn parse_head(buf: &[u8]) -> Result<Option<Head>, Refusal> {
    let Some(end) = buf.windows(4).position(|w| w == b"\r\n\r\n") else {
        return if buf.len() >= HEAD_MAX { Err(bad(431, "the request head is too long")) } else { Ok(None) };
    };
    if end + 4 > HEAD_MAX {
        return Err(bad(431, "the request head is too long"));
    }
    let text = std::str::from_utf8(&buf[..end]).ok().filter(|t| t.bytes().all(|b| b == b'\r' || b == b'\n' || b == b'\t' || (0x20..0x7f).contains(&b)));
    let text = text.ok_or_else(|| bad(400, "the request head is not plain text"))?;
    let mut lines = text.split("\r\n");
    let mut first = lines.next().unwrap_or("").split(' ');
    let (Some(method), Some(target), Some(version), None) = (first.next(), first.next(), first.next(), first.next()) else {
        return Err(bad(400, "a bad request line"));
    };
    if method.is_empty() || !target.starts_with('/') || !matches!(version, "HTTP/1.1" | "HTTP/1.0") {
        return Err(bad(400, "a bad request line"));
    }
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let mut h = Head {
        method: method.into(),
        path: path.into(),
        query: query.into(),
        host: None,
        origin: false,
        bearer: None,
        json: false,
        content_length: None,
        expects_continue: false,
        close: version == "HTTP/1.0",
        len: end + 4,
    };
    let mut authorized = false;
    for line in lines {
        // A line that begins with a space continues the one before in old HTTP: a way to hide a field from one reader.
        let (name, value) = line.split_once(':').filter(|(n, _)| !n.is_empty() && !n.contains([' ', '\t'])).ok_or_else(|| bad(400, "a bad header line"))?;
        if line.contains(['\r', '\n']) {
            return Err(bad(400, "a bad header line"));
        }
        let value = value.trim_matches([' ', '\t']);
        match name.to_ascii_lowercase().as_str() {
            "host" if h.host.is_some() => return Err(bad(400, "two Host headers")),
            "host" => h.host = Some(value.into()),
            "origin" => h.origin = true,
            "authorization" if authorized => return Err(bad(400, "two Authorization headers")),
            "authorization" => {
                authorized = true;
                h.bearer = value.split_once(' ').filter(|(scheme, _)| scheme.eq_ignore_ascii_case("bearer")).map(|(_, t)| t.trim().into());
            }
            "content-type" => h.json = value.split(';').next().is_some_and(|t| t.trim().eq_ignore_ascii_case("application/json")),
            "content-length" => {
                if h.content_length.is_some() || value.is_empty() || !value.bytes().all(|b| b.is_ascii_digit()) {
                    return Err(bad(400, "a bad Content-Length"));
                }
                let n = value.parse::<usize>().ok().filter(|n| *n <= BODY_MAX);
                h.content_length = Some(n.ok_or_else(|| bad(413, "the body is too long"))?);
            }
            "transfer-encoding" => return Err(bad(411, "send the body with a Content-Length")),
            "expect" => h.expects_continue = value.eq_ignore_ascii_case("100-continue"),
            "connection" => h.close |= value.split(',').any(|w| w.trim().eq_ignore_ascii_case("close")),
            _ => {}
        }
    }
    Ok(Some(h))
}

/// Whether a `Host` header names this host: an IP address, `localhost` or one of `names`, with any port.
///
/// A web page can point a name of its own at an address inside the home and so talk to it as if to its own server. Its `Host`
/// header then carries that name. An address cannot be pointed anywhere, so every address is fine.
pub fn host_allowed(host: &str, names: &[String]) -> bool {
    let name = match host.strip_prefix('[') {
        Some(v6) => return v6.split_once(']').is_some_and(|(a, _)| a.parse::<std::net::Ipv6Addr>().is_ok()),
        None => host.split(':').next().unwrap_or(""),
    };
    name.parse::<IpAddr>().is_ok() || name.eq_ignore_ascii_case("localhost") || names.iter().any(|n| n.eq_ignore_ascii_case(name))
}

/// Compares two secrets in a time that does not tell where they differ.
pub fn same_secret(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0, |d, (x, y)| d | (x ^ y)) == 0
}

pub fn reason(status: u16) -> &'static str {
    match status {
        200 => "OK",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        409 => "Conflict",
        411 => "Length Required",
        413 => "Content Too Large",
        415 => "Unsupported Media Type",
        422 => "Unprocessable Content",
        431 => "Request Header Fields Too Large",
        _ => "Service Unavailable",
    }
}

/// One whole answer.
pub fn answer(status: u16, content_type: &str, body: &str, close: bool) -> Vec<u8> {
    let challenge = if status == 401 { "WWW-Authenticate: Bearer\r\n" } else { "" };
    let connection = if close { "Connection: close\r\n" } else { "" };
    format!(
        "HTTP/1.1 {status} {}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nCache-Control: no-store\r\n{challenge}{connection}\r\n{body}",
        reason(status),
        body.len()
    )
    .into_bytes()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn status(head: &str) -> u16 {
        parse_head(head.as_bytes()).map(|h| h.map_or(0, |_| 200)).unwrap_or_else(|r| r.status)
    }

    #[test]
    fn a_whole_head() {
        let text = "PUT /v1/outputs/a/guard?generation=3 HTTP/1.1\r\nHost: 192.168.1.30:18800\r\nauthorization: bearer abc\r\nContent-Type: application/json; charset=utf-8\r\nContent-Length: 5\r\n\r\nhello";
        let h = parse_head(text.as_bytes()).unwrap().unwrap();
        assert_eq!((h.method.as_str(), h.path.as_str(), h.query.as_str()), ("PUT", "/v1/outputs/a/guard", "generation=3"));
        assert_eq!((h.bearer.as_deref(), h.json, h.content_length, h.close, h.origin), (Some("abc"), true, Some(5), false, false));
        assert_eq!(&text[h.len..], "hello");
        assert_eq!(parse_head(&text.as_bytes()[..40]), Ok(None));
    }

    #[test]
    fn every_bad_head_has_its_status() {
        for (head, want) in [
            ("GET /v1/status\r\n\r\n", 400),
            ("GET http://x/v1/status HTTP/1.1\r\n\r\n", 400),
            ("GET /a b HTTP/1.1\r\n\r\n", 400),
            ("GET / HTTP/2\r\n\r\n", 400),
            ("GET / HTTP/1.1\r\nHost: a\r\nHost: b\r\n\r\n", 400),
            ("GET / HTTP/1.1\r\nHost: a\r\n folded\r\n\r\n", 400),
            ("GET / HTTP/1.1\r\nBad Name: a\r\n\r\n", 400),
            ("GET / HTTP/1.1\r\nX: a\nY: b\r\n\r\n", 400),
            ("GET / HTTP/1.1\r\nX: \u{e9}\r\n\r\n", 400),
            ("PUT / HTTP/1.1\r\nContent-Length: 5\r\nContent-Length: 5\r\n\r\n", 400),
            ("PUT / HTTP/1.1\r\nContent-Length: -5\r\n\r\n", 400),
            ("PUT / HTTP/1.1\r\nContent-Length: 99999999999999999999999\r\n\r\n", 413),
            ("PUT / HTTP/1.1\r\nContent-Length: 524289\r\n\r\n", 413),
            ("PUT / HTTP/1.1\r\nTransfer-Encoding: chunked\r\n\r\n", 411),
        ] {
            assert_eq!(status(head), want, "{head:?}");
        }
        assert_eq!(status(&format!("GET / HTTP/1.1\r\nX: {}", "a".repeat(HEAD_MAX))), 431);
        assert_eq!(status(&format!("GET / HTTP/1.1\r\nX: {}\r\n\r\n", "a".repeat(HEAD_MAX))), 431);
    }

    #[test]
    fn host_names() {
        let names = ["audio.lan".to_string()];
        for ok in ["192.168.1.30:18800", "127.0.0.1", "localhost:18800", "[::1]:18800", "Audio.LAN:18800"] {
            assert!(host_allowed(ok, &names), "{ok}");
        }
        for no in ["evil.example", "", "192.168.1.30.evil.example", "audio.lan.evil.example:80", "[evil]"] {
            assert!(!host_allowed(no, &names), "{no}");
        }
    }

    #[test]
    fn secrets() {
        assert!(same_secret("abc", "abc"));
        assert!(!same_secret("abc", "abd") && !same_secret("abc", "ab") && !same_secret("", "a"));
    }
}
