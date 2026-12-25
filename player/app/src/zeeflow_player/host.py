# SPDX-License-Identifier: MIT
"""Client of the ZeeFlow control API (player/control-api.md): how the player talks to its host.

Two users, two connections: the player core sends commands, one at a time; the watcher thread
(player.py) reads the event stream. Both feed `latest`, the newest Status seen, so the core never
works on an older state than its own last command produced.

Rules of the interface that live here:
- a command without an answer is sent once more with the same command_id, so it runs once;
- a session is opened only by `claim()`, which the core calls for a user's action. After another
  player took control nothing here takes it back by itself;
- the host refuses what no longer fits (409); nothing changed there, and the caller gets the
  `code` and decides.
"""

from __future__ import annotations

import contextlib
import http.client
import json
import logging
import socket
import threading
import time
import uuid
from collections.abc import Callable, Iterator
from typing import Any
from urllib.parse import quote, urlsplit

log = logging.getLogger(__name__)

CONNECT_TIMEOUT_S = 3.0
ANSWER_TIMEOUT_S = 8.0
EVENTS_SILENCE_S = 45.0  # the host sends a comment every 15 s
BUSY_WAIT_S = 0.3
MAX_ANSWER = 4 * 1024 * 1024


class HostError(Exception):
    """The host did not do it. `code` is a word for programs."""

    code = "host_error"


class HostUnreachable(HostError):
    """No answer (after the one retry): whether the host carried it out is not known."""

    code = "host_unreachable"


class HostNotSet(HostUnreachable):
    """There is nothing to call."""

    def __init__(self) -> None:
        super().__init__("No host is set up: HOST_URL is empty.")


class HostRefused(HostError):
    """The host said no; nothing changed there."""

    def __init__(self, status: int, code: str, detail: str):
        super().__init__(detail or code)
        self.status = status
        self.code = code


def _is_status(value: Any) -> bool:
    return isinstance(value, dict) and "boot_id" in value and "seq" in value


class HostClient:
    def __init__(
        self,
        url: str | None,
        token: str | None = None,
        client_name: str = "ZeeFlow player",
        session_id: str | None = None,
        on_session: Callable[[str | None], object] | None = None,
    ):
        self.url = url
        parts = urlsplit(url or "")
        self._tls = parts.scheme == "https"
        self._host, self._port = parts.hostname or "", parts.port
        path = parts.path.rstrip("/")
        self._base = path if path.endswith("/v1") else f"{path}/v1"
        self._token = token
        self.client_name = client_name
        self.session_id = session_id
        # called with the new session id: it is saved, so a restarted player still holds the host
        self.on_session = on_session or (lambda sid: None)
        self._command_lock = threading.RLock()
        self._state_lock = threading.Lock()
        self.latest: dict | None = None
        # the first one that is not `loading`: did the host play when this player started?
        self.first: dict | None = None
        self.info: dict | None = None
        self.accepted = 0  # commands carried out so far
        self.connected = False  # kept by the watcher: the event stream is up

    # -- what the host last said --

    @property
    def configured(self) -> bool:
        return bool(self.url)

    def note(self, status: dict) -> None:
        """Keep `status` unless a newer one of the same start of the host is known."""
        with self._state_lock:
            old = self.latest
            if old and old["boot_id"] == status["boot_id"] and old["seq"] > status["seq"]:
                return
            self.latest = status
            if self.first is None and status.get("state") != "loading":
                self.first = status

    @property
    def holds_session(self) -> bool:
        holder = ((self.latest or {}).get("session") or {}).get("session_id")
        return self.session_id is not None and holder == self.session_id

    @property
    def active_output(self) -> str | None:
        return (self.latest or {}).get("active_output_id")

    def output(self, output: str | None = None) -> dict:
        """What the host says of `output` (the active one); empty before it was seen."""
        output = output or self.active_output
        outputs = (self.latest or {}).get("outputs", [])
        return next((o for o in outputs if o.get("output_id") == output), {})

    def plays_on(self) -> dict[str, int]:
        """Outputs whose target plays from its own memory, and for how many seconds more: also
        after a stop, and after a switch to another output."""
        outputs = (self.latest or {}).get("outputs", [])
        return {o["output_id"]: o["plays_on_s"] for o in outputs if o.get("plays_on_s") is not None}

    def level(self, output: str | None = None) -> float | None:
        """The level of `output` (the active one) in dB, None before the host was seen."""
        return self.output(output).get("level_db")

    def has(self, feature: str) -> bool:
        return feature in ((self.info or {}).get("features") or [])

    # -- HTTP --

    def _connect(self, timeout: float) -> http.client.HTTPConnection:
        if not self.url:
            raise HostNotSet()
        kind = http.client.HTTPSConnection if self._tls else http.client.HTTPConnection
        connection = kind(self._host, self._port, timeout=CONNECT_TIMEOUT_S)
        try:
            connection.connect()
        except OSError as e:
            connection.close()
            raise HostUnreachable(f"no connection to {self.url} ({type(e).__name__})") from e
        connection.sock.settimeout(timeout)
        return connection

    def _headers(self) -> dict[str, str]:
        return {"Authorization": f"Bearer {self._token}"} if self._token else {}

    def _once(self, method: str, path: str, body: dict | None) -> Any:
        connection = self._connect(ANSWER_TIMEOUT_S)
        try:
            headers = self._headers()
            raw = None
            if body is not None:
                raw = json.dumps(body).encode()
                headers["Content-Type"] = "application/json"
            connection.request(method, self._base + path, body=raw, headers=headers)
            response = connection.getresponse()
            text = response.read(MAX_ANSWER)
        except (OSError, http.client.HTTPException) as e:
            raise HostUnreachable(f"no answer from {self.url} ({type(e).__name__})") from e
        finally:
            connection.close()
        try:
            data = json.loads(text) if text else {}
        except ValueError:
            data = None
        if response.status == 200 and isinstance(data, dict):
            if _is_status(data):
                self.note(data)
            return data
        problem = data if isinstance(data, dict) else {}
        if _is_status(problem.get("current")):
            self.note(problem["current"])
        raise HostRefused(
            response.status,
            str(problem.get("code") or f"http_{response.status}"),
            str(problem.get("detail") or problem.get("title") or f"HTTP {response.status}"),
        )

    def _send(self, method: str, path: str, body: dict | None = None) -> Any:
        """One request, repeated once when no answer came or the host was busy for a moment."""
        try:
            return self._once(method, path, body)
        except HostUnreachable:
            if not self.url:
                raise
        except HostRefused as e:
            if e.code != "busy":
                raise
            time.sleep(BUSY_WAIT_S)
        return self._once(method, path, body)

    def _carry_out(self, method: str, path: str, body: dict | None = None) -> dict:
        answer = self._send(method, path, body)
        self.accepted += 1
        return answer

    # -- session --

    def claim(self, takeover: bool = False) -> None:
        """Make sure this player controls the host, for a user's action. Raises HostRefused
        `session_held` when another player does: ask the user, then `takeover=True`."""
        with self._command_lock:
            if self.latest is None and self.session_id is not None:
                self.refresh()  # just started: the saved session may still be the host's
            if self.holds_session:
                return
            body = {"client_name": self.client_name, "takeover": takeover}
            answer = self._send("POST", "/session", body)
            self.session_id = answer["session_id"]
            self.on_session(self.session_id)
            self.refresh()

    def refresh(self) -> dict:
        return self._send("GET", "/status")

    def _command(self, method: str, path: str, build: Callable[[], dict]) -> dict:
        """A command that needs the session. `build` makes its body from `latest`, so it can be
        made again after the host said that the state had moved on."""
        with self._command_lock:
            if self.session_id is None:
                raise HostRefused(409, "superseded", "this player does not control the host")
            for attempt in (1, 2):
                body = {
                    **build(),
                    "session_id": self.session_id,
                    "command_id": uuid.uuid4().hex,
                }
                try:
                    return self._carry_out(method, path, body)
                except HostRefused as e:
                    if attempt == 2:
                        raise
                    if e.code == "superseded" and self._nobody_holds_it():
                        self.claim()  # the host restarted: the session is gone, nobody took it
                    elif e.code != "stale_queue":
                        raise
            raise AssertionError("not reached")

    def _nobody_holds_it(self) -> bool:
        return ((self.latest or {}).get("session") or {}).get("session_id") is None

    # -- commands --

    def _revision(self) -> int:
        return ((self.latest or {}).get("queue") or {}).get("revision", 0)

    def load(self, item: dict, position_s: float = 0.0, output: str | None = None) -> dict:
        """Load `item` and play it. Refused when `output` is no longer the active one."""

        def build() -> dict:
            body: dict[str, Any] = {
                "queue_revision": self._revision(),
                "items": [item],
                "start": {"item_id": item["item_id"], "position_s": position_s, "play": True},
            }
            if output:
                body["expect"] = {"output_id": output}
            return body

        return self._command("PUT", "/queue", build)

    def set_queue(self, items: list[dict]) -> dict:
        """The current item, and the one to run into after it."""
        return self._command(
            "PUT", "/queue", lambda: {"queue_revision": self._revision(), "items": items}
        )

    def play(self) -> dict:
        """Go on with the current item where it was paused."""
        return self._command("POST", "/transport", lambda: {"action": "play"})

    def pause(self) -> dict:
        return self._command("POST", "/transport", lambda: {"action": "pause"})

    def seek(self, item_id: str, position_s: float) -> dict:
        body = {"action": "seek", "item_id": item_id, "position_s": max(0.0, position_s)}
        return self._command("POST", "/transport", lambda: body)

    def stop(self) -> dict:
        """Needs no session: stop always works."""
        with self._command_lock:
            return self._carry_out("POST", "/stop")

    def set_active_output(self, output: str) -> dict:
        return self._command("PUT", "/active-output", lambda: {"output_id": output})

    def set_volume(
        self, output: str, level_db: float, from_db: float | None, allow_large_step: bool = False
    ) -> dict:
        """`from_db`: the level the user saw. Going down needs no session, so a player that lost
        control can still make it quieter."""
        path = f"/outputs/{quote(output, safe='')}/volume"
        body: dict[str, Any] = {"level_db": level_db}
        if from_db is not None:
            body["from_db"] = from_db
        if allow_large_step:
            body["allow_large_step"] = True
        known = self.level(output)
        if known is not None and level_db <= known and not self.holds_session:
            with self._command_lock:
                return self._carry_out("PUT", path, body)
        return self._command("PUT", path, lambda: body)

    def dsp(self, output: str) -> dict:
        """The filters, shapers, modulators and formats `output` can have, and those it has."""
        return self._send("GET", f"/outputs/{quote(output, safe='')}/dsp")

    def set_dsp(self, output: str, choose: dict[str, str], when: str) -> dict:
        path = f"/outputs/{quote(output, safe='')}/dsp"
        return self._command("PUT", path, lambda: {"choose": choose, "when": when})

    def listening(self) -> dict:
        """The blind listening test as it stands."""
        return self._send("GET", "/listening-test")

    def listening_prepare(self, body: dict) -> dict:
        return self._command("PUT", "/listening-test", lambda: body)

    def listening_act(self, body: dict) -> dict:
        return self._command("POST", "/listening-test", lambda: body)

    # -- the event stream (the watcher thread) --

    def events(self) -> Iterator[dict]:
        """The Status after every change, each noted in `latest`. Ends or raises HostUnreachable
        when the stream breaks; the first one is the full state, so a new call misses nothing.

        The stream names our session: while it is open the host gives the session to nobody
        without a takeover. After a new claim it is therefore opened again."""
        self.info = self._send("GET", "/info")
        while True:
            session = self.session_id if self.holds_session else None
            yield from self._stream(session)
            if not self._claimed_since(session):
                return

    def _claimed_since(self, session: str | None) -> bool:
        return self.holds_session and self.session_id != session

    def _stream(self, session: str | None) -> Iterator[dict]:
        connection = self._connect(EVENTS_SILENCE_S)
        try:
            headers = {**self._headers(), "Accept": "text/event-stream"}
            query = f"?session_id={quote(session, safe='')}" if session else ""
            connection.request("GET", f"{self._base}/events{query}", headers=headers)
            response = connection.getresponse()
            if response.status != 200:
                raise HostRefused(response.status, f"http_{response.status}", "no event stream")
            data: list[str] = []
            while True:
                line = response.readline(MAX_ANSWER)
                if not line:
                    return
                text = line.decode("utf-8", "replace").rstrip("\r\n")
                if text.startswith("data:"):
                    data.append(text[5:].removeprefix(" "))
                elif not text:
                    if data:
                        status = json.loads("\n".join(data))
                        data = []
                        if _is_status(status):
                            self.note(status)
                            yield status
                    if self._claimed_since(session):  # also after a keepalive comment
                        return
        except (OSError, http.client.HTTPException, ValueError) as e:
            raise HostUnreachable(f"the event stream broke ({type(e).__name__})") from e
        finally:
            sock = connection.sock
            if sock is not None:
                with contextlib.suppress(OSError):
                    sock.shutdown(socket.SHUT_RDWR)
            connection.close()
