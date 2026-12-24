# SPDX-License-Identifier: MIT
"""Gateway policy tests: 429 retry/backoff, 401 refresh, error
mapping, the shared concurrency cap, and manifest resolution (the Phase-3
FETCH input). No network — requests.get and the session are faked."""

import base64
import json
import threading
import time
from types import SimpleNamespace

import pytest
from tidalapi.exceptions import ObjectNotFound, TooManyRequests

from zeeflow_player import state
from zeeflow_player.tidal import gateway
from zeeflow_player.tidal.errors import AuthRequired, NotFound, RateLimited, Upstream


class FakeResp:
    def __init__(self, status=200, json_data=None, headers=None, text=""):
        self.status_code = status
        self._json = json_data if json_data is not None else {}
        self.headers = headers or {}
        self.text = text

    def json(self):
        return self._json


@pytest.fixture
def fake_session(monkeypatch):
    sess = SimpleNamespace(
        access_token="tok-A",
        refresh_token="rtok",
        country_code="US",
        token_refresh=lambda rt: True,
    )
    monkeypatch.setattr(state, "tidal_session", sess)
    # never touch the Tidal session row from tests
    monkeypatch.setattr(gateway.auth_tidal, "save_session", lambda s: None)
    monkeypatch.setattr(gateway, "_sleep", lambda s: None)
    return sess


# --- call() (tidalapi path) ---


def test_call_maps_object_not_found(fake_session):
    def boom():
        raise ObjectNotFound("gone")

    with pytest.raises(NotFound):
        gateway.call(boom)


def test_call_retries_429_then_succeeds(fake_session):
    calls = {"n": 0}

    def flaky():
        calls["n"] += 1
        if calls["n"] < 3:
            raise TooManyRequests("slow down", retry_after=1)
        return "ok"

    assert gateway.call(flaky) == "ok"
    assert calls["n"] == 3


def test_call_gives_up_as_rate_limited(fake_session):
    def always():
        raise TooManyRequests("slow down", retry_after=1)

    with pytest.raises(RateLimited):
        gateway.call(always)


def test_call_huge_retry_after_fails_fast(fake_session, monkeypatch):
    slept = []
    monkeypatch.setattr(gateway, "_sleep", slept.append)

    def always():
        raise TooManyRequests("slow down", retry_after=3600)

    with pytest.raises(RateLimited) as e:
        gateway.call(always)
    assert slept == []  # never parks the thread for an hour
    assert e.value.retry_after == 3600


def test_call_concurrency_capped(fake_session):
    active, peak = [0], [0]
    lock = threading.Lock()

    def slow():
        with lock:
            active[0] += 1
            peak[0] = max(peak[0], active[0])
        time.sleep(0.03)
        with lock:
            active[0] -= 1

    threads = [threading.Thread(target=gateway.call, args=(slow,)) for _ in range(8)]
    for t in threads:
        t.start()
    for t in threads:
        t.join()
    assert peak[0] <= gateway.MAX_CONCURRENT


# --- raw HTTP path ---


def test_v1_get_injects_auth_and_country(fake_session, monkeypatch):
    seen = {}

    def fake_get(url, params=None, headers=None, timeout=None):
        seen.update(url=url, params=params, headers=headers)
        return FakeResp(json_data={"items": []})

    monkeypatch.setattr(gateway.requests, "get", fake_get)
    assert gateway.v1_get("genres/rock/albums") == {"items": []}
    assert seen["url"] == gateway.V1_BASE + "genres/rock/albums"
    assert seen["params"]["countryCode"] == "US"
    assert seen["headers"]["Authorization"] == "Bearer tok-A"


def test_v2_get_sends_client_version_gate(fake_session, monkeypatch):
    seen = {}

    def fake_get(url, params=None, headers=None, timeout=None):
        seen.update(headers=headers)
        return FakeResp(json_data={})

    monkeypatch.setattr(gateway.requests, "get", fake_get)
    gateway.v2_get("search", params={"query": "x"})
    assert seen["headers"]["x-tidal-client-version"] == gateway.TIDAL_CLIENT_VERSION


def test_http_429_honors_retry_after_then_succeeds(fake_session, monkeypatch):
    calls = {"n": 0}
    slept = []
    monkeypatch.setattr(gateway, "_sleep", slept.append)

    def fake_get(url, params=None, headers=None, timeout=None):
        calls["n"] += 1
        if calls["n"] == 1:
            return FakeResp(429, headers={"Retry-After": "2"})
        return FakeResp(json_data={"ok": 1})

    monkeypatch.setattr(gateway.requests, "get", fake_get)
    assert gateway.v1_get("tracks/1") == {"ok": 1}
    assert slept == [2.0]


def test_http_401_refreshes_token_once(fake_session, monkeypatch):
    refreshes = []

    def do_refresh(rt):
        refreshes.append(rt)
        fake_session.access_token = "tok-B"
        return True

    fake_session.token_refresh = do_refresh
    tokens_seen = []

    def fake_get(url, params=None, headers=None, timeout=None):
        tokens_seen.append(headers["Authorization"])
        if headers["Authorization"] == "Bearer tok-A":
            return FakeResp(401)
        return FakeResp(json_data={"ok": 1})

    monkeypatch.setattr(gateway.requests, "get", fake_get)
    assert gateway.v1_get("tracks/1") == {"ok": 1}
    assert refreshes == ["rtok"]
    assert tokens_seen == ["Bearer tok-A", "Bearer tok-B"]


def test_http_404_maps_to_not_found(fake_session, monkeypatch):
    monkeypatch.setattr(gateway.requests, "get", lambda *a, **k: FakeResp(404))
    with pytest.raises(NotFound):
        gateway.v1_get("tracks/999")


def test_http_500_maps_to_upstream(fake_session, monkeypatch):
    monkeypatch.setattr(gateway.requests, "get", lambda *a, **k: FakeResp(500, text="boom"))
    with pytest.raises(Upstream):
        gateway.v1_get("tracks/1")


def test_no_session_raises_auth_required(monkeypatch):
    monkeypatch.setattr(state, "tidal_session", None)
    with pytest.raises(AuthRequired):
        gateway.session()
    with pytest.raises(AuthRequired):
        gateway.v1_get("tracks/1")


# --- Manifest resolution (Phase-3 FETCH input) ---

BTS_MANIFEST = {
    "mimeType": "audio/mp4",
    "codecs": "mp4a.40.2",
    "encryptionType": "NONE",
    "urls": ["https://cdn.tidal.example/track.mp4?token=abc"],
}

MPD = """<?xml version="1.0" encoding="utf-8"?>
<MPD xmlns="urn:mpeg:dash:schema:mpd:2011" type="static">
  <Period>
    <AdaptationSet contentType="audio">
      <Representation id="0" codecs="flac" audioSamplingRate="96000">
        <SegmentTemplate initialization="https://cdn.example/init.mp4?a=1&amp;b=2"
                         media="https://cdn.example/$Number$.mp4?a=1&amp;b=2"
                         startNumber="1" timescale="96000">
          <SegmentTimeline>
            <S d="380928" r="2"/>
            <S d="79794"/>
          </SegmentTimeline>
        </SegmentTemplate>
      </Representation>
    </AdaptationSet>
  </Period>
</MPD>"""


def _pbi(manifest_bytes: bytes, mime: str, **extra):
    resp = {
        "trackId": 1,
        "audioQuality": "HI_RES_LOSSLESS",
        "manifestMimeType": mime,
        "manifest": base64.b64encode(manifest_bytes).decode(),
    }
    resp.update(extra)
    return resp


def test_resolve_stream_bts(fake_session, monkeypatch):
    monkeypatch.setattr(
        gateway,
        "playback_info",
        lambda tid, q: _pbi(
            json.dumps(BTS_MANIFEST).encode(),
            "application/vnd.tidal.bts",
            audioQuality="HIGH",
            trackReplayGain=-5.5,
        ),
    )
    src = gateway.resolve_stream(1, "lossless")
    assert src.kind == "bts"
    assert src.codec == "mp4a.40.2"
    assert src.urls == BTS_MANIFEST["urls"]
    assert src.quality == "HIGH"
    assert src.replay_gain == -5.5
    assert src.bit_depth is None  # absent on BTS/AAC responses
    assert src.init_url is None
    assert src.seg_count is None


def test_resolve_stream_dash(fake_session, monkeypatch):
    monkeypatch.setattr(
        gateway,
        "playback_info",
        lambda tid, q: _pbi(MPD.encode(), "application/dash+xml", bitDepth=24, sampleRate=96000),
    )
    src = gateway.resolve_stream(1, "hi_res")
    assert src.kind == "dash"
    assert src.codec == "flac"
    # SegmentTimeline: (r=2 -> 3 segments) + 1 = 4 media segments, init first
    assert len(src.urls) == 5
    assert src.urls[0] == "https://cdn.example/init.mp4?a=1&b=2"  # &amp; decoded
    assert src.urls[1] == "https://cdn.example/1.mp4?a=1&b=2"
    assert src.urls[4] == "https://cdn.example/4.mp4?a=1&b=2"
    assert (src.bit_depth, src.sample_rate) == (24, 96000)
    # the compact template form (the stream store itself uses the expanded urls)
    assert src.init_url == "https://cdn.example/init.mp4?a=1&b=2"
    assert src.media_template == "https://cdn.example/$Number$.mp4?a=1&b=2"
    assert (src.start_number, src.seg_count) == (1, 4)


def test_resolve_stream_rejects_encrypted(fake_session, monkeypatch):
    enc = dict(BTS_MANIFEST, encryptionType="AES")
    monkeypatch.setattr(
        gateway,
        "playback_info",
        lambda tid, q: _pbi(json.dumps(enc).encode(), "application/vnd.tidal.bts"),
    )
    with pytest.raises(Upstream):
        gateway.resolve_stream(1)


def test_resolve_stream_quality_mapping(fake_session, monkeypatch):
    asked = []

    def spy(tid, q):
        asked.append(q)
        return _pbi(json.dumps(BTS_MANIFEST).encode(), "application/vnd.tidal.bts")

    monkeypatch.setattr(gateway, "playback_info", spy)
    gateway.resolve_stream(1, "hi_res")
    gateway.resolve_stream(1, "lossless")
    gateway.resolve_stream(1, "HI_RES_LOSSLESS")  # API strings pass through
    assert asked == ["HI_RES_LOSSLESS", "LOSSLESS", "HI_RES_LOSSLESS"]
