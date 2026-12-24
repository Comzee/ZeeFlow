# SPDX-License-Identifier: MIT
"""The app as create_app() builds it: the gate on every write, the login, the sync-handler rule,
health, the cache headers, the logs, the end of the live status stream. No lifespan runs in most of
these (no TIDAL, no host)."""

import asyncio
import json
import logging
import threading

import pytest
from fastapi.testclient import TestClient

from zeeflow_player import app as app_module
from zeeflow_player import config, db, lifecycle, player, routes_player, state
from zeeflow_player.app import api_routes, async_api_routes, create_app
from zeeflow_player.host import HostClient

from .fake_host import FakeHost

BASE = "http://192.168.1.20:8877"
JSON = {"Content-Type": "application/json"}


@pytest.fixture
def app():
    return create_app()


def client(app, **kw):
    return TestClient(app, base_url=BASE, **kw)


class Core:
    def __init__(self, **snapshot):
        self.snapshot = {"active_output": "speakers", "host_fault": None, **snapshot}


# --- the gate ---


def test_every_write_is_refused_across_sites_and_without_json(app):
    c = client(app)
    writes = [
        (path, m)
        for path, r in api_routes(app.routes)
        for m in r.methods or ()
        if m not in ("GET", "HEAD")
    ]
    assert len(writes) > 20
    for path, method in writes:
        path = path.replace("{", "").replace("}", "")
        r = c.request(method, path, headers={**JSON, "Sec-Fetch-Site": "cross-site"})
        assert (r.status_code, r.json()["code"]) == (403, "cross_origin"), path
        r = c.request(method, path, headers={**JSON, "Origin": "https://evil.example"})
        assert (r.status_code, r.json()["code"]) == (403, "cross_origin"), path
        r = c.request(method, path, headers={"Sec-Fetch-Site": "same-origin"})
        assert (r.status_code, r.json()["code"]) == (415, "not_json"), path


def test_a_name_that_points_here_from_the_internet_is_refused(app, monkeypatch):
    """DNS rebinding: a web site's own name resolves to this address."""
    c = client(app)
    assert c.get("/api/version", headers={"Host": "evil.example:8877"}).status_code == 403
    for name in ("192.168.1.20:8877", "localhost:8877", "nas", "music.local", "[::1]:8877"):
        assert c.get("/api/version", headers={"Host": name}).status_code == 200, name
    monkeypatch.setattr(config, "PUBLIC_ORIGIN", "https://music.example.org")
    behind_proxy = client(create_app())
    named = {"Host": "music.example.org"}
    assert behind_proxy.get("/api/version", headers=named).status_code == 200


def test_a_body_over_the_limit_is_refused(app):
    r = client(app).post("/api/ui-state", json={"x": "y" * 70_000})
    assert (r.status_code, r.json()["code"]) == (413, "too_large")


def test_a_body_without_a_length_is_cut_off_at_the_limit(app, monkeypatch):
    saved = []
    monkeypatch.setattr(db, "set_setting", lambda k, v: saved.append(v) or True)
    body = (b"x" * 1000 for _ in range(100))
    r = client(app, raise_server_exceptions=False).post("/api/ui-state", content=body, headers=JSON)
    assert r.status_code >= 400
    assert saved == []


# --- the login ---


@pytest.fixture
def locked(monkeypatch, store):
    monkeypatch.setattr(config, "PLAYER_PASSWORD", "open sesame")
    monkeypatch.setattr("zeeflow_player.login.WRONG_GUESS_S", 0.0)
    return create_app()


def test_with_a_password_only_the_login_and_health_are_open(locked):
    c = client(locked, follow_redirects=False)
    assert c.get("/api/health").status_code == 200
    assert c.get("/api/version").status_code == 200
    assert "Password" in c.get("/login").text
    r = c.get("/")
    assert (r.status_code, r.headers["location"]) == (303, "/login")
    closed = [p for p, r in api_routes(locked.routes) if p.startswith("/api/")]
    for path in {*closed, "/static/core/api.js", "/openapi.json"} - {"/api/health", "/api/version"}:
        r = c.get(path.replace("{", "").replace("}", ""))
        assert (r.status_code, r.json()["code"]) == (401, "login_required"), path


def test_login_and_logout(locked):
    c = client(locked)
    r = c.post("/login", json={"password": "wrong"})
    assert (r.status_code, r.json()["code"]) == (401, "wrong_password")
    r = c.post("/login", json={"password": "open sesame"})
    assert r.status_code == 200
    cookie = r.headers["set-cookie"]
    assert "HttpOnly" in cookie
    assert "SameSite=lax" in cookie
    assert "Secure" not in cookie  # plain HTTP: the browser would drop it
    assert c.get("/static/core/api.js").status_code == 200
    assert c.post("/api/logout", headers=JSON).status_code == 200
    assert c.get("/static/core/api.js").status_code == 401


def test_a_cookie_counts_only_with_this_password_and_before_its_end(locked, monkeypatch):
    c = client(locked)
    c.post("/login", json={"password": "open sesame"})
    cookie = c.cookies["zeeflow_login"]
    end, _, signature = cookie.partition(".")
    for bad in (f"{int(end) + 1}.{signature}", f"{end}.{'0' * 64}", "x", "", f"1.{signature}"):
        c.cookies.clear()
        r = c.get("/static/core/api.js", headers={"Cookie": f"zeeflow_login={bad}"})
        assert r.status_code == 401, bad
    monkeypatch.setattr(config, "PLAYER_PASSWORD", "another")
    c = client(create_app())
    r = c.get("/static/core/api.js", headers={"Cookie": f"zeeflow_login={cookie}"})
    assert r.status_code == 401


def test_a_program_sends_the_password_as_a_bearer(locked):
    c = client(locked)
    for given, status in (("Bearer open sesame", 200), ("Bearer no", 401), ("Basic x", 401)):
        r = c.get("/static/core/api.js", headers={"Authorization": given})
        assert r.status_code == status, given


def test_without_a_password_there_is_no_login(app):
    c = client(app, follow_redirects=False)
    assert c.get("/login").headers["location"] == "/"
    assert c.post("/login", json={"password": ""}).status_code == 401


def test_an_open_player_on_the_network_says_so(monkeypatch, caplog):
    monkeypatch.setattr(config, "UI_BIND", "0.0.0.0")
    create_app()
    assert "PLAYER_PASSWORD" in caplog.text


# --- handlers ---


def test_no_async_api_handler_but_the_live_stream(app):
    assert async_api_routes(app) == []
    asyncs = [p for p, r in api_routes(app.routes) if asyncio.iscoroutinefunction(r.endpoint)]
    assert sorted(asyncs) == ["/api/player/events", "/login"]


def test_the_start_catches_an_async_handler(app):
    @app.get("/api/oops")
    async def oops():
        return {}

    assert async_api_routes(app) == ["/api/oops"]
    with pytest.raises(AssertionError, match="async handlers stall"):
        asyncio.run(app_module.run_app(app).__aenter__())


def test_refusals_carry_a_text_and_a_code(app, monkeypatch):
    def refuse(cmd, timeout=30.0):
        raise player.PlayerError(409, "The kitchen player has control", "session_held")

    monkeypatch.setattr(routes_player, "_run", refuse)
    r = client(app).post("/api/player/pause", headers=JSON)
    assert r.status_code == 409
    assert r.json() == {"detail": "The kitchen player has control", "code": "session_held"}


# --- health and status ---


def test_health_asks_only_the_database(app, monkeypatch):
    def boom(*a, **k):
        raise AssertionError("health reached the host")

    monkeypatch.setattr(HostClient, "_connect", boom)
    monkeypatch.setattr(state, "tidal_session", None)
    monkeypatch.setattr(db.Database, "check", lambda self: None)
    c = client(app)
    assert c.get("/api/health").json() == {"status": "ok"}
    assert c.get("/api/version").json()["version"] != "unknown"

    def down(self):
        raise OSError("connection refused")

    monkeypatch.setattr(db.Database, "check", down)
    assert c.get("/api/health").status_code == 503
    assert c.get("/api/version").status_code == 200


def test_the_status_says_what_works(app, monkeypatch):
    monkeypatch.setattr(player, "core", Core())
    monkeypatch.setattr(state, "tidal_session", None)
    monkeypatch.setattr(state, "tidal_login", False)
    monkeypatch.setattr(state.host, "connected", True)
    ok = {"listener": True, "cache_writable": True, "ffmpeg": True, "ok": True}
    monkeypatch.setattr(player, "stream_health", lambda: ok)
    body = client(app).get("/api/status").json()
    assert body["ok"] is True  # never logged in to TIDAL: local files, no fault
    assert (body["tidal"], body["host"], body["active_output"]) == (False, True, "speakers")
    monkeypatch.setattr(state, "tidal_login", True)
    assert client(app).get("/api/status").json()["ok"] is False


def test_the_status_shows_a_host_fault(app, monkeypatch):
    """A host that answers but does not play is host=false, with the reason."""
    fault = {
        "output": "speakers",
        "reason": "The output is gone",
        "code": "output_lost",
        "until": None,
    }
    monkeypatch.setattr(player, "core", Core(host_fault=fault))
    monkeypatch.setattr(state.host, "connected", True)
    body = client(app).get("/api/status").json()
    assert (body["host"], body["host_fault"], body["ok"]) == (False, "The output is gone", False)


# --- pages, headers, logs ---


def test_pages_and_scripts_are_never_cached(app):
    c = client(app)
    r = c.get("/static/core/api.js")
    assert r.status_code == 200
    assert "no-store" in r.headers["cache-control"]
    r = c.get("/")
    assert "<html" in r.text.lower()
    assert "no-store" in r.headers["cache-control"]
    assert r.headers["x-frame-options"] == "DENY"
    assert "no-store" not in c.get("/static/favicon.svg").headers.get("cache-control", "")


def test_phones_get_the_touch_page(app):
    phone = {"User-Agent": "Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X)"}
    touch = (app_module.STATIC / "mobile.html").read_text(encoding="utf-8")
    c = client(app)
    assert c.get("/", headers=phone).text == touch
    assert c.get("/").text != touch
    assert c.get("/?mobile").text == touch
    assert c.get("/").text == touch  # remembered


def test_a_request_id_is_kept_or_made(app):
    c = client(app)
    r = c.get("/api/version", headers={"X-Request-ID": "abc-1"})
    assert r.headers["x-request-id"] == "abc-1"
    r = c.get("/api/version", headers={"X-Request-ID": "no spaces\tplease"})
    assert len(r.headers["x-request-id"]) == 16


def test_requests_are_logged_without_their_query(app, monkeypatch, caplog):
    monkeypatch.setattr(player, "core", Core())
    with caplog.at_level(logging.INFO, logger="zeeflow_player.web"):
        client(app).get("/api/status?secret=LEAKY")
    assert "GET /api/status 200" in caplog.text
    assert "LEAKY" not in caplog.text


# --- the live stream and the start ---


def test_the_live_stream_ends_when_draining(monkeypatch):
    """SIGTERM sets lifecycle.draining; an open stream returns so the shutdown never waits on it."""
    monkeypatch.setattr(player, "ui_state", {})
    monkeypatch.setattr(player, "core", type("C", (), {"snapshot": {}})())
    monkeypatch.setattr(player, "build_status", lambda ui, snap: {"state": "idle"})
    monkeypatch.setattr(routes_player, "SSE_POLL_SECONDS", 0.01)
    lifecycle.draining.clear()

    async def consume():
        resp = await routes_player.player_events()
        chunks = []
        async for chunk in resp.body_iterator:
            chunks.append(chunk)
            lifecycle.draining.set()
        return chunks

    try:
        chunks = asyncio.run(asyncio.wait_for(consume(), 2))
    finally:
        lifecycle.draining.clear()
    assert len(chunks) == 1
    payload = json.loads(str(chunks[0]).removeprefix("data: ").strip())
    assert payload["state"] == "idle"


def test_the_start_never_waits_on_tidal(app, store, monkeypatch):
    release, started = threading.Event(), threading.Event()

    def stalled_tidal():
        started.set()
        release.wait(5)

    store.save_tidal_session("Bearer", "a", "r", None, True)
    monkeypatch.setattr(app_module, "load_session", stalled_tidal)
    monkeypatch.setattr(app_module, "TIDAL_RETRY_INITIAL", 0)
    monkeypatch.setattr(player, "start_stream", lambda: False)
    monkeypatch.setattr(player, "start", lambda **kw: None)
    monkeypatch.setattr(lifecycle, "watch_signals", lambda: None)

    async def enter_and_leave():
        async with app_module.run_app(app):
            assert await asyncio.to_thread(started.wait, 2)  # it runs, in its own thread
            assert state.tidal_session is None

    try:
        asyncio.run(asyncio.wait_for(enter_and_leave(), 3))
    finally:
        release.set()
        lifecycle.draining.clear()


def test_the_api_plays_a_local_file_on_the_host(app, store, monkeypatch, tmp_path):
    """The whole way: a restored queue, Play, the host's events, the next track, the volume."""
    host = FakeHost()
    remote = HostClient(host.url, on_session=lambda sid: db.set_setting("host_session", sid or ""))
    monkeypatch.setattr(state, "host", remote)
    monkeypatch.setattr(player, "core", player.core)
    monkeypatch.setattr(player, "downloads", player.downloads)
    monkeypatch.setattr(player, "ui_state", {})
    monkeypatch.setattr(config, "STREAM_PORT", 0)
    monkeypatch.setattr(config, "STREAM_CACHE_DIR", str(tmp_path / "cache"))
    monkeypatch.setattr(config, "MUSIC_ROOT", str(tmp_path / "music"))
    monkeypatch.setattr(lifecycle, "watch_signals", lambda: None)
    monkeypatch.setattr(
        player.DownloadManager, "ensure", lambda self, meta: self.ready.add(meta["id"]), False
    )
    monkeypatch.setattr(player.DownloadManager, "ready", set(), raising=False)
    monkeypatch.setattr(player.DownloadManager, "is_downloaded", lambda self, i: i in self.ready)
    songs = [{"id": i, "name": f"Song {i}", "duration": 200, "source": "tidal"} for i in (1, 2)]
    store.save_queue(songs)

    def until(check):
        for _ in range(200):
            status = c.get("/api/player/status").json()
            if check(status):
                return status
            threading.Event().wait(0.02)
        raise AssertionError(status)

    try:
        with client(app) as c:
            until(lambda s: s.get("volume") == -16.0)
            assert c.post("/api/player/play", json={}).status_code == 200
            until(lambda s: host.state == "loading")
            host.starts()
            until(lambda s: s["state"] == "2" and len(host.items) == 2)
            assert db.get_setting("host_session") == remote.session_id
            host.ends()
            status = until(lambda s: s["track_index"] == 1)
            assert status["current_track"]["name"] == "Song 2"
            assert len(host.loaded) == 1  # gapless: one load for both

            r = c.post("/api/player/volume", json={"value": -10, "from_value": -20})
            assert (r.status_code, r.json()["code"]) == (409, "level_moved")
            r = c.post("/api/player/volume", json={"value": -2, "from_value": -16})
            assert r.json()["code"] == "step_too_large"
            assert c.post("/api/player/volume", json={"value": -40}).status_code == 200
            assert host.outputs["speakers"]["level"] == -40

            outputs = c.get("/api/output").json()["outputs"]
            assert [o["name"] for o in outputs] == ["speakers", "headphones"]
            assert [o["preload"] for o in outputs] == [False, False]
            dsp = c.get("/api/host/dsp?output=speakers").json()
            assert dsp == host.dsp("speakers")  # every field and the order, as the host sent it
            assert c.get("/api/host/dsp?output=garage").status_code == 404
            body = {"output": "speakers", "choose": {"shaper": "shaped"}}
            assert c.post("/api/host/dsp", json=body).status_code == 200
            assert until(lambda s: s["dsp"]["chosen"] == {"shaper": "shaped"})
            host.somebody_takes_over()
            until(lambda s: s["host_session"] == "other")
            r = c.post("/api/player/pause", json={})
            assert (r.status_code, r.json()["code"]) == (409, "session_held")
            assert c.post("/api/host/session", json={"takeover": True}).status_code == 200
            assert c.post("/api/player/pause", json={}).status_code == 200
            assert host.state == "paused"
    finally:
        host.close()
        for t in threading.enumerate():  # the player's loops end with the app
            if t.name in ("host-watch", "status", "prefetch"):
                t.join(10)
                assert not t.is_alive(), t.name
        lifecycle.draining.clear()
