# SPDX-License-Identifier: MIT
"""A host that plays nothing: the control API of ../../control-api.md, kept in memory.

The tests drive it by hand (`starts()`, `ends()`, `fails()`, `restart()`, ...). To try the player
without any audio machine, run it; it then fetches every track and lets the time pass:

    uv run python tests/fake_host.py            # http://127.0.0.1:18800
    HOST_URL=http://127.0.0.1:18800 uv run zeeflow-player
"""

from __future__ import annotations

import argparse
import copy
import json
import threading
import time
import urllib.request
import uuid
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import parse_qs, unquote, urlsplit

ALLOWED = {
    "session": {"client_name", "takeover"},
    "queue": {"session_id", "command_id", "queue_revision", "items", "start", "expect"},
    "transport": {"session_id", "command_id", "action", "item_id", "position_s", "expect"},
    "active-output": {"session_id", "command_id", "output_id"},
    "dsp": {"session_id", "command_id", "choose", "when"},
    "listening-test": {
        "session_id",
        "command_id",
        "b",
        "passage",
        "length_s",
        "check",
        "loud_db_spl",
        "do",
        "task",
        "rounds",
        "button",
    },
    "volume": {
        "session_id",
        "command_id",
        "level_db",
        "from_db",
        "allow_large_step",
    },
}


class Refused(Exception):
    def __init__(self, status: int, code: str, detail: str = ""):
        super().__init__(detail or code)
        self.status, self.code = status, code


class FakeHost:
    def __init__(self, port: int = 0, token: str | None = None, auto: bool = False):
        self.lock = threading.RLock()
        self.changed = threading.Condition(self.lock)
        self.token = token
        self.auto = auto
        self.speed = 1.0
        self.features = ["trim", "dsp"]
        self.says_why = True  # `stopped_by` in the status; a host may leave it out
        # what was asked, in order, without the reads: ("load", url, position), ("queue", [urls]),
        # ("play",), ("pause",), ("seek", s), ("stop",), ("volume", output, db), ("output", id),
        # ("session", takeover), ("dsp", output, choose, when)
        self.calls: list[tuple] = []
        self.plays_on: dict[str, int] = {}  # output -> seconds its target plays from memory
        self.refuse: dict[str, tuple[int, str]] = {}  # call name -> (status, code)
        self.next_load = "ready"  # `load` of the tracks after the current one
        self.streams: list[str | None] = []  # the session each event stream was opened with
        self.drop_answers = 0  # carry out so many commands without answering
        self.open = True
        self.outputs = {
            "speakers": {"name": "Speakers", "level": -16.0, "max": 0.0, "step": 6.0},
            "headphones": {"name": "Headphones", "level": -30.0, "max": -6.0, "step": 6.0},
        }
        self._reset()
        self.server = ThreadingHTTPServer(("127.0.0.1", port), _handler(self))
        self.server.daemon_threads = True
        self.url = f"http://127.0.0.1:{self.server.server_address[1]}"
        threading.Thread(target=self.server.serve_forever, args=(0.02,), daemon=True).start()
        if auto:
            threading.Thread(target=self._clock, daemon=True).start()

    def _reset(self) -> None:
        self.boot_id = f"b-{uuid.uuid4().hex[:8]}"
        self.seq = 0
        self.session: dict | None = None
        self.state = "stopped"
        self.items: list[dict] = []
        self.revision = 0
        self.current: str | None = None
        self.position = 0.0
        self.serial = 0
        self.error: dict | None = None
        self.stopped_by: str | None = None
        self.shaper = "flat"
        self.active = "speakers"
        self.test: tuple | None = None
        self.serial_of_test = 0
        self.done: dict[str, str] = {}

    # -- what the tests do --

    def close(self) -> None:
        self.open = False
        with self.changed:
            self.changed.notify_all()
        self.server.shutdown()
        self.server.server_close()

    def _moved(self) -> None:
        with self.changed:
            self.seq += 1
            self.changed.notify_all()

    def starts(self) -> None:
        """The loaded track is audible."""
        with self.lock:
            self.state = "playing"
            self._moved()

    def _next_item(self) -> dict | None:
        ids = [i["item_id"] for i in self.items]
        at = ids.index(self.current) + 1 if self.current in ids else len(ids)
        return self.items[at] if at < len(self.items) else None

    def ends(self) -> None:
        """The current track is over: the next one in the list starts, or the host stops."""
        with self.lock:
            following = self._next_item()
            if following is None:
                self._stop("end")
            else:
                self.current = following["item_id"]
                self.serial += 1
                self.position = 0.0
            self._moved()

    def dsp(self, output: str) -> dict:
        names = {"flat": None, "shaped": None, "fifth": "needs 352.8 kHz"}
        options = [
            {
                "id": key,
                "name": key.title(),
                "summary": "",
                "cost": "low",
                "group": "Plain" if key == "flat" else "Shaped",
                "rates_hz": [705600, 768000],
                "cpu_share": None,
                "cpu_share_from": None,
                "recommended": key == "shaped",
                "refused": refused,
            }
            for key, refused in names.items()
        ]
        kinds = [{"kind": "shaper", "chosen": self.shaper, "options": options}]
        return {"output_id": output, "kept": False, "kinds": kinds}

    def fails(self, code: str, next_one: bool = False) -> None:
        with self.lock:
            item = self._next_item() if next_one else self._item()
            assert item is not None
            self._stop("error")
            self.error = {
                "code": code,
                "detail": f"test: {code}",
                "item_id": item["item_id"],
                "play_serial": self.serial,
            }
            self._moved()

    def says(self, code: str, detail: str) -> None:
        """A `last_error` that comes on its own, for example a moment after a stop."""
        with self.lock:
            self.error = {
                "code": code,
                "detail": detail,
                "item_id": self.current,
                "play_serial": self.serial,
            }
            self._moved()

    def somebody_stops(self) -> None:
        with self.lock:
            self._stop("command")
            self._moved()

    def somebody_takes_over(self, name: str = "kitchen") -> None:
        with self.lock:
            self.session = {"session_id": f"s-{uuid.uuid4().hex}", "client_name": name}
            self._moved()

    def restart(self) -> None:
        with self.lock:
            self._reset()
            self._moved()

    def named(self, name: str) -> list[tuple]:
        return [c for c in self.calls if c[0] == name]

    @property
    def loaded(self) -> list[str]:
        """The addresses it was told to play, one per load."""
        return [c[1] for c in self.named("load")]

    @property
    def queued(self) -> list[str]:
        """What it holds after the current track."""
        ids = [i["item_id"] for i in self.items]
        return [i["url"] for i in self.items[ids.index(self.current) + 1 :]] if self.current else []

    # -- the interface --

    def _item(self) -> dict | None:
        return next((i for i in self.items if i["item_id"] == self.current), None)

    def _duration(self) -> float:
        return float((self._item() or {}).get("duration_s") or 200.0)

    def _stop(self, why: str) -> None:
        self.state, self.position, self.stopped_by = "stopped", 0.0, why

    def info(self) -> dict:
        return {
            "name": "fake host",
            "api_version": "1.0",
            "boot_id": self.boot_id,
            "features": self.features,
            "max_queue_items": 2,
            "formats": ["audio/flac"],
            "outputs": [
                {
                    "output_id": key,
                    "name": o["name"],
                    "min_db": -120,
                    "max_db": o["max"],
                    "start_db": o["level"],
                    "max_step_up_db": o["step"],
                    "preload": key in self.plays_on,
                }
                for key, o in self.outputs.items()
            ],
        }

    def status(self) -> dict:
        with self.lock:
            loaded = self.state in ("playing", "paused")
            status = {
                "boot_id": self.boot_id,
                "seq": self.seq,
                "session": self.session or {"session_id": None, "client_name": None},
                "state": self.state,
                "active_output_id": self.active,
                "play_serial": self.serial,
                "current_item_id": self.current,
                "position_s": round(self.position, 2),
                "duration_s": self._duration() if loaded else None,
                "queue": {
                    "revision": self.revision,
                    "items": [
                        {
                            "item_id": i["item_id"],
                            "load": "ready" if i["item_id"] == self.current else self.next_load,
                        }
                        for i in self.items
                    ],
                },
                "outputs": [
                    {
                        "output_id": key,
                        "level_db": o["level"],
                        "ceiling_db": o["max"],
                        "guard": None,
                        "plays_on_s": self.plays_on.get(key),
                        "dsp": {"chosen": {"shaper": self.shaper}, "pending": False},
                    }
                    for key, o in self.outputs.items()
                ],
                "last_error": self.error,
            }
            if self.says_why:
                status["stopped_by"] = self.stopped_by if self.state == "stopped" else None
            return status

    def _need_session(self, body: dict) -> None:
        if not body.get("command_id"):
            raise Refused(422, "invalid", "no command_id")
        if not self.session or body.get("session_id") != self.session["session_id"]:
            raise Refused(409, "superseded")

    def _check(self, name: str) -> None:
        if name in self.refuse:
            raise Refused(*self.refuse[name])

    def do_session(self, body: dict) -> dict:
        self._check("session")
        if self.session and not body.get("takeover"):
            raise Refused(409, "session_held", f"{self.session['client_name']} has control")
        self.session = {
            "session_id": f"s-{uuid.uuid4().hex}",
            "client_name": body["client_name"],
        }
        self.calls.append(("session", bool(body.get("takeover"))))
        self._moved()
        return {"session_id": self.session["session_id"], "boot_id": self.boot_id}

    def do_queue(self, body: dict) -> None:
        self._need_session(body)
        if body["queue_revision"] != self.revision:
            raise Refused(409, "stale_queue")
        ids = [i["item_id"] for i in body["items"]]
        if len(ids) != len(set(ids)) or len(ids) > 2:
            raise Refused(422, "invalid", "items")
        start = body.get("start")
        if start:
            self._check("load")
            expected = (body.get("expect") or {}).get("output_id")
            if expected is not None and expected != self.active:
                raise Refused(409, "expectation_failed")
            self.items = body["items"]
            self.current = start["item_id"]
            self.position = start.get("position_s", 0.0)
            self.state = "loading"
            self.error = None
            self.serial += 1
            self.calls.append(("load", (self._item() or {})["url"], self.position))
        else:
            self._check("queue")
            if self.current not in ids:
                raise Refused(409, "current_missing")
            old = {i["item_id"]: i for i in self.items}
            for item in body["items"]:
                if old.get(item["item_id"], item) != item:
                    raise Refused(422, "invalid", "an item changed its content")
            self.items = body["items"]
            self.calls.append(("queue", [i["url"] for i in self.items]))
        self.revision += 1

    def do_transport(self, body: dict) -> None:
        self._need_session(body)
        action = body["action"]
        self._check(action)
        if self.current is None:
            raise Refused(404, "no_such_item")
        if action == "seek":
            if body["item_id"] != self.current:
                raise Refused(404, "no_such_item")
            self.position = body["position_s"]
            self.calls.append(("seek", self.position))
            return
        self.calls.append((action,))
        if self.state != "stopped":
            self.state = "playing" if action == "play" else "paused"

    def do_stop(self, body: dict | None) -> None:
        self._check("stop")
        self.calls.append(("stop",))
        if self.state != "stopped":
            self._stop("command")

    def do_output(self, body: dict) -> None:
        self._need_session(body)
        self._check("output")
        if body["output_id"] not in self.outputs:
            raise Refused(404, "no_such_output")
        self.active = body["output_id"]
        self.calls.append(("output", self.active))
        self._stop("command")

    def do_dsp(self, output: str, body: dict) -> None:
        self._need_session(body)
        chosen = body["choose"].get("shaper")
        known = {o["id"]: o["refused"] for o in self.dsp(output)["kinds"][0]["options"]}
        if set(body["choose"]) != {"shaper"} or chosen not in known:
            raise Refused(404, "no_such_option")
        if known[chosen]:
            raise Refused(409, "option_refused", known[chosen])
        self.shaper = chosen
        self.calls.append(("dsp", output, body["choose"], body["when"]))

    # A blind test that is ready at once and is answered by `result`.

    def listening(self) -> dict:
        b, session, result = self.test or (None, None, None)
        stage = "none" if b is None else "over" if result else "rounds" if session else "ready"
        report = None if b is None else {"a": self.made_with}
        return {
            "stage": stage,
            "playing": False,
            "b": b,
            "report": report,
            "session": session,
            "result": result,
        }

    def do_listening(self, body: dict) -> None:
        self._need_session(body)
        if self.current is None:
            raise Refused(409, "out_of_reach", "play the track first")
        if "b" in body:
            self.test, self.made_with = (body["b"], None, None), {"shaper": self.shaper}
            self.calls.append(("prepare", body["b"]))
            return
        self.calls.append((body["do"],))
        if self.test is None:
            raise Refused(409, "no_test")
        b, session, _ = self.test
        if body["do"] == "begin":
            self.serial_of_test += 1
            session = {"seal": f"seal-{self.serial_of_test}", "task": body["task"], "rounds": 16}
            self.test, self.state, self.position = (b, session, None), "playing", 2.0
        elif body["do"] == "answer":
            over = {"verdict": "heard", "right": 7, "rounds": 7, "luck": 0.0078, "check_step": 0}
            self.test = (b, session, over)
        elif body["do"] == "close":
            self.test, self.state, self.position = None, "paused", 2.0

    def do_volume(self, output: str, body: dict) -> None:
        self._check("volume")
        out = self.outputs.get(output)
        if out is None:
            raise Refused(404, "no_such_output")
        level = body["level_db"]
        if level > out["level"]:
            self._need_session(body)
            if "from_db" not in body:
                raise Refused(422, "invalid", "from_db")
            if abs(body["from_db"] - out["level"]) > 0.5:
                raise Refused(409, "level_moved", f"{output} is at {out['level']} dB")
            if level > out["max"]:
                raise Refused(409, "above_ceiling")
            if level - out["level"] > out["step"] and not body.get("allow_large_step"):
                raise Refused(409, "step_too_large")
        out["level"] = level
        self.calls.append(("volume", output, level))

    def command(self, kind: str, body: dict, output: str = "") -> dict:
        unknown = set(body) - ALLOWED.get(kind, set())
        if unknown and kind != "stop":
            raise Refused(422, "unknown_field", ", ".join(sorted(unknown)))
        with self.lock:
            if kind == "session":
                return self.do_session(body)
            key, text = body.get("command_id"), json.dumps(body, sort_keys=True)
            if key in self.done:
                if self.done[key] != text:
                    raise Refused(422, "command_id_reused")
                return self.status()
            if kind == "listening-test":
                self.do_listening(body)
                self.done[key] = text
                self._moved()
                return self.listening()
            if kind in ("volume", "dsp"):
                {"volume": self.do_volume, "dsp": self.do_dsp}[kind](output, body)
            else:
                {
                    "queue": self.do_queue,
                    "transport": self.do_transport,
                    "stop": self.do_stop,
                    "active-output": self.do_output,
                }[kind](body)
            if key:
                self.done[key] = text
            self._moved()
            return self.status()

    # -- on its own (auto) --

    def _clock(self) -> None:
        last = time.monotonic()
        while self.open:
            time.sleep(0.1)
            now = time.monotonic()
            passed, last = (now - last) * self.speed, now
            with self.lock:
                item, serial, state = self._item(), self.serial, self.state
            if state == "loading" and item is not None:
                try:
                    with urllib.request.urlopen(item["url"], timeout=10) as r:
                        ok = r.read(4) == b"fLaC"
                    error = None if ok else "bad_audio"
                except OSError as e:
                    print(f"fetch failed: {item['url']}: {e}")
                    error = "fetch_failed"
                with self.lock:
                    if self.serial == serial and self.state == "loading":
                        self.fails(error) if error else self.starts()
            elif state == "playing":
                with self.lock:
                    if self.serial == serial and self.state == "playing":
                        self.position += passed
                        if self.position >= self._duration():
                            self.ends()
                        elif int(self.position) != int(self.position - passed):
                            self._moved()


def _handler(host: FakeHost):
    class Handler(BaseHTTPRequestHandler):
        protocol_version = "HTTP/1.1"

        def log_message(self, format, *args):
            pass

        def answer(self, status: int, data: dict, kind: str = "application/json") -> None:
            body = json.dumps(data).encode()
            self.send_response(status)
            self.send_header("Content-Type", kind)
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)

        def problem(self, e: Refused) -> None:
            data = {
                "type": "about:blank",
                "title": e.code,
                "status": e.status,
                "code": e.code,
                "detail": str(e),
                "retryable": e.status == 503,
                "current": host.status(),
            }
            self.answer(e.status, data, "application/problem+json")

        def allowed(self) -> bool:
            if host.token and self.headers.get("Authorization") != f"Bearer {host.token}":
                self.problem(Refused(401, "unauthorized"))
                return False
            return True

        def do_GET(self) -> None:
            if not self.allowed():
                return
            path = urlsplit(self.path).path
            if path == "/v1/info":
                self.answer(200, host.info())
            elif path == "/v1/status":
                self.answer(200, copy.deepcopy(host.status()))
            elif path.startswith("/v1/outputs/") and path.endswith("/dsp"):
                output = unquote(path.split("/")[3])
                if output in host.outputs:
                    self.answer(200, host.dsp(output))
                else:
                    self.problem(Refused(404, "no_such_output"))
            elif path == "/v1/listening-test":
                self.answer(200, copy.deepcopy(host.listening()))
            elif path == "/v1/events":
                ids = parse_qs(urlsplit(self.path).query).get("session_id", [None])
                host.streams.append(ids[0])
                self.events()
            else:
                self.problem(Refused(404, "not_found"))

        def events(self) -> None:
            self.send_response(200)
            self.send_header("Content-Type", "text/event-stream")
            self.send_header("Connection", "close")
            self.end_headers()
            self.close_connection = True
            sent = None
            boot = host.boot_id
            try:
                while host.open and boot == host.boot_id:  # a restart ends every stream
                    with host.changed:
                        if sent == host.seq:
                            host.changed.wait(1.0)
                        status, sent = host.status(), host.seq
                    self.wfile.write(f"event: status\ndata: {json.dumps(status)}\n\n".encode())
                    self.wfile.write(b": keepalive\n\n")
                    self.wfile.flush()
            except OSError:
                pass

        def command(self) -> None:
            raw = self.rfile.read(int(self.headers.get("Content-Length") or 0))
            if not self.allowed():
                return
            parts = urlsplit(self.path).path.removeprefix("/v1/").split("/")
            kind, output = (parts[2], unquote(parts[1])) if len(parts) == 3 else (parts[0], "")
            assert not parse_qs(urlsplit(self.path).query)
            try:
                data = host.command(kind, json.loads(raw) if raw else {}, output)
            except Refused as e:
                self.problem(e)
                return
            if host.drop_answers > 0:
                host.drop_answers -= 1
                self.close_connection = True
                return
            self.answer(200, data)

        do_POST = do_PUT = command

    return Handler


def main() -> None:
    p = argparse.ArgumentParser(description="A ZeeFlow host that plays nothing")
    p.add_argument("--port", type=int, default=18800)
    p.add_argument("--token", default=None)
    p.add_argument("--speed", type=float, default=1.0, help="how fast the time passes")
    args = p.parse_args()
    host = FakeHost(args.port, args.token, auto=True)
    host.speed = args.speed
    print(f"fake host on {host.url}, Ctrl+C ends it")
    try:
        seen = 0
        while True:
            time.sleep(0.2)
            for call in host.calls[seen:]:
                print(*call)
            seen = len(host.calls)
    except KeyboardInterrupt:
        host.close()


if __name__ == "__main__":
    main()
