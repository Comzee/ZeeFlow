# SPDX-License-Identifier: MIT
"""Prefetch pass and queue replacement: a build cancelled by a queue replacement is not a track
failure, a prefetch failure belongs to its queue entry, and PlayNew keeps the cache for the
prefetch pass to trim."""

import threading
import time
from types import SimpleNamespace

import pytest

from zeeflow_player import player, state, streamstore
from zeeflow_player.host import HostClient
from zeeflow_player.player import MarkUnavailable, PlayerCore, PlayNew, QueueAddBulk, QueueClear
from zeeflow_player.state import PlayerState
from zeeflow_player.tidal import gateway

from .fake_host import FakeHost
from .fakes import FakeDownloads, FakePersist, follow, wait_idle


def track(i):
    return {"id": i, "name": f"T{i}", "duration": 200}


def flac_source():
    return SimpleNamespace(
        kind="bts", codec="flac", urls=["https://cdn.example/x"], bit_depth=16, sample_rate=44100
    )


def instant_fetch(url, out):
    out.write(b"fLaC" + b"\0" * 16)


_open: list[FakeHost] = []


@pytest.fixture(autouse=True)
def close_hosts():
    yield
    while _open:
        _open.pop().close()


def make(tracks, active, downloads):
    host = FakeHost()
    _open.append(host)
    client = HostClient(host.url)
    client.info = host.info()
    client.refresh()
    core = PlayerCore(host=client, downloads=downloads, persist=FakePersist())
    core.queue = [dict(t) for t in tracks]
    core._next_entry_id = player.seed_entry_ids(core.queue)
    core.active_index = active
    if active >= 0:
        core.mode = PlayerState.PLAYING  # a playback intent: prefetch runs only with one
    core._publish()
    core.start()
    return core


def settle(core):
    wait_idle(core)
    time.sleep(0.05)
    wait_idle(core)


# 1. a replaced queue's cancelled prefetch must not mark the new entry unavailable


def test_cache_cleared_is_not_a_prefetch_failure(monkeypatch):
    dl = FakeDownloads()
    core = make([track(1), track(2)], 0, dl)
    dl.cached = {1}
    monkeypatch.setattr(player, "core", core)
    monkeypatch.setattr(player, "downloads", dl)

    def cancelled(meta):
        raise streamstore.CacheCleared("cache cleared during the build")

    dl.ensure = cancelled
    player._prefetch_pass()
    settle(core)
    assert not any(t.get("unavailable") for t in core.snapshot["queue"])


def test_prefetch_failure_names_its_queue_entry(monkeypatch):
    dl = FakeDownloads()
    core = make([track(1), track(2)], 0, dl)
    monkeypatch.setattr(player, "core", core)
    monkeypatch.setattr(player, "downloads", dl)
    dl.cached = {1}

    def boom(meta):
        # the queue is replaced while this build runs: track 2 is again second,
        # but as a new queue entry
        core.run(QueueClear())
        core.run(QueueAddBulk(tracks=[track(3), track(2)], play=False))
        raise RuntimeError("download failed")

    dl.ensure = boom
    player._prefetch_pass()
    settle(core)
    q = core.snapshot["queue"]
    assert [t["id"] for t in q] == [3, 2]
    assert not any(t.get("unavailable") for t in q)  # the failure was the old entry's


def test_prefetch_failure_still_marks_its_own_entry(monkeypatch):
    dl = FakeDownloads()
    core = make([track(1), track(2)], 0, dl)
    monkeypatch.setattr(player, "core", core)
    monkeypatch.setattr(player, "downloads", dl)
    dl.cached = {1}

    def boom(meta):
        raise RuntimeError("download failed")

    dl.ensure = boom
    player._prefetch_pass()
    settle(core)
    q = core.snapshot["queue"]
    assert q[1].get("unavailable")
    assert not q[0].get("unavailable")


def test_a_prefetch_before_the_tidal_login_is_ready_marks_nothing(monkeypatch):
    dl = FakeDownloads()
    core = make([track(1), track(2)], 0, dl)
    monkeypatch.setattr(player, "core", core)
    monkeypatch.setattr(player, "downloads", dl)
    monkeypatch.setattr(state, "tidal_session", None)
    dl.cached = {1}
    fetch = dl.ensure

    def no_session(meta):
        try:
            gateway.session()
        finally:
            state.tidal_session = object()  # the login is ready a moment too late

    dl.ensure = no_session
    player._prefetch_pass()
    settle(core)
    assert not any(t.get("unavailable") for t in core.snapshot["queue"])
    dl.ensure = fetch
    player._prefetch_pass()  # the loop comes round again
    assert 2 in dl.cached


def test_mark_unavailable_with_entry_id_only_hits_that_entry():
    dl = FakeDownloads()
    core = make([track(1), track(2), track(1)], -1, dl)
    q = core.snapshot["queue"]
    core.run(MarkUnavailable(track_id=1, entry_id=q[2]["entry_id"]))
    q = core.snapshot["queue"]
    assert q[2].get("unavailable")
    assert not q[0].get("unavailable")


# 2. real store, real manager: replacing the queue while track 2 prefetches


def test_queue_replacement_during_prefetch_keeps_track_two_playable(tmp_path, monkeypatch):
    gate = threading.Event()
    started = threading.Event()
    fetches = []

    def fetch(url, out):
        fetches.append(url)
        if url.endswith("/2") and fetches.count(url) == 1:  # old queue's track 2: slow
            started.set()
            assert gate.wait(5)
        out.write(b"fLaC" + b"\0" * 16)

    def resolve(tid):
        src = flac_source()
        src.urls = [f"https://cdn.example/{tid}"]
        return src

    store = streamstore.StreamStore(
        cache_dir=str(tmp_path), resolve=resolve, fetch=fetch, retry_delay=0
    )
    dm = player.DownloadManager(store=store)
    core = make([track(1), track(2)], 0, dm)
    monkeypatch.setattr(player, "core", core)
    monkeypatch.setattr(player, "downloads", dm)
    store.ensure(track(1))
    pf = threading.Thread(target=player._prefetch_pass)
    pf.start()
    assert started.wait(5)  # track 2 of the old queue is mid-build
    core.run(QueueClear())  # clear_all() cancels that build
    core.run(QueueAddBulk(tracks=[track(3), track(2)], play=False))
    gate.set()
    pf.join(5)
    settle(core)
    q = core.snapshot["queue"]
    assert not any(t.get("unavailable") for t in q)
    assert not store.has(2)  # the cancelled build never published


# 3/4. PlayNew keeps the cache; the prefetch pass trims it to the window


def test_successive_play_new_leaves_no_orphans_after_a_prefetch_pass(tmp_path, monkeypatch):
    store = streamstore.StreamStore(
        cache_dir=str(tmp_path), resolve=lambda t: flac_source(), fetch=instant_fetch, retry_delay=0
    )
    dm = player.DownloadManager(store=store)
    core = make([], -1, dm)
    monkeypatch.setattr(player, "core", core)
    monkeypatch.setattr(player, "downloads", dm)
    for tid in (1, 2, 3):
        core.run(PlayNew(meta=track(tid)))
        deadline = time.time() + 5
        while not store.has(tid) and time.time() < deadline:
            time.sleep(0.01)
        settle(core)
    assert store.ids() == {1, 2, 3}  # PlayNew itself deleted nothing
    player._prefetch_pass()
    assert store.ids() == {3}  # trimmed to the window, no orphans
    assert dm.downloaded_ids() == {3}
    assert dm.is_downloaded(3)


def test_play_new_of_a_cached_track_does_not_refetch(tmp_path, monkeypatch):
    resolves = []

    def resolve(t):
        resolves.append(t)
        return flac_source()

    store = streamstore.StreamStore(
        cache_dir=str(tmp_path), resolve=resolve, fetch=instant_fetch, retry_delay=0
    )
    dm = player.DownloadManager(store=store)
    core = make([], -1, dm)
    store.ensure(track(7))
    core.run(PlayNew(meta=track(7)))
    settle(core)
    assert resolves == [7]  # the cached file was reused: no second playbackinfo


# a load protects its file from a prefetch pass that started under the old queue


def test_stale_prefetch_eviction_cannot_delete_the_file_being_loaded(tmp_path, monkeypatch):
    store = streamstore.StreamStore(
        cache_dir=str(tmp_path), resolve=lambda t: flac_source(), fetch=instant_fetch, retry_delay=0
    )
    dm = player.DownloadManager(store=store)
    core = make([track(1), track(2)], 1, dm)  # playing track 2; track 1 is cached too
    store.ensure(track(1))
    store.ensure(track(2))
    # a prefetch pass reads this snapshot (window = track 2 only) ...
    stale_keep = {2}
    # ... then the user switches back to track 1; the core waits for the host's answer
    in_load, release = threading.Event(), threading.Event()
    load = core.host.load

    def slow_load(*args, **kw):
        in_load.set()
        assert release.wait(5)
        return load(*args, **kw)

    monkeypatch.setattr(core.host, "load", slow_load)
    switch = threading.Thread(target=lambda: core.run(player.QueuePlay(index=0)))
    switch.start()
    try:
        assert in_load.wait(5)
        # the stale pass now evicts everything outside ITS window
        for tid in dm.downloaded_ids():
            if tid not in stale_keep:
                dm.evict(tid)
        assert store.has(1), "the file the core is loading was evicted"
    finally:
        release.set()
        switch.join(5)
    settle(core)
    assert store.has(1)
    assert _open[-1].loaded == [player.stream_uri(1)]


def test_fail_current_forgets_without_touching_files(tmp_path):
    store = streamstore.StreamStore(
        cache_dir=str(tmp_path), resolve=lambda t: flac_source(), fetch=instant_fetch, retry_delay=0
    )
    dm = player.DownloadManager(store=store)
    core = make([track(1)], -1, dm)
    core.run(player.QueuePlay(index=0))
    settle(core)
    assert core.snapshot["loading_stage"] == "host"
    _open[-1].fails("bad_audio")  # the host cannot decode it: a track fault
    follow(core)
    settle(core)
    assert core.snapshot["queue"][0].get("unavailable")
    assert store.has(1)  # not deleted: the host may still be reading
    assert not dm.is_downloaded(1)  # but distrusted until rebuilt


def test_core_protects_the_window_on_publish():
    dl = FakeDownloads()
    core = make([track(1), track(2), track(3)], 1, dl)
    assert dl.protected == {2, 3}  # current + next
    core.run(QueueClear())
    assert dl.protected == set()


# retries of a forgotten track, and evicting forgotten files


def test_forgotten_file_is_not_downloaded_until_dropped_and_retries_rebuild_once(tmp_path):
    gate = threading.Event()
    started = threading.Event()
    builds = []

    def fetch(url, out):
        builds.append(url)
        if len(builds) == 2:  # the rebuild after forget()
            started.set()
            assert gate.wait(5)
        out.write(b"fLaC" + b"\0" * 16)

    store = streamstore.StreamStore(
        cache_dir=str(tmp_path), resolve=lambda t: flac_source(), fetch=fetch, retry_delay=0
    )
    dm = player.DownloadManager(store=store)
    dm.ensure(track(5))
    dm.forget(5)
    seen = []
    errs = []

    def retry():
        try:
            dm.ensure(track(5))
        except Exception as e:
            errs.append(e)

    a = threading.Thread(target=retry)
    b = threading.Thread(target=retry)
    a.start()
    assert started.wait(5)  # A dropped the old file and is rebuilding
    b.start()  # B waits on the track lock
    for _ in range(50):  # no reader ever sees "downloaded" meanwhile
        seen.append(dm.is_downloaded(5))
        time.sleep(0.002)
    assert not any(seen)
    gate.set()
    a.join(5)
    b.join(5)
    assert not errs
    assert dm.is_downloaded(5)
    assert store.has(5)
    assert len(builds) == 2  # initial + ONE rebuild: B did not unlink A's file


def test_store_drops_the_stale_file_before_on_dropped_runs(tmp_path):
    store = streamstore.StreamStore(
        cache_dir=str(tmp_path), resolve=lambda t: flac_source(), fetch=instant_fetch, retry_delay=0
    )
    store.ensure(track(5))
    state_at_drop = []
    store.ensure(
        track(5), stale=lambda: True, on_dropped=lambda: state_at_drop.append(store.has(5))
    )
    assert state_at_drop == [False]  # gone before the flag may clear
    assert store.has(5)  # and rebuilt


def test_prefetch_evicts_a_forgotten_file_outside_the_window(tmp_path, monkeypatch):
    store = streamstore.StreamStore(
        cache_dir=str(tmp_path), resolve=lambda t: flac_source(), fetch=instant_fetch, retry_delay=0
    )
    dm = player.DownloadManager(store=store)
    core = make([track(1)], 0, dm)
    monkeypatch.setattr(player, "core", core)
    monkeypatch.setattr(player, "downloads", dm)
    dm.ensure(track(1))
    dm.ensure(track(9))
    dm.forget(9)  # the host failed on it; it is also out of the window
    assert 9 not in dm.downloaded_ids()
    assert 9 in dm.cached_ids()
    player._prefetch_pass()
    assert not store.has(9)
    assert store.has(1)


# A restored queue (after a restart) is IDLE with its active index: no download, so no
# playbackinfo request declares playback before anyone presses Play.


@pytest.mark.parametrize("mode", [PlayerState.IDLE, PlayerState.STOPPED])
def test_no_prefetch_without_a_playback_intent(monkeypatch, mode):
    dl = FakeDownloads()
    core = make([track(1), track(2)], 0, dl)
    core.mode = mode
    core._publish()
    monkeypatch.setattr(player, "core", core)
    monkeypatch.setattr(player, "downloads", dl)
    calls = []
    dl.ensure = lambda meta: calls.append(meta["id"])
    player._prefetch_pass()
    assert calls == []
    assert core.snapshot["active_index"] == 0


def test_prefetch_runs_with_a_playback_intent(monkeypatch):
    dl = FakeDownloads()
    core = make([track(1), track(2)], 0, dl)
    monkeypatch.setattr(player, "core", core)
    monkeypatch.setattr(player, "downloads", dl)
    calls = []
    dl.ensure = lambda meta: calls.append(meta["id"])
    player._prefetch_pass()
    assert calls == [1, 2]


def test_stop_during_a_pass_ends_it_before_the_next_fetch(monkeypatch):
    """Track 1 is fetched while playing; Stop arrives during that fetch: track 2 is never
    requested (it would declare playback to Tidal after Stop)."""
    from zeeflow_player.player import Stop

    dl = FakeDownloads()
    core = make([track(1), track(2), track(3)], 0, dl)
    monkeypatch.setattr(player, "core", core)
    monkeypatch.setattr(player, "downloads", dl)
    calls = []

    def fetch(meta):
        calls.append(meta["id"])
        if meta["id"] == 1:
            core.run(Stop())

    dl.ensure = fetch
    player._prefetch_pass()
    assert calls == [1]
    assert core.snapshot["mode"] == PlayerState.STOPPED
