# SPDX-License-Identifier: MIT
"""Pure-logic tests for the YouTube resolver (no network)."""

import time

import pytest
from fastapi import HTTPException
from yt_dlp.utils import DownloadError

from zeeflow_player import routes_youtube as ry

W = "https://www.youtube.com/watch?v=bhxhNIQBKJI&list=RDbhxhNIQBKJI"


@pytest.mark.parametrize(
    ("url", "expected"),
    [
        ("https://youtube.com/playlist?list=RDbhxhNIQBKJI&playnext=1&si=HBPzhY6_kLmmbXFa", W),
        ("https://www.youtube.com/watch?v=bhxhNIQBKJI&list=RDbhxhNIQBKJI&start_radio=1", W),
        (
            "https://www.youtube.com/watch?v=ZhGl8McrOHo&list=RDbhxhNIQBKJI",
            "https://www.youtube.com/watch?v=ZhGl8McrOHo&list=RDbhxhNIQBKJI",
        ),
        ("https://youtu.be/bhxhNIQBKJI?list=RDbhxhNIQBKJI", W),
        (
            "https://music.youtube.com/playlist?list=RDAMVMbhxhNIQBKJI",
            "https://www.youtube.com/watch?v=bhxhNIQBKJI&list=RDAMVMbhxhNIQBKJI",
        ),
        (
            "https://www.youtube.com/playlist?list=RDMM",
            "https://www.youtube.com/playlist?list=RDMM",
        ),
        (
            "https://www.youtube.com/playlist?list=RDCLAK5uy_abc",
            "https://www.youtube.com/playlist?list=RDCLAK5uy_abc",
        ),
        (
            "https://www.youtube.com/watch?v=X&list=PLabc",
            "https://www.youtube.com/playlist?list=PLabc",
        ),
        (
            "https://www.youtube.com/watch?v=bhxhNIQBKJI",
            "https://www.youtube.com/watch?v=bhxhNIQBKJI",
        ),
        ("https://youtu.be/bhxhNIQBKJI?si=abc", "https://youtu.be/bhxhNIQBKJI?si=abc"),
        ("https://example.com/watch?v=a&list=RDabc", "https://example.com/watch?v=a&list=RDabc"),
    ],
)
def test_normalize_url(url, expected):
    assert ry._normalize_url(url) == expected


class _Fake:
    instances = []
    info = {}

    def __init__(self, opts):
        self.opts = opts
        self.url = None
        _Fake.instances.append(self)

    def __enter__(self):
        return self

    def __exit__(self, *a):
        return False

    def extract_info(self, url, download=False):
        self.url = url
        return _Fake.info


@pytest.fixture
def fake(monkeypatch):
    _Fake.instances = []
    _Fake.info = {"_type": "playlist", "title": "T", "entries": [{"id": "a", "title": "A - B"}]}
    monkeypatch.setattr(ry.yt_dlp, "YoutubeDL", _Fake)
    return _Fake


def test_extract_mix_is_capped(fake):
    out = ry._extract_youtube("https://youtube.com/playlist?list=RDbhxhNIQBKJI&playnext=1")
    f = fake.instances[0]
    assert f.opts["playlistend"] == ry.MIX_MAX_ENTRIES + 1
    assert f.opts["extract_flat"] == "in_playlist"
    assert f.url == W
    assert out["type"] == "playlist"


def test_extract_normal_playlist_capped_at_200(fake):
    ry._extract_youtube("https://www.youtube.com/watch?v=X&list=PLabc")
    f = fake.instances[0]
    assert f.opts["playlistend"] == ry.MAX_ENTRIES + 1
    assert f.url == "https://www.youtube.com/playlist?list=PLabc"


def test_extract_single_video(fake):
    fake.info = {"id": "v1", "title": "Solo"}
    out = ry._extract_youtube("https://www.youtube.com/watch?v=v1")
    assert out["type"] == "video"
    assert out["entries"] == [{"title": "Solo", "id": "v1"}]


def test_extract_skips_deleted_and_none(fake):
    fake.info = {
        "_type": "playlist",
        "title": "T",
        "entries": [{"id": "a", "title": "[Deleted video]"}, None, {"id": "b", "title": "Good"}],
    }
    out = ry._extract_youtube("https://www.youtube.com/playlist?list=PLabc")
    assert out["entries"] == [{"title": "Good", "id": "b"}]


# --- URL allowlist (SSRF) -------------------------------------------------


@pytest.mark.parametrize(
    "url",
    [
        "http://192.168.1.20:8877/api/health",
        "https://youtube.com.evil.tld/watch?v=a",
        "https://evil.tld/youtube.com/watch?v=a",
        "https://youtube.com@evil.tld/watch?v=a",
        "ytsearch:rick astley",
        "ftp://youtube.com/watch?v=a",
        "file:///etc/passwd",
        "https://www.youtube.com:8877/watch?v=a",
        "192.168.1.20:8877/api/health",
        "",
        "   ",
        "https://www.youtube.com/watch?v=" + "a" * 3000,
    ],
)
def test_non_youtube_rejected_before_ytdlp(fake, url):
    with pytest.raises(HTTPException) as ei:
        ry._extract_youtube(url)
    assert ei.value.status_code == 400
    assert fake.instances == []


@pytest.mark.parametrize(
    "url",
    [
        "https://youtube.com/watch?v=a",
        "https://www.youtube.com/watch?v=a",
        "https://m.youtube.com/watch?v=a",
        "https://music.youtube.com/watch?v=a",
        "http://youtu.be/a",
        "youtube.com/watch?v=a",
        "  https://youtu.be/a  ",
    ],
)
def test_youtube_hosts_accepted(fake, url):
    fake.info = {"id": "a", "title": "Solo"}
    assert ry._extract_youtube(url)["type"] == "video"


def test_ytdlp_options_lock_down_extractors(fake):
    ry._extract_youtube("https://www.youtube.com/watch?v=a")
    o = fake.instances[0].opts
    assert o["allowed_extractors"] == ["youtube.*"]
    assert o["socket_timeout"] == ry.YTDLP_SOCKET_TIMEOUT_S


# --- caps -------------------------------------------------------------------


def _entries(n):
    return [{"id": f"i{k}", "title": f"A - T{k}"} for k in range(n)]


def test_cap_flag_mix(fake):
    fake.info = {"_type": "playlist", "title": "Mix", "entries": _entries(ry.MIX_MAX_ENTRIES + 1)}
    out = ry._extract_youtube(W)
    assert out["capped"] is True
    assert len(out["entries"]) == ry.MIX_MAX_ENTRIES


def test_cap_flag_playlist_over_200(fake):
    fake.info = {"_type": "playlist", "title": "P", "entries": _entries(ry.MAX_ENTRIES + 1)}
    out = ry._extract_youtube("https://www.youtube.com/playlist?list=PLabc")
    assert out["capped"] is True
    assert len(out["entries"]) == ry.MAX_ENTRIES


def test_not_capped_at_exact_cap(fake):
    fake.info = {"_type": "playlist", "title": "P", "entries": _entries(ry.MAX_ENTRIES)}
    out = ry._extract_youtube("https://www.youtube.com/playlist?list=PLabc")
    assert out["capped"] is False
    assert len(out["entries"]) == ry.MAX_ENTRIES


# --- robust extraction / error mapping --------------------------------------


def test_unresolved_stub_is_404(fake):
    fake.info = {"_type": "url", "url": "https://www.youtube.com/watch?v=x", "id": "x"}
    with pytest.raises(HTTPException) as ei:
        ry._extract_youtube("https://youtu.be/x")
    assert ei.value.status_code == 404


@pytest.mark.parametrize("title", ["", "youtube video #abcDEF12345"])
def test_unavailable_video_placeholder_is_404(fake, title):
    fake.info = {"id": "abcDEF12345", "title": title}
    with pytest.raises(HTTPException) as ei:
        ry._extract_youtube("https://www.youtube.com/watch?v=abcDEF12345")
    assert ei.value.status_code == 404


def test_extract_options_ignore_no_formats(fake):
    ry._extract_youtube("https://www.youtube.com/watch?v=a")
    assert fake.instances[0].opts["ignore_no_formats_error"] is True


_EXTRACTOR_CLASS = {
    "ERROR: [youtube] abc: Sign in to confirm you're not a bot",
    "ERROR: [youtube] abc: Unable to extract initial data; please report this issue",
}


@pytest.mark.parametrize(
    ("msg", "status"),
    [
        ("ERROR: [youtube:tab] RDx: YouTube said: This playlist type is unviewable.", 404),
        ("ERROR: [youtube] abc: Private video. Sign in if you've been granted access", 404),
        ("ERROR: [youtube] abc: Video unavailable", 404),
        ("ERROR: [youtube:tab] PLx: The playlist does not exist.", 404),
        ("ERROR: [generic] Unsupported URL: http://x", 400),
        ("ERROR: No suitable extractor found for URL", 400),
        ("ERROR: [youtube] abc: Unable to download webpage: timed out", 502),
        ("ERROR: [youtube] abc: Sign in to confirm you're not a bot", 502),
        (
            "ERROR: [youtube] abc: Unable to download webpage: HTTP Error 503: Service Unavailable",
            502,
        ),
        ("ERROR: [youtube:tab] PLx: HTTP Error 503: Service Unavailable", 502),
        (
            "ERROR: [youtube] abc: Unable to download webpage: HTTP Error 429: Too Many Requests",
            502,
        ),
        ("ERROR: [youtube:tab] PLx: Unable to download API page: HTTP Error 404: Not Found", 404),
        (
            "ERROR: [youtube] abc: <urlopen error [Errno -3] Temporary failure in name resolution>",
            502,
        ),
        ("ERROR: [youtube] abc: Unable to download webpage: The read operation timed out", 502),
        ("ERROR: [youtube] abc: Unable to extract initial data; please report this issue", 502),
    ],
)
def test_error_mapping(monkeypatch, msg, status):
    class Boom(_Fake):
        def extract_info(self, url, download=False):
            raise DownloadError(msg)

    monkeypatch.setattr(ry.yt_dlp, "YoutubeDL", Boom)
    with pytest.raises(HTTPException) as ei:
        ry._extract_youtube("https://www.youtube.com/watch?v=abc")
    assert ei.value.status_code == status
    assert "ERROR" not in str(ei.value.detail)
    # only an extractor-class failure points at yt-dlp
    assert ("yt-dlp" in str(ei.value.detail)) == (msg in _EXTRACTOR_CLASS)


def test_extractor_failure_logs_error_with_version(monkeypatch, caplog):
    class Boom(_Fake):
        def extract_info(self, url, download=False):
            raise DownloadError("ERROR: [youtube] abc: Unable to extract initial data")

    monkeypatch.setattr(ry.yt_dlp, "YoutubeDL", Boom)
    with caplog.at_level("WARNING", logger=ry.log.name), pytest.raises(HTTPException) as ei:
        ry._extract_youtube("https://www.youtube.com/watch?v=abc")
    assert "--upgrade-package yt-dlp" in ei.value.detail
    errs = [r for r in caplog.records if r.levelname == "ERROR"]
    assert len(errs) == 1
    assert ry.yt_dlp.version.__version__ in errs[0].getMessage()


@pytest.mark.parametrize(
    "msg",
    [
        "ERROR: [youtube] abc: Unable to download webpage: timed out",
        "ERROR: [youtube] abc: Unable to download webpage: HTTP Error 503: Service Unavailable",
        "ERROR: [youtube] abc: Video unavailable",
        "ERROR: [youtube] abc: <urlopen error [Errno -3] Temporary failure in name resolution>",
    ],
)
def test_non_extractor_failures_do_not_log_error(monkeypatch, caplog, msg):
    class Boom(_Fake):
        def extract_info(self, url, download=False):
            raise DownloadError(msg)

    monkeypatch.setattr(ry.yt_dlp, "YoutubeDL", Boom)
    with caplog.at_level("WARNING", logger=ry.log.name), pytest.raises(HTTPException) as ei:
        ry._extract_youtube("https://www.youtube.com/watch?v=abc")
    assert "yt-dlp" not in str(ei.value.detail)
    assert not [r for r in caplog.records if r.levelname == "ERROR"]


def test_unexpected_crash_is_502(monkeypatch):
    class Boom(_Fake):
        def extract_info(self, url, download=False):
            raise RuntimeError("boom")

    monkeypatch.setattr(ry.yt_dlp, "YoutubeDL", Boom)
    with pytest.raises(HTTPException) as ei:
        ry._extract_youtube("https://www.youtube.com/watch?v=abc")
    assert ei.value.status_code == 502


# --- resolve + alternatives -------------------------------------------------


def _track(n):
    return {"id": n, "title": f"T{n}"}


@pytest.fixture
def tidal(monkeypatch):
    calls = []

    def fake_search(query, limit=5):
        calls.append((query, limit))
        return [_track(k) for k in range(limit)]

    monkeypatch.setattr(ry.service, "search_track_matches", fake_search)
    return calls


def test_resolve_best_match_only(fake, tidal):
    fake.info = {"_type": "playlist", "title": "P", "entries": _entries(3)}
    out = ry.youtube_resolve(
        ry.YouTubeResolveRequest(url="https://www.youtube.com/playlist?list=PLabc")
    )
    assert out["type"] == "playlist"
    assert out["capped"] is False
    assert out["partial"] is False
    assert len(out["tracks"]) == 3
    assert [t["youtube_id"] for t in out["tracks"]] == ["i0", "i1", "i2"]
    assert all(len(t["matches"]) == 1 for t in out["tracks"])
    assert all(limit == 1 for _, limit in tidal)


def test_resolve_omits_unmatched(fake, monkeypatch):
    fake.info = {"_type": "playlist", "title": "P", "entries": _entries(2)}
    monkeypatch.setattr(
        ry.service, "search_track_matches", lambda q, limit=5: [_track(1)] if "T0" in q else []
    )
    out = ry.youtube_resolve(
        ry.YouTubeResolveRequest(url="https://www.youtube.com/playlist?list=PLabc")
    )
    assert [t["youtube_id"] for t in out["tracks"]] == ["i0"]
    assert out["partial"] is False


def test_resolve_empty_playlist(fake, tidal):
    fake.info = {"_type": "playlist", "title": "P", "entries": []}
    out = ry.youtube_resolve(
        ry.YouTubeResolveRequest(url="https://www.youtube.com/playlist?list=PLabc")
    )
    assert out == {
        "type": "playlist",
        "title": "P",
        "tracks": [],
        "capped": False,
        "partial": False,
    }


def test_resolve_reports_capped(fake, tidal, monkeypatch):
    monkeypatch.setattr(ry, "MIX_MAX_ENTRIES", 2)
    fake.info = {"_type": "playlist", "title": "Mix", "entries": _entries(3)}
    out = ry.youtube_resolve(ry.YouTubeResolveRequest(url=W))
    assert out["capped"] is True
    assert len(out["tracks"]) == 2


def test_resolve_rejects_lan_url(fake, tidal):
    with pytest.raises(HTTPException) as ei:
        ry.youtube_resolve(ry.YouTubeResolveRequest(url="http://192.168.1.20:8877/api/health"))
    assert ei.value.status_code == 400
    assert fake.instances == []
    assert tidal == []


def test_resolve_budget_expiry_is_partial(fake, monkeypatch):
    fake.info = {"_type": "playlist", "title": "P", "entries": _entries(20)}
    monkeypatch.setattr(ry, "RESOLVE_BUDGET_S", 0.3)
    started = []

    def slow(query, limit=5):
        started.append(query)
        time.sleep(0.2)
        return [_track(1)]

    monkeypatch.setattr(ry.service, "search_track_matches", slow)
    t0 = time.monotonic()
    out = ry.youtube_resolve(
        ry.YouTubeResolveRequest(url="https://www.youtube.com/playlist?list=PLabc")
    )
    assert time.monotonic() - t0 < 1.0
    assert out["partial"] is True
    assert 0 < len(out["tracks"]) < 20
    time.sleep(0.5)
    # queued searches were cancelled: far fewer than 20 ever started
    assert len(started) < 20


def test_alternatives_returns_five(tidal):
    out = ry.youtube_alternatives(title="Artist - Song (Official Video)")
    assert len(out["matches"]) == 5
    assert tidal[0][1] == 5
    assert "Official" not in tidal[0][0]


def test_alternatives_blank_title_400(tidal):
    with pytest.raises(HTTPException) as ei:
        ry.youtube_alternatives(title="   ")
    assert ei.value.status_code == 400
    assert tidal == []


def test_alternatives_propagates_tidal_error(monkeypatch):
    from zeeflow_player.tidal.errors import TidalError

    def boom(q, limit=5):
        raise TidalError("down")

    monkeypatch.setattr(ry.service, "search_track_matches", boom)
    with pytest.raises(TidalError):
        ry.youtube_alternatives(title="A - B")


def test_routes_are_sync_handlers():
    import inspect

    assert not inspect.iscoroutinefunction(ry.youtube_resolve)
    assert not inspect.iscoroutinefunction(ry.youtube_alternatives)


def test_cap_counts_missing_positions(fake):
    # position 1 is a missing (None) entry: it still occupies a slot, so the
    # list of cap+1 positions is capped and the last position is not included
    n = ry.MAX_ENTRIES + 1
    fake.info = {"_type": "playlist", "title": "P", "entries": [None, *_entries(n)[1:]]}
    out = ry._extract_youtube("https://www.youtube.com/playlist?list=PLabc")
    assert out["capped"] is True
    assert len(out["entries"]) == ry.MAX_ENTRIES - 1
    assert out["entries"][-1]["id"] == f"i{ry.MAX_ENTRIES - 1}"


def test_genuine_title_starting_like_placeholder_is_kept(fake):
    fake.info = {
        "id": "abcDEF12345",
        "extractor": "youtube",
        "title": "YouTube Video #1 - My First Song",
    }
    out = ry._extract_youtube("https://www.youtube.com/watch?v=abcDEF12345")
    assert out["title"] == "YouTube Video #1 - My First Song"


def test_placeholder_for_other_id_is_a_real_title(fake):
    fake.info = {"id": "abcDEF12345", "title": "youtube video #zzz"}
    assert ry._extract_youtube("https://www.youtube.com/watch?v=abcDEF12345")["type"] == "video"


def test_resolve_extraction_past_deadline_searches_nothing(fake, tidal, monkeypatch):
    fake.info = {"_type": "playlist", "title": "P", "entries": _entries(5)}
    monkeypatch.setattr(ry, "RESOLVE_BUDGET_S", -1)  # budget already spent when extraction returns
    out = ry.youtube_resolve(
        ry.YouTubeResolveRequest(url="https://www.youtube.com/playlist?list=PLabc")
    )
    assert out["partial"] is True
    assert out["tracks"] == []
    assert tidal == []
