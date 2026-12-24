// SPDX-License-Identifier: MIT
//! The one place a URI becomes an address to connect to, and the origin allow-list that decides whether it may.
//!
//! The loader fetches a URI that arrived over the control interface, which is an input from outside. Without a limit, anyone who
//! can reach that interface could make the host call any address in the home network. So only the origins listed in the
//! configuration (`http://192.168.1.20:8878`, the player's file listener) are ever connected to:
//!
//! - the URI is parsed strictly, once, into an address and a path; the allow-list compares the PARSED address and port, never the
//!   text (a `starts_with` on text is what `http://192.168.1.20:8878@evil/` and `http://192.168.1.20:88780/` defeat);
//! - the host is an IP literal: a name would need a resolver, which the RAM image does not have, and a changed DNS answer is a way
//!   round any allow-list; a name is refused as a bad URI;
//! - user information (`user@`), a fragment, a backslash, white space, control and non-ASCII bytes are refused: nothing
//!   that two parsers could read differently reaches the socket or the request line.

use crate::URI_MAX;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};

/// An allowed origin: an address and a port, over plain HTTP.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Origin {
    pub addr: IpAddr,
    pub port: u16,
}

impl Origin {
    pub fn socket_addr(self) -> SocketAddr {
        SocketAddr::new(self.addr, self.port)
    }

    /// The `Host` header value: the address as written back canonically, the port always.
    pub fn host_header(self) -> String {
        match self.addr {
            IpAddr::V4(a) => format!("{a}:{}", self.port),
            IpAddr::V6(a) => format!("[{a}]:{}", self.port),
        }
    }

    /// An origin as the configuration writes it: `http://<ip>:<port>` with nothing after it but an optional `/`.
    pub fn parse(text: &str) -> Result<Origin, UriError> {
        let target = Target::parse(&format!("{}/", text.strip_suffix('/').unwrap_or(text)))?;
        if target.path != "/" {
            return Err(UriError::Malformed);
        }
        Ok(target.origin)
    }
}

/// A parsed URI: where to connect and what to ask for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    pub origin: Origin,
    /// The path and query exactly as given (starts with `/`, printable ASCII, no space, no `#`).
    pub path: String,
}

/// Why a URI is not one the loader can use. Every variant is a refusal before any socket exists.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UriError {
    TooLong,
    /// Not `http://`, a byte that must not be in a URI, a missing path, a fragment.
    Malformed,
    /// `user@host`: refused outright.
    UserInfo,
    /// A host that is not an IP literal, or a port that is not a number in 0..=65535 with no other characters.
    BadHost,
    /// Well-formed, but not one of the allowed origins (only [`crate::Config::check`] says this).
    NotAllowed,
}

impl Target {
    pub fn parse(uri: &str) -> Result<Target, UriError> {
        if uri.len() > URI_MAX {
            return Err(UriError::TooLong);
        }
        if !uri.bytes().all(|b| (0x21..=0x7e).contains(&b) && b != b'\\') {
            return Err(UriError::Malformed);
        }
        let rest = uri.strip_prefix("http://").ok_or(UriError::Malformed)?;
        let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
        let (authority, tail) = rest.split_at(end);
        if authority.contains('@') {
            return Err(UriError::UserInfo);
        }
        if !tail.starts_with('/') || tail.contains('#') {
            return Err(UriError::Malformed);
        }
        let (host, port) = split_host_port(authority)?;
        Ok(Target { origin: Origin { addr: host, port }, path: tail.to_string() })
    }
}

fn split_host_port(authority: &str) -> Result<(IpAddr, u16), UriError> {
    let (host, port_text) = if let Some(inner) = authority.strip_prefix('[') {
        let close = inner.find(']').ok_or(UriError::BadHost)?;
        let host = inner[..close].parse::<Ipv6Addr>().map_err(|_| UriError::BadHost)?;
        let after = &inner[close + 1..];
        let port = match after {
            "" => None,
            _ => Some(after.strip_prefix(':').ok_or(UriError::BadHost)?),
        };
        (IpAddr::V6(host), port)
    } else {
        let (h, p) = match authority.split_once(':') {
            Some((h, p)) => (h, Some(p)),
            None => (authority, None),
        };
        (IpAddr::V4(h.parse::<Ipv4Addr>().map_err(|_| UriError::BadHost)?), p)
    };
    let port = match port_text {
        None => 80,
        Some(p) => {
            if p.is_empty() || p.len() > 5 || !p.bytes().all(|b| b.is_ascii_digit()) {
                return Err(UriError::BadHost);
            }
            p.parse::<u16>().map_err(|_| UriError::BadHost)?
        }
    };
    Ok((host, port))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(uri: &str) -> Result<Target, UriError> {
        Target::parse(uri)
    }

    #[test]
    fn a_players_uri_parses() {
        let x = t("http://192.168.1.20:8878/t/101.flac").unwrap();
        assert_eq!(x.origin, Origin { addr: "192.168.1.20".parse().unwrap(), port: 8878 });
        assert_eq!(x.path, "/t/101.flac");
        assert_eq!(x.origin.host_header(), "192.168.1.20:8878");
        assert_eq!(t("http://127.0.0.1/x").unwrap().origin.port, 80);
        assert_eq!(t("http://[::1]:99/x?a=b").unwrap().path, "/x?a=b");
    }

    #[test]
    fn origins_parse_as_the_config_writes_them() {
        assert_eq!(Origin::parse("http://192.168.1.20:8878").unwrap(), Origin::parse("http://192.168.1.20:8878/").unwrap());
        assert_eq!(Origin::parse("https://192.168.1.20:8878"), Err(UriError::Malformed));
        assert_eq!(Origin::parse("http://192.168.1.20:8878/t"), Err(UriError::Malformed));
    }

    #[test]
    fn every_trick_is_its_own_refusal() {
        assert_eq!(t("http://192.168.1.20:8878@evil/"), Err(UriError::UserInfo));
        assert_eq!(t("http://user:pw@192.168.1.20:8878/x"), Err(UriError::UserInfo));
        assert_eq!(t("http://192.168.1.20:8878.evil/x"), Err(UriError::BadHost));
        assert_eq!(t("http://192.168.1.20:88780/x"), Err(UriError::BadHost));
        assert_eq!(t("http://192.168.1.20:/x"), Err(UriError::BadHost));
        assert_eq!(t("http://192.168.1.20:+80/x"), Err(UriError::BadHost));
        assert_eq!(t("http://192.168.1.20:8878:1/x"), Err(UriError::BadHost));
        assert_eq!(t("http://evil.example:8878/x"), Err(UriError::BadHost));
        assert_eq!(t("http://0192.168.1.20:8878/x"), Err(UriError::BadHost));
        assert_eq!(t("http://0xc0.168.1.20:8878/x"), Err(UriError::BadHost));
        assert_eq!(t("http://3232235796:8878/x"), Err(UriError::BadHost));
        assert_eq!(t("http://[::1:8878/x"), Err(UriError::BadHost));
        assert_eq!(t("https://192.168.1.20:8878/x"), Err(UriError::Malformed));
        assert_eq!(t("HTTP://192.168.1.20:8878/x"), Err(UriError::Malformed));
        assert_eq!(t("//192.168.1.20:8878/x"), Err(UriError::Malformed));
        assert_eq!(t("http://192.168.1.20:8878"), Err(UriError::Malformed));
        assert_eq!(t("http://192.168.1.20:8878?x=/y"), Err(UriError::Malformed));
        assert_eq!(t("http://192.168.1.20:8878/x#frag"), Err(UriError::Malformed));
        assert_eq!(t("http://192.168.1.20:8878/x y"), Err(UriError::Malformed));
        assert_eq!(t("http://192.168.1.20:8878/x\r\nHost: evil"), Err(UriError::Malformed));
        assert_eq!(t("http://192.168.1.20:8878\\@evil/"), Err(UriError::Malformed));
        assert_eq!(t("http://192.168.1.20:8878/\u{e9}"), Err(UriError::Malformed));
        assert_eq!(t(""), Err(UriError::Malformed));
        let long = format!("http://192.168.1.20:8878/{}", "a".repeat(URI_MAX));
        assert_eq!(t(&long), Err(UriError::TooLong));
    }
}
