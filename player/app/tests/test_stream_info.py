# SPDX-License-Identifier: MIT
"""stream_info playback-session hygiene: a playbackinfo request registers a
playback session with Tidal and kicks the account's other devices off, so it
may only happen while actually playing — paused/idle callers get
cache-or-nothing, results cache forever per (track, quality), and the
DownloadManager's resolve records the answer so playback needs no extra call.
(The "Android Automotive is playing" phone-kick bug.)"""

from types import SimpleNamespace

import pytest

from zeeflow_player import player, state
from zeeflow_player.player import DownloadManager
from zeeflow_player.streamstore import StreamStore
from zeeflow_player.tidal import gateway, service
from zeeflow_player.tidal.errors import AuthRequired
from zeeflow_player.tidal.gateway import StreamSource


def _flac_head(rate, bps):
    packed = (rate << 44) | (1 << 41) | ((bps - 1) << 36) | 1000
    block = b"\x10\x00\x10\x00" + b"\x00" * 6 + packed.to_bytes(8, "big") + b"\x00" * 16
    return b"fLaC\x80\x00\x00\x22" + block + b"frames"


@pytest.fixture(autouse=True)
def clean_cache(monkeypatch):
    monkeypatch.setattr(state, "_api_cache", {})
    monkeypatch.setattr(state, "_api_cache_ts", {})


@pytest.fixture
def fetch_counter(monkeypatch):
    """Fake gateway quality + playbackinfo; counts real fetch attempts."""
    calls = []
    monkeypatch.setattr(gateway, "current_quality", lambda: "hi_res")
    monkeypatch.setattr(
        gateway,
        "playback_info",
        lambda tid, q: calls.append((tid, q)) or {"bitDepth": 24, "sampleRate": 96000},
    )
    return calls


def test_no_fetch_when_not_playing(fetch_counter):
    assert service.stream_info(7, allow_fetch=False) == {"bit_depth": None, "sample_rate": None}
    assert fetch_counter == []


def test_fetch_once_then_cached_forever(fetch_counter):
    first = service.stream_info(7)
    assert first == {"bit_depth": 24, "sample_rate": 96000}
    assert service.stream_info(7) == first
    assert service.stream_info(7, allow_fetch=False) == first
    assert len(fetch_counter) == 1


def test_quality_change_lands_on_fresh_key(fetch_counter, monkeypatch):
    service.stream_info(7)
    monkeypatch.setattr(gateway, "current_quality", lambda: "lossless")
    service.stream_info(7)
    assert [q for _, q in fetch_counter] == ["HI_RES_LOSSLESS", "LOSSLESS"]


def test_failure_cached_briefly_and_never_raises(monkeypatch):
    monkeypatch.setattr(gateway, "current_quality", lambda: "hi_res")
    calls = []

    def boom(tid, q):
        calls.append(tid)
        raise RuntimeError("upstream sad")

    monkeypatch.setattr(gateway, "playback_info", boom)
    nones = {"bit_depth": None, "sample_rate": None}
    assert service.stream_info(7) == nones
    assert service.stream_info(7) == nones  # within FAIL_TTL: no re-fetch
    assert len(calls) == 1


def test_record_then_lookup_needs_no_fetch(fetch_counter):
    service.record_stream_info(7, "hi_res", 24, 96000)
    assert service.stream_info(7, allow_fetch=False) == {"bit_depth": 24, "sample_rate": 96000}
    assert fetch_counter == []


def test_default_resolver_records_stream_info(monkeypatch, tmp_path):
    """The production DownloadManager resolve path leaves the stream_info
    cache warm — playing a fetched track costs zero extra playbackinfo."""
    src = StreamSource(
        track_id=5,
        quality="HI_RES_LOSSLESS",
        codec="flac",
        kind="bts",
        urls=["https://cdn.example/t.flac"],
        bit_depth=24,
        sample_rate=192000,
        replay_gain=None,
        peak=None,
    )
    monkeypatch.setattr(gateway, "current_quality", lambda: "hi_res")
    monkeypatch.setattr(gateway, "resolve_stream", lambda tid, q: src)
    fetched = []

    def fetch(url, out):
        fetched.append(url)
        out.write(b"fLaC" + b"\0" * 16)

    store = StreamStore(cache_dir=str(tmp_path), fetch=fetch)
    dm = DownloadManager(store=store)
    dm.ensure({"id": 5})
    assert fetched == ["https://cdn.example/t.flac"]
    assert service.stream_info(5, allow_fetch=False) == {"bit_depth": 24, "sample_rate": 192000}


# ---- the poll reads the cached FLAC first (the now-playing badge) ---------------


class _Store:
    """The slice of a store the poll reads."""

    def __init__(self, fmt=None, boom=False):
        self.fmt = fmt
        self.boom = boom
        self.reads = []

    def stream_format(self, track_id):
        self.reads.append(track_id)
        if self.boom:
            raise OSError("unlinked under us")
        return self.fmt


@pytest.fixture
def downloads(monkeypatch):
    def install(store):
        monkeypatch.setattr(player, "downloads", SimpleNamespace(store=store))
        return store

    return install


def _fmt(rate, bps, lossy=False):
    return {"sample_rate": rate, "bit_depth": bps, "lossy": lossy}


def test_cached_file_wins_and_costs_no_playbackinfo(fetch_counter, downloads):
    downloads(_Store(_fmt(96000, 24)))
    got = player.current_stream_info({"id": 7}, "2")  # playing: a fetch would be allowed
    assert got == {"bit_depth": 24, "sample_rate": 96000}
    assert fetch_counter == []


def test_cached_file_beats_a_record_under_another_quality(fetch_counter, downloads):
    """The quality setting moved between the resolve and the poll: the file is what plays."""
    service.record_stream_info(7, "hi_res", 24, 96000)
    downloads(_Store(_fmt(44100, 16)))
    assert player.current_stream_info({"id": 7}, "2") == {"bit_depth": 16, "sample_rate": 44100}
    assert fetch_counter == []


def test_cached_file_fills_a_record_that_has_no_numbers(fetch_counter, downloads):
    service.record_stream_info(7, "hi_res", None, None)  # playbackinfo carried neither
    downloads(_Store(_fmt(44100, 16)))
    assert player.current_stream_info({"id": 7}, "2") == {"bit_depth": 16, "sample_rate": 44100}


def test_cached_file_is_read_while_paused_too(fetch_counter, downloads):
    downloads(_Store(_fmt(96000, 24)))
    assert player.current_stream_info({"id": 7}, "1") == {"bit_depth": 24, "sample_rate": 96000}
    assert fetch_counter == []


def test_lossy_tidal_track_shows_the_rate_and_no_fabricated_depth(fetch_counter, downloads):
    downloads(_Store(_fmt(44100, 24, lossy=True)))
    got = player.current_stream_info({"id": 7}, "2")
    assert got == {"bit_depth": None, "sample_rate": 44100, "lossless": False}
    assert fetch_counter == []


def test_not_cached_falls_back_to_the_record_then_the_gated_fetch(fetch_counter, downloads):
    downloads(_Store(None))
    service.record_stream_info(7, "hi_res", 24, 96000)
    assert player.current_stream_info({"id": 7}, "1") == {"bit_depth": 24, "sample_rate": 96000}
    nones = {"bit_depth": None, "sample_rate": None}
    assert player.current_stream_info({"id": 8}, "1") == nones  # paused: no fetch
    assert fetch_counter == []
    assert player.current_stream_info({"id": 8}, "2") == {"bit_depth": 24, "sample_rate": 96000}
    assert fetch_counter == [(8, "HI_RES_LOSSLESS")]  # playing: today's single fetch


@pytest.mark.parametrize("store", [None, SimpleNamespace(), _Store(boom=True)])
def test_a_missing_or_failing_store_never_raises_in_the_poll(fetch_counter, monkeypatch, store):
    monkeypatch.setattr(
        player, "downloads", None if store is None else SimpleNamespace(store=store)
    )
    assert player.cached_stream_format(7) is None
    got = player.current_stream_info({"id": 7}, "1")
    assert got == {"bit_depth": None, "sample_rate": None}


def test_stream_info_without_a_tidal_session_never_raises(monkeypatch):
    def no_session():
        raise AuthRequired("no session")

    monkeypatch.setattr(gateway, "current_quality", no_session)
    assert service.stream_info(7) == {"bit_depth": None, "sample_rate": None}


def test_local_track_with_a_probe_is_unchanged(downloads):
    store = downloads(_Store(_fmt(96000, 24)))
    audio = {
        "codec": "FLAC",
        "bit_depth": 16,
        "sample_rate": 44100,
        "bitrate": 900,
        "lossless": True,
    }
    got = player.current_stream_info({"id": 3, "source": "local", "audio": audio}, "2")
    assert got == player.local_stream_info({"audio": audio})
    assert got["bit_depth"] == 16
    assert store.reads == []


def test_local_lossless_track_without_a_probe_reads_the_file(downloads):
    downloads(_Store(_fmt(48000, 24)))
    track = {"id": 3, "source": "local", "file_path": "A/B/01.wav"}
    got = player.current_stream_info(track, "2")
    assert got == {
        "bit_depth": 24,
        "sample_rate": 48000,
        "codec": "WAV",
        "bitrate": None,
        "lossless": True,
    }


def test_local_lossy_track_without_a_probe_keeps_the_rate_only(downloads):
    downloads(_Store(_fmt(44100, 24, lossy=True)))
    track = {"id": 3, "source": "local", "file_path": "A/B/01.mp3"}
    got = player.current_stream_info(track, "2")
    assert got["bit_depth"] is None
    assert (got["sample_rate"], got["codec"], got["lossless"]) == (44100, "MP3", False)


def test_local_track_with_no_probe_and_no_file_keeps_the_empty_shape(downloads):
    downloads(_Store(None))
    track = {"id": 3, "source": "local", "file_path": "A/B/01.mp3"}
    assert player.current_stream_info(track, "2") == {"bit_depth": None, "sample_rate": None}


def test_end_to_end_with_a_real_store_and_no_tidal_call(fetch_counter, monkeypatch, tmp_path):
    cdn = {"https://cdn.example/x": _flac_head(44100, 16)}
    store = StreamStore(
        cache_dir=str(tmp_path),
        resolve=lambda tid: SimpleNamespace(
            urls=list(cdn), codec="flac", kind="bts", bit_depth=None, sample_rate=None
        ),
        fetch=lambda url, out: out.write(cdn[url]),
    )
    monkeypatch.setattr(player, "downloads", DownloadManager(store=store))
    # not cached yet: the gated playbackinfo answer (the fake gateway says 24/96000)
    assert player.current_stream_info({"id": 11}, "2") == {"bit_depth": 24, "sample_rate": 96000}
    store.ensure({"id": 11})
    assert player.current_stream_info({"id": 11}, "2") == {"bit_depth": 16, "sample_rate": 44100}
    store.evict(11)  # unlinked between polls: back to the record, no raise
    assert player.current_stream_info({"id": 11}, "1") == {"bit_depth": 24, "sample_rate": 96000}
    assert fetch_counter == [(11, "HI_RES_LOSSLESS")]  # only the not-yet-cached playing poll


def test_a_lossy_file_behind_a_lossless_extension_claims_no_codec_or_depth(downloads):
    downloads(_Store(_fmt(44100, 24, lossy=True)))
    track = {"id": 3, "source": "local", "file_path": "A/B/01.flac"}
    got = player.current_stream_info(track, "2")
    assert got == {
        "bit_depth": None,
        "sample_rate": 44100,
        "codec": None,
        "bitrate": None,
        "lossless": False,
    }
