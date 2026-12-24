# SPDX-License-Identifier: MIT
"""HTTP plumbing in front of every route: request ids and the request log, who may talk to the
page (host names, login, no writes from other web sites), and the cache headers.

Two small ASGI classes, so that the live status stream is never buffered:

  Plumbing   request id, one log line per request, cache and frame headers
  Gate       403 for a foreign host name, 401 without the login, and for every write 403 from
             another site, 415 unless the body is JSON, 413 past MAX_BODY

Behind a reverse proxy with a login of its own, leave PLAYER_PASSWORD empty, keep UI_BIND on
127.0.0.1 so that nobody gets around the proxy, and set PUBLIC_ORIGIN.
"""

from __future__ import annotations

import contextvars
import ipaddress
import json
import logging
import re
import sys
import time
import uuid
from collections.abc import Awaitable, Callable, Iterable, MutableMapping
from typing import Any
from urllib.parse import urlsplit

from fastapi import APIRouter
from starlette.datastructures import Headers, MutableHeaders

from zeeflow_player.login import Login

Scope = MutableMapping[str, Any]
Message = MutableMapping[str, Any]
Receive = Callable[[], Awaitable[Message]]
Send = Callable[[Message], Awaitable[None]]
ASGIApp = Callable[[Scope, Receive, Send], Awaitable[None]]

log = logging.getLogger("zeeflow_player.web")

MAX_BODY = 64 * 1024  # the pages send big queues in batches below this
OPEN_PATHS = frozenset({"/login", "/api/health", "/api/version"})  # no data in any of them
QUIET_PATHS = frozenset({"/api/health", "/api/player/status", "/api/player/events"})
# Names that only a home network or this machine gives out. An attacker's web site cannot carry
# one, so a page there that points its own name at this address (DNS rebinding) is refused.
LOCAL_SUFFIXES = (".local", ".lan", ".home", ".internal", ".home.arpa", ".localhost")
_REQUEST_ID = re.compile(r"[A-Za-z0-9._-]{1,64}")
request_id: contextvars.ContextVar[str] = contextvars.ContextVar("request_id", default="-")


def router() -> APIRouter:
    return APIRouter()


# --- Logging ---

# Libraries that tell of every HTTP request they make, some with the signed address.
QUIET_LOGGERS = ("uvicorn.access", "httpcore", "httpx", "urllib3", "tidalapi", "requests")


class _WithRequestId(logging.Filter):
    def filter(self, record: logging.LogRecord) -> bool:
        record.request_id = request_id.get()
        return True


def setup_logging(level: str = "info") -> None:
    """One line per record on standard error, with the id of the request it belongs to."""
    root = logging.getLogger()
    if not any(getattr(h, "zeeflow", False) for h in root.handlers):
        handler = logging.StreamHandler(sys.stderr)
        handler.zeeflow = True  # type: ignore[attr-defined]
        handler.addFilter(_WithRequestId())
        handler.setFormatter(
            logging.Formatter("%(asctime)s %(levelname)s %(name)s [%(request_id)s] %(message)s")
        )
        root.addHandler(handler)
    root.setLevel(getattr(logging, level.upper(), logging.INFO))
    for name in QUIET_LOGGERS:
        logging.getLogger(name).setLevel(logging.WARNING)


# --- Middleware ---


class Plumbing:
    def __init__(self, app: ASGIApp) -> None:
        self.app = app

    async def __call__(self, scope: Scope, receive: Receive, send: Send) -> None:
        if scope["type"] != "http":
            await self.app(scope, receive, send)
            return
        given = Headers(scope=scope).get("x-request-id", "")
        rid = given if _REQUEST_ID.fullmatch(given) else uuid.uuid4().hex[:16]
        token = request_id.set(rid)
        path: str = scope["path"]
        started, status = time.monotonic(), 500

        async def send_with_headers(message: Message) -> None:
            nonlocal status
            if message["type"] == "http.response.start":
                status = message["status"]
                headers = MutableHeaders(scope=message)
                headers["X-Request-ID"] = rid
                headers["X-Content-Type-Options"] = "nosniff"
                headers["X-Frame-Options"] = "DENY"
                # The page and its scripts are always fetched anew, so an update shows on a plain
                # reload. An API answer is never stored unless its route said otherwise (artwork).
                page = path == "/" or path.endswith((".html", ".js", ".css"))
                if page or (path.startswith("/api/") and "cache-control" not in headers):
                    headers["Cache-Control"] = "no-store"
            await send(message)

        try:
            await self.app(scope, receive, send_with_headers)
        finally:
            level = logging.DEBUG if path in QUIET_PATHS and status < 400 else logging.INFO
            ms = (time.monotonic() - started) * 1000
            log.log(level, "%s %s %d %.0f ms", scope["method"], path, status, ms)
            request_id.reset(token)


class Gate:
    def __init__(
        self,
        app: ASGIApp,
        login: Login,
        public_origin: str | None = None,
        allowed_hosts: Iterable[str] = (),
    ) -> None:
        self.app = app
        self.login = login
        self.public_origin = public_origin
        self.allowed = {h.lower() for h in allowed_hosts}
        if public_origin:
            self.allowed.add((urlsplit(public_origin).hostname or "").lower())

    def host_ok(self, host: str) -> bool:
        """An address, a local name, or a name from the settings."""
        if "*" in self.allowed:
            return True
        try:
            name = (urlsplit(f"//{host}").hostname or "").lower().rstrip(".")
        except ValueError:
            return False
        if not name:
            return False
        if name in self.allowed or ("." not in name and ":" not in name):
            return True  # a bare name ("localhost", "nas") cannot be somebody's web site
        if name.endswith(LOCAL_SUFFIXES):
            return True
        try:
            ipaddress.ip_address(name)
        except ValueError:
            return False
        return True

    def same_site(self, headers: Headers) -> bool:
        """Browsers say where a request comes from. A program that says nothing is no browser."""
        fetch_site = headers.get("sec-fetch-site")
        if fetch_site is not None:
            return fetch_site in ("same-origin", "none")
        origin = headers.get("origin")
        if origin is None or origin == self.public_origin:
            return True
        return urlsplit(origin).netloc.lower() == headers.get("host", "").lower()

    async def __call__(self, scope: Scope, receive: Receive, send: Send) -> None:
        if scope["type"] != "http":
            if scope["type"] == "lifespan":
                await self.app(scope, receive, send)
            return  # no WebSockets here
        headers = Headers(scope=scope)
        path: str = scope["path"]
        if not self.host_ok(headers.get("host", "")):
            await refuse(send, 403, "host_not_allowed", "This host name is not in ALLOWED_HOSTS")
            return
        if scope["method"] not in ("GET", "HEAD", "OPTIONS"):
            if not self.same_site(headers):
                await refuse(send, 403, "cross_origin", "Refused: sent by another web site")
                return
            kind = headers.get("content-type", "").split(";")[0].strip().lower()
            if kind != "application/json":
                await refuse(send, 415, "not_json", "Content-Type must be application/json")
                return
            size = headers.get("content-length")
            if size is not None and (not size.isdigit() or int(size) > MAX_BODY):
                await refuse(send, 413, "too_large", f"More than {MAX_BODY} bytes")
                return
            receive = _limited(receive)
        if path not in OPEN_PATHS and not await self.login.allows(headers):
            if path == "/":
                await redirect(send, "/login")
            else:
                await refuse(send, 401, "login_required", "Log in first")
            return
        await self.app(scope, receive, send)


def _limited(receive: Receive) -> Receive:
    """A body without a length (chunked) is cut off at the limit: the route sees a broken one."""
    seen = 0

    async def limited() -> Message:
        nonlocal seen
        message = await receive()
        seen += len(message.get("body", b""))
        if seen > MAX_BODY:
            return {"type": "http.disconnect"}
        return message

    return limited


async def refuse(send: Send, status: int, code: str, detail: str) -> None:
    body = json.dumps({"detail": detail, "code": code}).encode()
    headers = [(b"content-type", b"application/json"), (b"content-length", b"%d" % len(body))]
    await send({"type": "http.response.start", "status": status, "headers": headers})
    await send({"type": "http.response.body", "body": body})


async def redirect(send: Send, to: str) -> None:
    headers = [(b"location", to.encode()), (b"content-length", b"0")]
    await send({"type": "http.response.start", "status": 303, "headers": headers})
    await send({"type": "http.response.body", "body": b""})
