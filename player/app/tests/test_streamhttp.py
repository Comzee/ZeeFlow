# SPDX-License-Identifier: MIT
"""File listener (streamhttp.py) on a loopback port."""

import http.client
import socket
from pathlib import Path

import pytest

from zeeflow_player import config, streamhttp
from zeeflow_player.streamhttp import Allowed, StreamServer, parse_range
from zeeflow_player.streamstore import StreamStore

DATA = bytes(range(256)) * 40  # 10240 bytes
SIZE = len(DATA)


class NoFetchStore(StreamStore):
    def ensure(self, meta):  # the listener must never call this
        raise AssertionError("the listener started a fetch")


@pytest.fixture
def store(tmp_path):
    def resolve(tid):
        raise AssertionError("the listener caused a resolve")

    s = NoFetchStore(cache_dir=str(tmp_path / "cache"), resolve=resolve, fetch=lambda u, o: None)
    with open(s.path(42), "wb") as f:
        f.write(DATA)
    return s


@pytest.fixture
def server(store):
    srv = StreamServer(store, bind="127.0.0.1", port=0, allowed_clients=["127.0.0.1"])
    srv.start()
    yield srv
    srv.stop()


def _req(srv, method, path, headers=None):
    conn = http.client.HTTPConnection("127.0.0.1", srv.port, timeout=5)
    try:
        conn.request(method, path, headers=headers or {})
        resp = conn.getresponse()
        body = resp.read()
        return resp.status, dict(resp.getheaders()), body
    finally:
        conn.close()


def _raw(srv, request: bytes) -> bytes:
    with socket.create_connection(("127.0.0.1", srv.port), timeout=5) as s:
        s.sendall(request)
        data = b""
        while True:
            c = s.recv(65536)
            if not c:
                break
            data += c
    return data


def test_get_full_file(server):
    status, h, body = _req(server, "GET", "/t/42.flac")
    assert status == 200
    assert body == DATA
    assert h["Content-Length"] == str(SIZE)
    assert h["Accept-Ranges"] == "bytes"
    assert h["Content-Type"] == "audio/flac"
    assert "Content-Range" not in h


def test_head(server):
    status, h, body = _req(server, "HEAD", "/t/42.flac")
    assert status == 200
    assert body == b""
    assert h["Content-Length"] == str(SIZE)
    assert h["Accept-Ranges"] == "bytes"


def test_range_start_end(server):
    status, h, body = _req(server, "GET", "/t/42.flac", {"Range": "bytes=100-199"})
    assert status == 206
    assert body == DATA[100:200]
    assert h["Content-Length"] == "100"
    assert h["Content-Range"] == f"bytes 100-199/{SIZE}"


def test_range_open_ended(server):
    status, h, body = _req(server, "GET", "/t/42.flac", {"Range": "bytes=10000-"})
    assert status == 206
    assert body == DATA[10000:]
    assert h["Content-Range"] == f"bytes 10000-{SIZE - 1}/{SIZE}"


def test_range_suffix(server):
    status, h, body = _req(server, "GET", "/t/42.flac", {"Range": "bytes=-500"})
    assert status == 206
    assert body == DATA[-500:]
    assert h["Content-Range"] == f"bytes {SIZE - 500}-{SIZE - 1}/{SIZE}"


def test_range_end_past_size_is_clamped(server):
    status, _h, body = _req(server, "GET", "/t/42.flac", {"Range": f"bytes=10200-{SIZE * 2}"})
    assert status == 206
    assert body == DATA[10200:]


def test_head_with_range(server):
    status, h, body = _req(server, "HEAD", "/t/42.flac", {"Range": "bytes=0-9"})
    assert status == 206
    assert body == b""
    assert h["Content-Length"] == "10"


@pytest.mark.parametrize(
    "rng",
    [
        f"bytes={SIZE}-",
        f"bytes={SIZE + 5}-{SIZE + 10}",
        "bytes=-0",
        "bytes=5-2",
        "bytes=-",
        "items=0-1",
        "bytes=0-1,5-6",
    ],
)
def test_unsatisfiable_range_is_416(server, rng):
    status, h, body = _req(server, "GET", "/t/42.flac", {"Range": rng})
    assert status == 416
    assert h["Content-Range"] == f"bytes */{SIZE}"
    assert body == b""


@pytest.mark.parametrize(
    "path",
    [
        "/t/43.flac",  # not cached: 404, never a fetch
        "/t/0.flac",
        "/t/../x",
        "/t/1.flac/..",
        "/t/42.flac/..",
        "/t/..%2F42.flac",
        "/t/42.flac?x=1",
        "/t/42.mp3",
        "/t/abc.flac",
        "/t/1234567890123.flac",
        "/42.flac",
        "/",
        "/api/health",
    ],
)
def test_other_paths_are_404(server, path):
    status, _, _ = _req(server, "GET", path)
    assert status == 404


def test_traversal_on_the_wire_is_404(server, tmp_path):
    (tmp_path / "secret").write_bytes(b"secret")
    for p in (b"/t/../secret", b"/t/../../secret", b"/t/42.flac/../../secret"):
        resp = _raw(server, b"GET " + p + b" HTTP/1.0\r\n\r\n")
        assert resp.startswith(b"HTTP/1.0 404"), resp[:40]
        assert b"secret" not in resp


@pytest.mark.parametrize("method", ["POST", "PUT", "DELETE", "PATCH", "OPTIONS", "FOO"])
def test_other_methods_are_405(server, method):
    status, h, _ = _req(server, method, "/t/42.flac")
    assert status == 405
    assert h["Allow"] == "GET, HEAD"


def test_peer_outside_allowlist_is_403(store):
    srv = StreamServer(
        store, bind="127.0.0.1", port=0, allowed_clients=["192.168.1.30", "192.168.1.31"]
    )
    srv.start()
    try:
        assert _req(srv, "GET", "/t/42.flac")[0] == 403
        assert _req(srv, "HEAD", "/t/42.flac")[0] == 403
        assert _req(srv, "POST", "/t/42.flac")[0] == 403
    finally:
        srv.stop()


def test_star_turns_the_allowlist_off(store):
    srv = StreamServer(store, bind="127.0.0.1", port=0, allowed_clients=["*"])
    srv.start()
    try:
        assert _req(srv, "GET", "/t/42.flac")[0] == 200
    finally:
        srv.stop()


def test_literal_header_names_on_the_wire(server):
    resp = _raw(server, b"GET /t/42.flac HTTP/1.1\r\nHost: x\r\nRange: bytes=0-3\r\n\r\n")
    head, _, body = resp.partition(b"\r\n\r\n")
    assert head.startswith(b"HTTP/1.0 206")
    lines = head.split(b"\r\n")
    assert b"Content-Length: 4" in lines
    assert b"Accept-Ranges: bytes" in lines
    assert b"Content-Type: audio/flac" in lines
    assert f"Content-Range: bytes 0-3/{SIZE}".encode() in lines
    assert body == DATA[:4]


def test_evicted_file_becomes_404(server, store):
    assert _req(server, "GET", "/t/42.flac")[0] == 200
    store.evict(42)
    assert _req(server, "GET", "/t/42.flac")[0] == 404


def test_start_stop_is_repeatable(store):
    srv = StreamServer(store, bind="127.0.0.1", port=0, allowed_clients=["127.0.0.1"])
    srv.start()
    srv.stop()
    srv.stop()
    srv.port = 0
    srv.start()
    try:
        assert _req(srv, "GET", "/t/42.flac")[0] == 200
    finally:
        srv.stop()


def test_parse_range_unit():
    assert parse_range("bytes=0-0", 10) == (0, 0)
    assert parse_range("bytes=9-", 10) == (9, 9)
    assert parse_range("bytes=-20", 10) == (0, 9)
    assert parse_range("bytes=10-", 10) is None


def test_the_settings_are_the_defaults(monkeypatch, store):
    srv = StreamServer(store)
    assert (srv.bind, srv.port) == (config.STREAM_BIND, config.STREAM_PORT) == ("127.0.0.1", 8878)
    assert "127.0.0.1" in srv.allowed
    assert "192.168.1.30" not in srv.allowed


def test_a_name_is_looked_up_again_when_its_address_moved(monkeypatch):
    where = ["192.168.1.30"]

    def lookup(name, port):
        assert name == "music-host.lan"
        return [(2, 1, 6, "", (where[0], 0))]

    monkeypatch.setattr(streamhttp.socket, "getaddrinfo", lookup)
    allowed = Allowed(["music-host.lan"])
    assert "192.168.1.30" in allowed
    where[0] = "192.168.1.44"
    assert "192.168.1.44" not in allowed  # looked up a moment ago
    monkeypatch.setattr(Allowed, "LOOKUP_EVERY_S", 0.0)
    assert "192.168.1.44" in allowed
    assert "192.168.1.30" not in allowed


def test_not_mounted_on_the_app():
    src = (Path(streamhttp.__file__).parent / "app.py").read_text()
    # The listener is started by player.start_stream, never imported or mounted by the app.
    assert "import streamhttp" not in src
    assert "streamhttp." not in src.replace("streamhttp.py", "")
