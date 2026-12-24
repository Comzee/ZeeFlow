# SPDX-License-Identifier: MIT
"""File listener: serves the cached `<id>.flac` files to the host over plain HTTP.

A second, separate HTTP listener, deliberately NOT part of the web app: a host cannot log in.
What protects it is the list of addresses that may ask (STREAM_ALLOWED_CLIENTS, by default the
host's), and a firewall. Keep it off the internet.

- `GET`/`HEAD /t/<id>.flac` only; any other path 404, any other method 405.
- Serves only files already in the stream store's cache and never starts a fetch: an uncached id
  is 404.
- `Content-Length`, `Accept-Ranges: bytes`, `Content-Type: audio/flac`; a single `Range`
  (`a-b`, `a-`, `-n`) is answered 206 with `Content-Range`, anything unsatisfiable 416. Many
  hosts seek by asking again with a Range.
- The standard library server writes header names exactly as given: some players look for
  `Content-Length` in just that spelling.
"""

from __future__ import annotations

import logging
import os
import re
import socket
import threading
import time
from collections.abc import Iterable
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from typing import Any

from zeeflow_player import config

log = logging.getLogger("zeeflow_player.streamhttp")

CHUNK = 64 * 1024
_PATH_RE = re.compile(r"/t/(\d{1,12})\.flac")
_RANGE_RE = re.compile(r"bytes=(\d*)-(\d*)")


class Allowed:
    """Who may fetch: addresses, and names (looked up again when an unknown address asks, at most
    every LOOKUP_EVERY_S, because the host's address can change)."""

    LOOKUP_EVERY_S = 10.0

    def __init__(self, clients: Iterable[str]) -> None:
        self.clients = {c.strip() for c in clients if c.strip()}
        self.everyone = "*" in self.clients
        self._addresses = set(self.clients)
        self._looked_up = float("-inf")
        self._lock = threading.Lock()

    def __contains__(self, address: str) -> bool:
        if self.everyone or address in self._addresses:
            return True
        with self._lock:
            if time.monotonic() - self._looked_up >= self.LOOKUP_EVERY_S:
                self._looked_up = time.monotonic()
                self._addresses = self.clients | self._resolve()
        return address in self._addresses

    def _resolve(self) -> set[str]:
        found: set[str] = set()
        for name in self.clients:
            try:
                found.update(str(i[4][0]) for i in socket.getaddrinfo(name, None))
            except OSError:
                log.warning("stream: allowed client %s has no address", name)
        return found

    def __str__(self) -> str:
        return "any" if self.everyone else ",".join(sorted(self.clients))


def parse_range(header: str, size: int):
    """(start, end) inclusive for a single satisfiable byte range, else None."""
    m = _RANGE_RE.fullmatch(header.strip())
    if not m or (not m.group(1) and not m.group(2)):
        return None
    if m.group(1):
        start = int(m.group(1))
        end = int(m.group(2)) if m.group(2) else size - 1
        if m.group(2) and end < start:
            return None
        end = min(end, size - 1)
    else:
        n = int(m.group(2))
        if n == 0:
            return None
        start, end = max(0, size - n), size - 1
    if start >= size or start > end:
        return None
    return start, end


def _peer(addr: str) -> str:
    return addr[7:] if addr.startswith("::ffff:") else addr


class _Handler(BaseHTTPRequestHandler):
    server_version = "ZeeFlowPlayer"
    sys_version = ""

    # set on the subclass made per server
    store: Any = None
    allowed: Any = None

    def log_message(self, format, *args):  # the base class names it `format`
        fmt = format
        log.debug("%s %s", self.client_address[0], fmt % args)

    def __getattr__(self, name):
        # Every method other than GET/HEAD: 405 (BaseHTTPRequestHandler would
        # answer 501 for a method it has no do_X for).
        if name.startswith("do_"):
            return self._method_not_allowed
        raise AttributeError(name)

    def _bare(self, code: int, extra: dict | None = None):
        self.send_response(code)
        for k, v in (extra or {}).items():
            self.send_header(k, v)
        self.send_header("Content-Length", "0")
        self.send_header("Connection", "close")
        self.end_headers()
        self.close_connection = True

    def _method_not_allowed(self):
        if not self._client_ok():
            return self._bare(403)
        self._bare(405, {"Allow": "GET, HEAD"})

    def _client_ok(self) -> bool:
        return _peer(self.client_address[0]) in self.allowed

    def do_GET(self):
        self._serve(head=False)

    def do_HEAD(self):
        self._serve(head=True)

    def _serve(self, head: bool):
        if not self._client_ok():
            log.warning(
                "stream: refused %s %s from %s",
                self.command,
                self.path[:80],
                self.client_address[0],
            )
            return self._bare(403)
        m = _PATH_RE.fullmatch(self.path)
        if not m:
            return self._bare(404)
        tid = int(m.group(1))
        if tid <= 0:
            return self._bare(404)
        try:
            f = open(self.store.path(tid), "rb")  # noqa: SIM115 (closed by the `with f` below)
        except (OSError, ValueError):
            return self._bare(404)
        with f:
            size = os.fstat(f.fileno()).st_size
            rng = self.headers.get("Range")
            if rng is not None:
                span = parse_range(rng, size)
                if span is None:
                    return self._bare(416, {"Content-Range": f"bytes */{size}"})
                start, end = span
                self.send_response(206)
            else:
                start, end = 0, size - 1
                self.send_response(200)
            self.send_header("Content-Type", "audio/flac")
            self.send_header("Accept-Ranges", "bytes")
            self.send_header("Content-Length", str(end - start + 1))
            if rng is not None:
                self.send_header("Content-Range", f"bytes {start}-{end}/{size}")
            self.end_headers()
            if head:
                return
            try:
                f.seek(start)
                left = end - start + 1
                while left > 0:
                    chunk = f.read(min(CHUNK, left))
                    if not chunk:
                        break
                    self.wfile.write(chunk)
                    left -= len(chunk)
            except (BrokenPipeError, ConnectionResetError):
                log.debug("stream %d: client closed", tid)


class StreamServer:
    """The listener. `start()` binds and serves in a daemon thread; `stop()`
    shuts it down. The app's lifespan starts it before the player core."""

    def __init__(
        self,
        store,
        bind: str | None = None,
        port: int | None = None,
        allowed_clients: Iterable[str] | None = None,
    ):
        self.store = store
        self.bind = bind if bind is not None else config.STREAM_BIND
        self.port = port if port is not None else config.STREAM_PORT
        self.allowed = Allowed(
            allowed_clients if allowed_clients is not None else config.STREAM_ALLOWED_CLIENTS
        )
        self._httpd = None
        self._thread = None

    @property
    def running(self) -> bool:
        return self._httpd is not None and self._thread is not None and self._thread.is_alive()

    def start(self) -> int:
        """Bind and serve; returns the bound port (useful with port 0)."""
        if self._httpd is not None:
            return self.port
        handler = type("StreamHandler", (_Handler,), {"store": self.store, "allowed": self.allowed})
        httpd = ThreadingHTTPServer((self.bind, self.port), handler)
        httpd.daemon_threads = True
        self._httpd = httpd
        self.port = httpd.server_address[1]
        self._thread = threading.Thread(
            target=httpd.serve_forever,
            kwargs={"poll_interval": 0.1},
            name="stream-http",
            daemon=True,
        )
        self._thread.start()
        log.info(
            "stream listener on http://%s:%d/t/<id>.flac, clients %s",
            self.bind,
            self.port,
            self.allowed,
        )
        return self.port

    def stop(self):
        httpd, self._httpd = self._httpd, None
        if httpd is None:
            return
        httpd.shutdown()
        httpd.server_close()
        if self._thread is not None:
            self._thread.join(timeout=5)
            self._thread = None
