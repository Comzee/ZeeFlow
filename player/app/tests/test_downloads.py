# SPDX-License-Identifier: MIT
"""DownloadManager over the stream store : mirror bookkeeping, the
store-backed ensure/evict/clear, the protected and suspect sets, the
address the host is given, and the stream listener's lifecycle/health.

The store is a real StreamStore in a tmp dir with a fake resolver and a fake
CDN fetch, so no network and no ffmpeg is needed (the fake body is plain FLAC).
"""

import os
import threading
import urllib.request
from types import SimpleNamespace

import pytest

from zeeflow_player import config, player, streamstore
from zeeflow_player.player import DownloadManager


def flac_source(urls=("https://cdn.example/t.flac?tok=a",)):
    return SimpleNamespace(
        kind="bts", codec="flac", urls=list(urls), bit_depth=16, sample_rate=44100
    )


class FakeFetch:
    def __init__(self):
        self.calls = []

    def __call__(self, url, out):
        self.calls.append(url)
        out.write(b"fLaC" + b"\0" * 64)


@pytest.fixture
def store(tmp_path):
    resolves = []

    def resolve(tid):
        resolves.append(tid)
        return flac_source()

    s = streamstore.StreamStore(
        cache_dir=str(tmp_path / "cache"), resolve=resolve, fetch=FakeFetch(), retry_delay=0
    )
    s.resolves = resolves
    return s


def test_ensure_builds_file_and_updates_mirror(store):
    dm = DownloadManager(store=store)
    assert not dm.is_downloaded(5)
    dm.ensure({"id": 5})
    assert dm.is_downloaded(5)
    assert store.has(5)
    assert dm.downloaded_ids() == {5}
    assert store.resolves == [5]


def test_second_ensure_is_a_noop(store):
    dm = DownloadManager(store=store)
    dm.ensure({"id": 5})
    dm.ensure({"id": 5})
    assert store.resolves == [5]  # no second resolve (a playbackinfo declaration)


def test_failed_ensure_leaves_nothing(tmp_path):
    def resolve(tid):
        raise RuntimeError("no stream")

    s = streamstore.StreamStore(cache_dir=str(tmp_path), resolve=resolve, fetch=FakeFetch())
    dm = DownloadManager(store=s)
    with pytest.raises(RuntimeError, match="no stream"):
        dm.ensure({"id": 5})
    assert not dm.is_downloaded(5)
    assert not s.has(5)


def test_local_unsafe_path_rejected_before_any_io(store):
    dm = DownloadManager(store=store)
    with pytest.raises(RuntimeError, match="unsafe"):
        dm.ensure({"id": 7, "source": "local", "file_path": "../../etc/passwd"})
    assert not dm.is_downloaded(7)
    assert store.resolves == []
    assert store.ids() == set()


def test_ensure_async_reports_through_callback(store):
    dm = DownloadManager(store=store)
    done = threading.Event()
    result = []

    def cb(ok, err):
        result.append((ok, err))
        done.set()

    dm.ensure_async({"id": 6}, cb)
    assert done.wait(5)
    assert result == [(True, None)]
    assert dm.is_downloaded(6)


def test_async_failure_reports_error_text(tmp_path):
    def resolve(tid):
        raise RuntimeError("boom")

    s = streamstore.StreamStore(cache_dir=str(tmp_path), resolve=resolve, fetch=FakeFetch())
    dm = DownloadManager(store=s)
    done = threading.Event()
    result = []
    dm.ensure_async({"id": 6}, lambda ok, err: (result.append((ok, err)), done.set()))
    assert done.wait(5)
    assert result == [(False, "boom")]


def test_evict_removes_file_and_mirror_entry(store):
    dm = DownloadManager(store=store)
    dm.ensure({"id": 5})
    dm.evict(5)
    assert not dm.is_downloaded(5)
    assert not store.has(5)
    dm.evict(5)  # evicting an absent id is harmless


def test_forget_is_non_destructive_and_the_retry_rebuilds(store):
    dm = DownloadManager(store=store)
    dm.ensure({"id": 5})
    dm.forget(5)  # the host failed on it
    assert store.has(5)  # the file is untouched: the host may still be reading it
    assert not dm.is_downloaded(5)
    assert 5 not in dm.downloaded_ids()
    dm.ensure({"id": 5})  # the retry
    assert dm.is_downloaded(5)
    assert store.resolves == [5, 5]


def test_evict_leaves_a_protected_id_alone(store):
    dm = DownloadManager(store=store)
    dm.ensure({"id": 5})
    dm.ensure({"id": 6})
    dm.protect({5})
    assert dm.evict(5) is False
    assert store.has(5)
    assert dm.evict(6) is True
    assert not store.has(6)
    dm.protect(set())
    assert dm.evict(5) is True
    assert not store.has(5)


def test_is_downloaded_follows_the_disk_not_a_memory_of_it(store):
    """No mirror to go stale: a file removed (evicted, cleared, deleted from
    outside) is immediately not downloaded, so the host is never handed a URL
    for a missing file. (Review: a mirror updated after the store's lock was
    released could say True with no file.)"""
    dm = DownloadManager(store=store)
    dm.ensure({"id": 5})
    store.evict(5)
    assert not dm.is_downloaded(5)
    dm.ensure({"id": 5})
    assert dm.is_downloaded(5)
    os.unlink(store.path(5))  # removed from outside
    assert not dm.is_downloaded(5)
    assert dm.downloaded_ids() == set()


def test_ensure_racing_an_evict_never_leaves_a_phantom(tmp_path):
    """evict() issued while ensure() is mid-build: whichever order they land
    in, is_downloaded() agrees with the file on disk."""
    gate = threading.Event()
    started = threading.Event()

    def fetch(url, out):
        started.set()
        assert gate.wait(5)
        out.write(b"fLaC" + b"\0" * 16)

    s = streamstore.StreamStore(
        cache_dir=str(tmp_path), resolve=lambda t: flac_source(), fetch=fetch, retry_delay=0
    )
    dm = DownloadManager(store=s)
    t = threading.Thread(target=lambda: dm.ensure({"id": 5}))
    t.start()
    assert started.wait(5)
    ev = threading.Thread(target=lambda: dm.evict(5))  # waits for the build's lock
    ev.start()
    gate.set()
    t.join(5)
    ev.join(5)
    assert dm.is_downloaded(5) == os.path.isfile(s.path(5))


def test_clear_all_purges_the_cache(store):
    dm = DownloadManager(store=store)
    dm.ensure({"id": 5})
    dm.ensure({"id": 6})
    dm.clear_all()
    assert dm.downloaded_ids() == set()
    assert store.ids() == set()


def test_clear_all_then_ensure_rebuilds(store):
    dm = DownloadManager(store=store)
    dm.ensure({"id": 5})
    dm.clear_all()
    dm.ensure({"id": 5})
    assert store.has(5)
    assert store.resolves == [5, 5]


# --- the address the host is given ---


def test_stream_uri_uses_base_url(monkeypatch):
    monkeypatch.setattr(config, "_STREAM_BASE_URL", "http://192.168.1.20:8878")
    assert player.stream_uri(42) == "http://192.168.1.20:8878/t/42.flac"


# --- stream listener lifecycle + health ---


@pytest.fixture
def stream_env(tmp_path, monkeypatch):
    monkeypatch.setattr(config, "STREAM_CACHE_DIR", str(tmp_path / "cache"))
    monkeypatch.setattr(config, "STREAM_BIND", "127.0.0.1")
    monkeypatch.setattr(config, "STREAM_PORT", 0)
    monkeypatch.setattr(config, "STREAM_ALLOWED_CLIENTS", ["127.0.0.1"])
    yield
    player.stop_stream()
    monkeypatch.setattr(player, "stream_store", None)


def test_start_stream_serves_cache_and_purges_old_files(stream_env, tmp_path):
    cache = tmp_path / "cache"
    cache.mkdir()
    (cache / "123.flac").write_bytes(b"fLaC half")  # left over from a crash
    player.start_stream()
    assert not (cache / "123.flac").exists()  # purged at startup
    (cache / "77.flac").write_bytes(b"fLaC" + b"\0" * 10)
    port = player.stream_server.port
    with urllib.request.urlopen(f"http://127.0.0.1:{port}/t/77.flac", timeout=5) as r:
        assert r.status == 200
        assert r.read(4) == b"fLaC"
    h = player.stream_health()
    assert h["listener"]
    assert h["cache_writable"]
    assert h["ok"] == (h["ffmpeg"] and True)


def test_stop_stream_stops_listener(stream_env):
    player.start_stream()
    assert player.stream_health()["listener"] is True
    player.stop_stream()
    assert player.stream_health()["listener"] is False
    assert player.stream_health()["ok"] is False


def test_downloads_share_the_listeners_store(stream_env, tmp_path):
    player.start_stream()
    dm = DownloadManager(store=player.stream_store)
    player.stream_store._fetch = FakeFetch()
    player.stream_store._resolve = lambda tid: flac_source()
    dm.ensure({"id": 31})
    port = player.stream_server.port
    req = urllib.request.Request(f"http://127.0.0.1:{port}/t/31.flac", method="HEAD")
    with urllib.request.urlopen(req, timeout=5) as r:
        assert r.status == 200
        assert r.headers["Accept-Ranges"] == "bytes"


# --- cancellation is not a failure; a dead listener is not fatal ---


def test_clear_cancels_an_inflight_build_with_cachecleared(tmp_path):
    gate = threading.Event()
    started = threading.Event()

    def fetch(url, out):
        started.set()
        assert gate.wait(5)
        out.write(b"fLaC" + b"\0" * 16)

    s = streamstore.StreamStore(
        cache_dir=str(tmp_path), resolve=lambda t: flac_source(), fetch=fetch, retry_delay=0
    )
    dm = DownloadManager(store=s)
    errs = []

    def run():
        try:
            dm.ensure({"id": 5})
        except Exception as e:
            errs.append(e)

    t = threading.Thread(target=run)
    t.start()
    assert started.wait(5)
    dm.clear_all()  # the queue was replaced under the build
    gate.set()
    t.join(5)
    assert len(errs) == 1
    assert isinstance(errs[0], streamstore.CacheCleared)
    assert not dm.is_downloaded(5)


def test_start_stream_survives_an_occupied_port(tmp_path, monkeypatch):
    import socket

    blocker = socket.socket()
    blocker.bind(("127.0.0.1", 0))
    blocker.listen(1)
    monkeypatch.setattr(config, "STREAM_CACHE_DIR", str(tmp_path / "cache"))
    monkeypatch.setattr(config, "STREAM_BIND", "127.0.0.1")
    monkeypatch.setattr(config, "STREAM_PORT", blocker.getsockname()[1])
    try:
        assert player.start_stream() is False  # no exception: the app stays up
        h = player.stream_health()
        assert h["listener"] is False
        assert h["ok"] is False
        assert h["cache_writable"] is True  # only the listener is down
        player.stop_stream()  # harmless
    finally:
        blocker.close()
        monkeypatch.setattr(player, "stream_store", None)
        monkeypatch.setattr(player, "stream_server", None)


def test_start_stream_survives_an_unusable_cache_dir(tmp_path, monkeypatch):
    f = tmp_path / "file"
    f.write_text("x")
    monkeypatch.setattr(config, "STREAM_CACHE_DIR", str(f / "cache"))  # a path under a file
    monkeypatch.setattr(config, "STREAM_BIND", "127.0.0.1")
    monkeypatch.setattr(config, "STREAM_PORT", 0)
    try:
        assert player.start_stream() is False
        h = player.stream_health()
        assert h["ok"] is False
        assert h["listener"] is False
        assert h["cache_writable"] is False
        dm = DownloadManager(store=player.stream_store)
        with pytest.raises(RuntimeError, match="unavailable"):
            dm.ensure({"id": 5})
        assert dm.downloaded_ids() == set()
        assert not dm.is_downloaded(5)
    finally:
        monkeypatch.setattr(player, "stream_store", None)
        monkeypatch.setattr(player, "stream_server", None)
