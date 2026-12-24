# SPDX-License-Identifier: MIT
"""No download from a private address.

The address of a TIDAL track comes from an answer on the network. This module makes sure that such
an address, a redirect or a DNS answer can never make the player read something inside the home
network (a router's page, a NAS): private and special-use addresses are refused.

The check is on the address the socket actually connected to (`getpeername()` right after the
connect, before a byte is sent), so a DNS answer that changes between a lookup and the connect
cannot get past it, and it runs for every connection a session opens: the first request and every
redirect hop alike. `guarded_session()` is a `requests.Session` with that check on both schemes and
no proxy from the environment.
"""

from __future__ import annotations

import ipaddress
import socket
from typing import Any

import requests
from requests.adapters import HTTPAdapter
from urllib3.connection import HTTPConnection, HTTPSConnection
from urllib3.connectionpool import HTTPConnectionPool, HTTPSConnectionPool

# The IPv4 private and special-use ranges (IANA special-purpose registry).
BLOCKED_V4 = tuple(
    ipaddress.IPv4Network(n)
    for n in (
        "0.0.0.0/8",
        "10.0.0.0/8",
        "100.64.0.0/10",
        "127.0.0.0/8",
        "169.254.0.0/16",
        "172.16.0.0/12",
        "192.0.0.0/24",
        "192.0.2.0/24",
        "192.88.99.0/24",
        "192.168.0.0/16",
        "198.18.0.0/15",
        "198.51.100.0/24",
        "203.0.113.0/24",
        "224.0.0.0/4",
        "240.0.0.0/4",
    )
)


class BlockedAddress(requests.ConnectionError):
    """An outbound connection reached a private or special-use address and was closed."""


def blocked(address: str) -> bool:
    """True for an address the app must not fetch from (IPv4 list above; for IPv6 anything that
    is not global unicast, and an IPv4-mapped address by its IPv4 form)."""
    try:
        ip = ipaddress.ip_address(address.split("%", 1)[0])
    except ValueError:
        return True
    if isinstance(ip, ipaddress.IPv6Address):
        mapped = ip.ipv4_mapped or ip.sixtofour
        if mapped is not None:
            ip = mapped
        else:
            return not ip.is_global or ip.is_multicast
    return any(ip in net for net in BLOCKED_V4)


def check_peer(sock: socket.socket) -> None:
    """Close `sock` and raise BlockedAddress when its peer is a refused address."""
    peer = sock.getpeername()[0]
    if blocked(peer):
        sock.close()
        raise BlockedAddress(f"refused a connection to a private or special-use address ({peer})")


class _GuardedHTTPConnection(HTTPConnection):
    def _new_conn(self) -> socket.socket:
        sock = super()._new_conn()
        check_peer(sock)
        return sock


class _GuardedHTTPSConnection(HTTPSConnection):
    def _new_conn(self) -> socket.socket:
        sock = super()._new_conn()
        check_peer(sock)
        return sock


class _GuardedHTTPPool(HTTPConnectionPool):
    # urllib3 types its own connection classes against a protocol they do not satisfy.
    ConnectionCls = _GuardedHTTPConnection  # pyright: ignore[reportAssignmentType]


class _GuardedHTTPSPool(HTTPSConnectionPool):
    ConnectionCls = _GuardedHTTPSConnection  # pyright: ignore[reportAssignmentType]


class GuardedAdapter(HTTPAdapter):
    """An HTTPAdapter whose every connection runs `check_peer`."""

    def init_poolmanager(self, *args: Any, **kwargs: Any) -> None:
        super().init_poolmanager(*args, **kwargs)
        self.poolmanager.pool_classes_by_scheme = {
            "http": _GuardedHTTPPool,
            "https": _GuardedHTTPSPool,
        }


def guarded_session() -> requests.Session:
    session = requests.Session()
    session.trust_env = False  # no proxy from the environment: the peer is the real host
    adapter = GuardedAdapter()
    session.mount("http://", adapter)
    session.mount("https://", adapter)
    return session
