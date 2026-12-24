# SPDX-License-Identifier: MIT
"""Scenario tests for the single-writer player core: supersession, mid-load queue edits, skips,
advance, shuffle. The core talks through the real HostClient to a fake host (fake_host.py) over
loopback; downloads and database are stand-ins."""

import json

import pytest

from zeeflow_player import player
from zeeflow_player.host import HostClient
from zeeflow_player.player import (
    MarkUnavailable,
    Next,
    Pause,
    PlayerCore,
    PlayerError,
    PlayNew,
    Prev,
    QueueAdd,
    QueueAddBulk,
    QueueClear,
    QueuePlay,
    QueueRemove,
    QueueUndoClear,
    Resume,
    SetRepeat,
    SetShuffle,
    SetVolumeMatch,
    Stop,
    SwitchOutput,
)
from zeeflow_player.state import PlayerState

from .fake_host import FakeHost
from .fakes import FakeDownloads, FakePersist, follow, wait_idle

_open: list[FakeHost] = []


@pytest.fixture(autouse=True)
def close_hosts():
    yield
    while _open:
        _open.pop().close()


def track(i, **kw):
    t = {"id": i, "name": f"Track {i}", "duration": 200}
    t.update(kw)
    return t


def make_core(tracks=(), active=-1, hold_downloads=False):
    host = FakeHost()
    _open.append(host)
    client = HostClient(host.url, client_name="test player")
    client.info = host.info()
    client.refresh()
    downloads = FakeDownloads(hold=hold_downloads)
    persist = FakePersist()
    core = PlayerCore(host=client, downloads=downloads, persist=persist)
    core.queue = [dict(t) for t in tracks]
    player.seed_entry_ids(core.queue)
    core.active_index = active
    core._publish()
    core.start()
    return core, host, downloads, persist


def playing(tracks, idx=0, cached=(), **kw):
    """A core that plays tracks[idx] on the host."""
    core, host, dl, persist = make_core(tracks, **kw)
    dl.cached |= set(cached) | {tracks[idx]["id"]}
    core.run(QueuePlay(index=idx))
    wait_idle(core)
    host.starts()
    assert follow(core)["mode"] == PlayerState.PLAYING
    return core, host, dl, persist


def uri(track_id):
    return player.stream_uri(track_id)


# --- Cold start / resume ---


def test_cold_start_loads_first_track():
    core, host, _dl, persist = make_core([track(1), track(2)])
    res = core.run(Resume())
    assert res == {"ok": True}
    wait_idle(core)  # _TrackReady lands after the Resume command
    snap = core.snapshot
    assert snap["active_index"] == 0
    assert snap["mode"] == PlayerState.LOADING
    assert uri(1) in host.loaded
    assert persist.settings["active_track_index"] == "0"


def test_resume_on_empty_queue():
    core, _host, _dl, _persist = make_core([])
    assert core.run(Resume()) == {"ok": False, "error": "Queue empty"}


def test_the_hosts_state_confirms_the_load():
    core, host, _dl, _persist = make_core([track(1)])
    core.run(Resume())
    wait_idle(core)
    assert follow(core)["mode"] == PlayerState.LOADING
    host.starts()
    assert follow(core)["mode"] == PlayerState.PLAYING


def test_the_old_track_playing_on_never_confirms_a_track_that_is_still_fetched():
    """Skip to an uncached track while another is audible: the host goes on reporting the old
    one as playing. That must not end the load, or the new track would never start."""
    core, host, dl, _persist = playing([track(1), track(2)], hold_downloads=True)
    core.run(QueuePlay(index=1))
    assert core.snapshot["loading_stage"] == "fetch"
    assert follow(core)["mode"] == PlayerState.LOADING
    dl.release()
    wait_idle(core)
    assert host.loaded == [uri(1), uri(2)]
    host.starts()
    assert follow(core)["mode"] == PlayerState.PLAYING


def test_the_old_track_ending_during_a_fetch_changes_nothing():
    core, host, dl, _persist = playing([track(1), track(2), track(3)], hold_downloads=True)
    core.run(QueuePlay(index=2))
    host.ends()
    snap = follow(core)
    assert (snap["mode"], snap["active_index"]) == (PlayerState.LOADING, 2)
    dl.release()
    wait_idle(core)
    assert host.loaded == [uri(1), uri(3)]


def test_resume_goes_on_where_the_host_paused():
    core, host, _dl, _persist = playing([track(1), track(2)])
    host.position = 42
    core.run(Pause())
    assert core.snapshot["paused_position"] == 42
    assert core.run(Resume()) == {"ok": True}
    assert host.loaded == [uri(1)]  # no second load
    assert host.calls[-1] == ("play",)
    assert core.snapshot["mode"] == PlayerState.PLAYING  # the host's answer said so


def test_resume_after_long_pause_reloads_and_seeks():
    core, host, _dl, _persist = playing([track(1)])
    host.position = 42
    core.run(Pause())
    core.now = lambda: player.time.monotonic() + 100  # > LONG_PAUSE_THRESHOLD
    core.run(Resume())
    wait_idle(core)
    assert host.named("load")[-1] == ("load", uri(1), 42.0)
    assert host.status()["position_s"] == 42.0  # while loading: where it will go on
    assert follow(core)["mode"] == PlayerState.LOADING  # the state counts, not the position


def test_a_host_with_the_whole_track_in_ram_needs_no_reload_after_a_long_pause():
    core, host, _dl, _persist = playing([track(1)])
    core.host.info = {**host.info(), "features": ["whole_track_in_ram"]}
    core.run(Pause())
    core.now = lambda: player.time.monotonic() + 100
    core.run(Resume())
    assert host.loaded == [uri(1)]
    assert host.calls[-1] == ("play",)


# --- Advance / repeat / shuffle ---


def test_track_end_advances_to_next():
    core, host, _dl, _persist = playing([track(1), track(2)])
    host.ends()
    assert follow(core)["active_index"] == 1
    assert host.loaded == [uri(1), uri(2)]


def test_end_of_queue_goes_idle():
    core, host, _dl, _persist = playing([track(1)])
    host.ends()
    assert follow(core)["mode"] == PlayerState.IDLE
    assert host.loaded == [uri(1)]


def test_a_stop_by_somebody_else_is_not_a_track_end():
    core, host, _dl, _persist = playing([track(1), track(2)])
    host.somebody_stops()
    snap = follow(core)
    assert (snap["mode"], snap["active_index"]) == (PlayerState.STOPPED, 0)
    assert host.loaded == [uri(1)]


@pytest.mark.parametrize(("position", "advances"), [(50.0, False), (198.0, True)])
def test_without_a_reason_the_last_position_tells_an_end_from_a_stop(position, advances):
    core, host, _dl, _persist = playing([track(1), track(2)])
    host.says_why = False
    host.position = position
    follow(core)
    host.somebody_stops()
    assert (follow(core)["active_index"] == 1) is advances


def test_the_time_since_the_last_position_counts():
    core, host, _dl, _persist = playing([track(1), track(2)])
    host.says_why = False
    now = player.time.monotonic()
    core.now = lambda: now
    host.position = 190
    follow(core)
    core.now = lambda: now + 9
    host.ends()
    assert follow(core)["active_index"] == 1


def test_a_pause_by_somebody_else_shows_as_paused():
    core, host, _dl, _persist = playing([track(1)])
    host.state = "paused"
    host._moved()
    assert follow(core)["mode"] == PlayerState.PAUSED
    host.starts()
    assert follow(core)["mode"] == PlayerState.PLAYING


def test_next_prev():
    core, _host, _dl, _persist = make_core([track(1), track(2), track(3)], active=1)
    core.run(Next())
    wait_idle(core)
    assert core.snapshot["active_index"] == 2
    core.run(Prev())
    wait_idle(core)
    assert core.snapshot["active_index"] == 1


# --- Supersession (the old generation-counter races) ---


def test_next_supersedes_inflight_load():
    core, host, dl, _persist = make_core([track(1), track(2)], hold_downloads=True)
    core.run(Resume())  # starts loading track 1 (held)
    core.run(Next())  # supersedes: target track 2 (held)
    assert dl.release() == 1  # stale download completes -> _TrackReady stale epoch
    assert dl.release() == 2  # current download completes
    wait_idle(core)
    assert host.loaded == [uri(2)]  # track 1 never loaded


def test_stop_supersedes_inflight_load():
    core, host, dl, _persist = make_core([track(1)], hold_downloads=True)
    core.run(Resume())
    core.run(Stop())
    dl.release()
    wait_idle(core)
    assert core.snapshot["mode"] == PlayerState.STOPPED
    assert host.loaded == []


def test_remove_below_active_retargets_inflight_load():
    core, host, dl, _persist = make_core([track(1), track(2), track(3)], hold_downloads=True)
    core.run(QueuePlay(index=2))  # loading track 3 (held)
    core.run(QueueRemove(index=0))  # shifts active 2 -> 1
    dl.release()  # download of track 3 completes
    wait_idle(core)
    assert core.snapshot["active_index"] == 1
    assert uri(3) in host.loaded  # still loads the right track


def test_pause_during_load_holds_pause():
    core, host, dl, _persist = make_core([track(1)], hold_downloads=True)
    core.run(Resume())
    core.run(Pause())
    dl.release()
    wait_idle(core)
    assert core.snapshot["mode"] == PlayerState.PAUSED
    assert host.loaded == []


def test_pause_during_the_fetch_of_another_track_resumes_that_one():
    core, host, dl, _persist = playing([track(1), track(2)], hold_downloads=True)
    core.run(QueuePlay(index=1))
    core.run(Pause())  # track 1 was still audible
    assert host.state == "paused"
    dl.release()
    wait_idle(core)
    core.run(Resume())
    wait_idle(core)
    assert host.named("load")[-1] == ("load", uri(2), 0.0)


# --- Failure handling ---


def test_download_failure_marks_unavailable_and_skips():
    core, host, dl, _persist = make_core([track(1), track(2)], hold_downloads=True)
    core.run(Resume())
    dl.release(ok=False, err="download failed: boom")
    wait_idle(core)  # core processes the failure and dispatches track 2
    dl.release()  # track 2 succeeds
    wait_idle(core)
    snap = core.snapshot
    assert snap["queue"][0]["unavailable"] is True
    assert snap["active_index"] == 1
    assert uri(2) in host.loaded


def test_gives_up_after_max_skips():
    n = player.MAX_AUTO_SKIPS + 1
    core, _host, dl, _persist = make_core([track(i) for i in range(1, n + 1)], hold_downloads=True)
    core.run(Resume())
    for _ in range(n):
        dl.release(ok=False, err="down")
        wait_idle(core)
    snap = core.snapshot
    assert snap["mode"] == PlayerState.IDLE
    assert all(t["unavailable"] for t in snap["queue"])


# --- Queue commands ---


def test_queue_add_appends():
    core, _host, _dl, persist = make_core([track(1)])
    res = core.run(QueueAdd(meta=track(2)))
    assert res["queue_length"] == 2
    assert core.snapshot["queue"][1]["id"] == 2
    assert persist.saved_queues[-1][1]["id"] == 2


def test_bulk_add_with_play_replaces_and_starts():
    core, host, dl, _persist = make_core([track(9)], active=0)
    res = core.run(QueueAddBulk(tracks=[track(1), track(2)], play=True))
    wait_idle(core)
    bulk = res.pop("bulk")
    assert isinstance(bulk, str)
    assert len(bulk) == 32
    assert res == {"ok": True, "added": 2, "queue_length": 2}
    assert dl.cleared == 1
    snap = core.snapshot
    assert [t["id"] for t in snap["queue"]] == [1, 2]
    assert snap["active_index"] == 0
    assert uri(1) in host.loaded


def test_bulk_add_without_play_appends_only():
    core, host, dl, _persist = make_core([track(9)], active=0)
    res = core.run(QueueAddBulk(tracks=[track(1)], play=False))
    assert res["queue_length"] == 2
    assert dl.cleared == 0
    assert host.loaded == []


def test_queue_play_on_empty_raises_400():
    core, _host, _dl, _persist = make_core([])
    with pytest.raises(PlayerError) as e:
        core.run(QueuePlay(index=None))
    assert e.value.status == 400


def test_queue_play_uses_saved_index():
    core, _host, _dl, persist = make_core([track(1), track(2), track(3)])
    persist.settings["active_track_index"] = "1"
    core.run(QueuePlay(index=None))
    wait_idle(core)
    assert core.snapshot["active_index"] == 1


class _DownPersist(FakePersist):
    def get_setting(self, key, default=None):
        raise RuntimeError("database away")


@pytest.mark.parametrize(("active", "expected"), [(1, 1), (-1, 0), (7, 0)])
def test_queue_play_without_target_survives_an_unreadable_saved_index(active, expected):
    core, host, _dl, _persist = make_core([track(1), track(2), track(3)], active=active)
    core.persist = _DownPersist()
    epoch = core.snapshot["epoch"]
    res = core.run(QueuePlay(index=None))
    wait_idle(core)
    assert res == {"ok": True}
    assert core.snapshot["active_index"] == expected
    assert core.snapshot["epoch"] == epoch + 1  # one new intent, and a load was started
    assert uri(expected + 1) in host.loaded


def test_queue_play_with_a_garbage_saved_index_uses_the_in_memory_one():
    core, _host, _dl, persist = make_core([track(1), track(2)], active=1)
    persist.settings["active_track_index"] = "oops"
    core.run(QueuePlay(index=None))
    wait_idle(core)
    assert core.snapshot["active_index"] == 1


def test_queue_clear():
    core, _host, dl, persist = make_core([track(1), track(2)], active=1)
    res = core.run(QueueClear())
    assert res == {"ok": True, "can_undo": True}
    snap = core.snapshot
    assert snap["queue"] == []
    assert snap["active_index"] == -1
    assert snap["mode"] == PlayerState.IDLE
    assert dl.cleared == 1
    assert persist.settings["active_track_index"] == "-1"


def test_queue_clear_undo_restores_and_resumes_playback():
    core, host, _dl, persist = make_core([track(1), track(2), track(3)], active=1)
    core.mode = PlayerState.PLAYING
    core.run(QueueClear())
    assert core.snapshot["queue"] == []
    res = core.run(QueueUndoClear())
    wait_idle(core)
    assert res == {"ok": True, "queue_length": 3}
    snap = core.snapshot
    assert [t["id"] for t in snap["queue"]] == [1, 2, 3]
    assert snap["active_index"] == 1
    assert snap["mode"] == PlayerState.LOADING  # playback restarting
    assert uri(2) in host.loaded
    assert persist.settings["active_track_index"] == "1"


def test_queue_clear_undo_preserves_entry_ids():
    core, _host, _dl, _persist = make_core([])
    core.run(QueueAddBulk(tracks=[track(1), track(2)], play=False))
    ids_before = [t["entry_id"] for t in core.snapshot["queue"]]
    core.run(QueueClear())
    core.run(QueueUndoClear())
    assert [t["entry_id"] for t in core.snapshot["queue"]] == ids_before


def test_queue_clear_undo_while_idle_stays_idle():
    core, host, _dl, _persist = make_core([track(1), track(2)], active=-1)
    core.run(QueueClear())
    core.run(QueueUndoClear())
    wait_idle(core)
    snap = core.snapshot
    assert [t["id"] for t in snap["queue"]] == [1, 2]
    assert snap["active_index"] == -1
    assert snap["mode"] == PlayerState.IDLE
    assert host.loaded == []  # no playback started


def test_queue_clear_undo_while_paused_restores_pause():
    core, _host, _dl, _persist = make_core([track(1)], active=0)
    core.mode = PlayerState.PAUSED
    core.paused_position = 42.0
    core.pause_time = 5.0
    core.run(QueueClear())
    core.run(QueueUndoClear())
    snap = core.snapshot
    assert snap["mode"] == PlayerState.PAUSED
    assert snap["active_index"] == 0
    assert core.paused_position == 42.0  # resume can seek back


def test_undo_clear_without_clear_raises_404():
    core, _host, _dl, _persist = make_core([track(1)])
    with pytest.raises(PlayerError) as e:
        core.run(QueueUndoClear())
    assert e.value.status == 404


def test_undo_clear_invalidated_by_queue_change():
    core, _host, _dl, _persist = make_core([track(1), track(2)], active=0)
    core.run(QueueClear())
    core.run(QueueAdd(meta=track(9)))  # queue changed since clear
    with pytest.raises(PlayerError) as e:
        core.run(QueueUndoClear())
    assert e.value.status == 404
    assert [t["id"] for t in core.snapshot["queue"]] == [9]


def test_undo_clear_is_one_shot():
    core, _host, _dl, _persist = make_core([track(1)], active=0)
    core.run(QueueClear())
    core.run(QueueUndoClear())
    with pytest.raises(PlayerError) as e:
        core.run(QueueUndoClear())
    assert e.value.status == 404


def test_clear_on_empty_queue_preserves_pending_undo():
    """Double-tapping Clear must not destroy the first tap's undo snapshot."""
    core, _host, _dl, _persist = make_core([track(1), track(2)], active=0)
    core.run(QueueClear())
    res = core.run(QueueClear())  # second tap: already empty
    assert res == {"ok": True, "can_undo": True}
    core.run(QueueUndoClear())
    assert [t["id"] for t in core.snapshot["queue"]] == [1, 2]


def test_clear_on_empty_queue_reports_nothing_to_undo():
    core, _host, _dl, _persist = make_core([])
    assert core.run(QueueClear()) == {"ok": True, "can_undo": False}


def test_remove_invalid_index_raises_400():
    core, _host, _dl, _persist = make_core([track(1)])
    with pytest.raises(PlayerError) as e:
        core.run(QueueRemove(index=5))
    assert e.value.status == 400


def test_remove_active_track_stops():
    core, host, _dl, _persist = make_core([track(1), track(2)], active=0)
    core.mode = PlayerState.PLAYING
    res = core.run(QueueRemove(index=0))
    assert res["queue_length"] == 1
    snap = core.snapshot
    assert snap["mode"] == PlayerState.STOPPED
    assert snap["active_index"] == -1
    assert ("stop",) in host.calls


def test_remove_above_active_keeps_index():
    core, _host, _dl, _persist = make_core([track(1), track(2)], active=0)
    core.run(QueueRemove(index=1))
    assert core.snapshot["active_index"] == 0


def test_mark_unavailable_flags_all_copies():
    core, _host, _dl, _persist = make_core([track(1), track(2), track(1)])
    core.run(MarkUnavailable(track_id=1))
    snap = core.snapshot
    assert snap["queue"][0]["unavailable"]
    assert snap["queue"][2]["unavailable"]
    assert not snap["queue"][1].get("unavailable")


def test_play_new_replaces_queue():
    core, host, dl, _persist = make_core([track(9), track(8)], active=1)
    res = core.run(PlayNew(meta=track(1)))
    wait_idle(core)
    assert res["ok"]
    assert res["track"]["id"] == 1
    assert [t["id"] for t in core.snapshot["queue"]] == [1]
    assert dl.cleared == 0
    assert dl.discarded == []
    assert uri(1) in host.loaded


# --- Settings / output ---


def test_set_repeat_persists_and_shuffle_writes_no_setting():
    core, _host, _dl, persist = make_core([track(1, entry_id=1), track(2, entry_id=2)])
    assert core.run(SetRepeat(mode="all")) == {"mode": "all"}
    assert core.run(SetShuffle(enabled=True)) == {"enabled": True}
    assert persist.settings["repeat_mode"] == "all"
    assert "shuffle_enabled" not in persist.settings  # shuffle lives in the queue's entries


def test_volume_match_is_a_trim_in_the_host_and_never_moves_the_level():
    core, host, _dl, persist = make_core([track(1, replay_gain=-6.4), track(2)])
    res = core.run(SetVolumeMatch(enabled=True, baseline=-10))
    assert res == {"enabled": True, "baseline": -10}
    assert persist.settings["volume_match_enabled"] == "true"
    core.run(Resume())
    wait_idle(core)
    assert host.items[0]["trim_db"] == -16.4
    assert host.named("volume") == []


def test_volume_match_is_refused_when_the_host_cannot_trim():
    core, host, _dl, _persist = make_core([track(1)])
    core.host.info = {**host.info(), "features": []}
    with pytest.raises(PlayerError) as e:
        core.run(SetVolumeMatch(enabled=True, baseline=None))
    assert (e.value.status, e.value.code) == (409, "no_trim")


def test_switch_output_stops_and_preserves_the_queue():
    core, host, _dl, _persist = playing([track(1), track(2)], idx=1)
    res = core.run(SwitchOutput(name="headphones"))
    assert res == {"active": "headphones", "responding": True}
    snap = core.snapshot
    assert snap["active_output"] == host.active == "headphones"
    assert snap["mode"] == PlayerState.STOPPED
    assert snap["active_index"] == 1  # queue position preserved
    assert len(host.loaded) == 1  # nothing starts by itself on the new output


def test_an_output_that_is_away_is_not_selected():
    core, host, _dl, _persist = make_core([track(1)], active=0)
    host.refuse["output"] = (503, "output_unavailable")
    with pytest.raises(PlayerError) as e:
        core.run(SwitchOutput(name="headphones"))
    assert e.value.status == 503
    assert core.snapshot["active_output"] == "speakers"


def test_switch_output_unknown_raises_400():
    core, _host, _dl, _persist = make_core([])
    with pytest.raises(PlayerError) as e:
        core.run(SwitchOutput(name="toaster"))
    assert e.value.status == 400


def test_switch_output_same_is_noop():
    core, host, _dl, _persist = make_core([], active=-1)
    assert core.run(SwitchOutput(name="speakers")) == {"active": "speakers"}
    assert host.calls == []


# --- Snapshot integrity ---


def test_snapshot_queue_is_a_copy():
    core, _host, _dl, _persist = make_core([track(1)])
    snap = core.snapshot
    core.run(QueueAdd(meta=track(2)))
    assert len(snap["queue"]) == 1  # old snapshot unaffected


def test_queue_version_bumps_on_mutation():
    core, _host, _dl, _persist = make_core([track(1)])
    v0 = core.snapshot["queue_version"]
    core.run(QueueAdd(meta=track(2)))
    assert core.snapshot["queue_version"] > v0


# --- Shuffle: the queue itself is reordered, OFF restores the order before ---


def rank_key():
    return player.RANK_KEY


def ids(core):
    """The track ids of the published queue, in order."""
    return [t["id"] for t in core.snapshot["queue"]]


@pytest.fixture
def reverse_shuffle(monkeypatch):
    """A known 'random' order: the shuffled part reversed."""
    monkeypatch.setattr(player.random, "shuffle", lambda seq: seq.reverse())


def shuffle_core(n=5, active=2, **kw):
    return make_core([track(i, entry_id=i * 10) for i in range(1, n + 1)], active=active, **kw)


def test_shuffle_round_trip_keeps_the_active_entry_first_then_back_in_place(reverse_shuffle):
    core, _host, _dl, persist = shuffle_core()
    assert core.run(SetShuffle(enabled=True)) == {"enabled": True}
    snap = core.snapshot
    assert ids(core) == [3, 5, 4, 2, 1]  # the active entry on top, the rest in the drawn order
    assert snap["active_index"] == 0
    assert snap["shuffle_enabled"] is True
    assert [t[rank_key()] for t in snap["queue"]] == [2, 4, 3, 1, 0]
    assert core.run(SetShuffle(enabled=False)) == {"enabled": False}
    snap = core.snapshot
    assert ids(core) == [1, 2, 3, 4, 5]
    assert snap["active_index"] == 2  # the same entry, at its old place
    assert snap["shuffle_enabled"] is False
    assert all(rank_key() not in t for t in snap["queue"])  # the remembered order is gone
    assert persist.settings["active_track_index"] == "2"


def test_shuffle_with_no_active_entry_shuffles_the_whole_queue(reverse_shuffle):
    core, _host, _dl, persist = shuffle_core(active=-1)
    core.run(SetShuffle(enabled=True))
    assert ids(core) == [5, 4, 3, 2, 1]
    assert core.snapshot["active_index"] == -1
    core.run(SetShuffle(enabled=False))
    assert ids(core) == [1, 2, 3, 4, 5]
    assert core.snapshot["active_index"] == -1
    assert persist.settings["active_track_index"] == "-1"


def test_shuffle_really_draws_through_random_shuffle():
    core, _host, _dl, _persist = shuffle_core(n=30, active=0)
    core.run(SetShuffle(enabled=True))
    got = ids(core)
    assert got[0] == 1
    assert sorted(got) == list(range(1, 31))
    assert got != list(range(1, 31))  # 29! orders: the identity is a 1 in 8e30 event


def test_a_toggle_sends_nothing_and_keeps_epoch_and_mode(reverse_shuffle):
    core, host, _dl, _persist = playing([track(i) for i in range(1, 6)], idx=2)
    calls = list(host.calls)
    before = core.snapshot
    core.run(SetShuffle(enabled=True))
    core.run(SetShuffle(enabled=False))
    assert host.calls == calls
    assert core.snapshot["epoch"] == before["epoch"]
    assert core.snapshot["mode"] == PlayerState.PLAYING


def test_each_toggle_moves_queue_version_and_saves_queue_then_active_index(reverse_shuffle):
    core, _host, _dl, persist = shuffle_core()
    version = core.snapshot["queue_version"]
    saved = len(persist.saved_queues)
    core.run(SetShuffle(enabled=True))
    assert core.snapshot["queue_version"] == version + 1
    assert len(persist.saved_queues) == saved + 1
    assert [t["id"] for t in persist.saved_queues[-1]] == [3, 5, 4, 2, 1]
    assert persist.settings["active_track_index"] == "0"
    core.run(SetShuffle(enabled=False))
    assert core.snapshot["queue_version"] == version + 2
    assert [t["id"] for t in persist.saved_queues[-1]] == [1, 2, 3, 4, 5]
    assert persist.settings["active_track_index"] == "2"


def test_a_toggle_nudges_the_prefetch(monkeypatch, reverse_shuffle):
    nudges = []
    monkeypatch.setattr(player, "nudge_prefetch", lambda: nudges.append(1))
    core, _host, _dl, _persist = shuffle_core()
    core.run(SetShuffle(enabled=True))
    assert nudges


def test_toggles_are_idempotent(reverse_shuffle):
    core, _host, _dl, persist = shuffle_core()
    assert core.run(SetShuffle(enabled=False)) == {"enabled": False}  # off while off
    assert core.snapshot["queue_version"] == 0
    assert persist.saved_queues == []
    core.run(SetShuffle(enabled=True))
    order, version = ids(core), core.snapshot["queue_version"]
    assert core.run(SetShuffle(enabled=True)) == {"enabled": True}  # on while on: no reshuffle
    assert ids(core) == order
    assert core.snapshot["queue_version"] == version


def test_shuffle_on_an_empty_queue_changes_nothing():
    core, _host, _dl, persist = make_core([])
    assert core.run(SetShuffle(enabled=True)) == {"enabled": False}
    assert core.snapshot["shuffle_enabled"] is False
    assert core.snapshot["queue_version"] == 0
    assert persist.saved_queues == []


def test_a_queue_of_one_can_be_shuffled():
    core, _host, _dl, _persist = make_core([track(1, entry_id=10)], active=0)
    assert core.run(SetShuffle(enabled=True)) == {"enabled": True}
    assert core.snapshot["shuffle_enabled"] is True
    assert core.snapshot["queue"][0][rank_key()] == 0


def test_add_while_shuffled_goes_to_the_end_of_both_orders(reverse_shuffle):
    core, _host, _dl, persist = shuffle_core(n=4, active=1)
    core.run(SetShuffle(enabled=True))
    assert ids(core) == [2, 4, 3, 1]
    core.run(QueueAdd(meta=track(9, entry_id=999)))
    core.run(QueueAddBulk(tracks=[track(7), track(8)], play=False))  # a continuation too
    assert ids(core) == [2, 4, 3, 1, 9, 7, 8]
    assert [t[rank_key()] for t in core.snapshot["queue"]][-3:] == [4, 5, 6]
    assert [t["id"] for t in persist.saved_queues[-1]] == [2, 4, 3, 1, 9, 7, 8]
    core.run(SetShuffle(enabled=False))
    assert ids(core) == [1, 2, 3, 4, 9, 7, 8]  # the added ones after the original, as added
    assert core.snapshot["active_index"] == 1


def test_a_bulk_continuation_batch_appends_while_shuffled(reverse_shuffle):
    core, _host, _dl, _persist = make_core([])
    first = core.run(QueueAddBulk(tracks=[track(1), track(2), track(3)], play=False))
    core.run(SetShuffle(enabled=True))
    core.run(QueueAddBulk(tracks=[track(4), track(5)], play=False, continues=first["bulk"]))
    assert ids(core)[-2:] == [4, 5]
    core.run(SetShuffle(enabled=False))
    assert ids(core) == [1, 2, 3, 4, 5]


def test_remove_while_shuffled_leaves_both_orders(reverse_shuffle):
    core, _host, _dl, _persist = shuffle_core(n=5, active=0)
    core.run(SetShuffle(enabled=True))
    assert ids(core) == [1, 5, 4, 3, 2]
    core.run(QueueRemove(entry_id=40))  # track 4
    assert ids(core) == [1, 5, 3, 2]
    core.run(SetShuffle(enabled=False))
    assert ids(core) == [1, 2, 3, 5]
    assert core.snapshot["active_index"] == 0


def test_removing_the_last_entry_ends_shuffle():
    core, _host, _dl, _persist = make_core([track(1, entry_id=10)], active=-1)
    core.run(SetShuffle(enabled=True))
    assert core.snapshot["shuffle_enabled"] is True
    core.run(QueueRemove(entry_id=10))
    assert core.snapshot["shuffle_enabled"] is False
    assert core.run(SetShuffle(enabled=False)) == {"enabled": False}
    core.run(QueueAdd(meta=track(2)))
    assert rank_key() not in core.snapshot["queue"][0]


def test_play_new_ends_shuffle_and_drops_the_remembered_order(reverse_shuffle):
    core, _host, _dl, _persist = shuffle_core()
    core.run(SetShuffle(enabled=True))
    core.run(PlayNew(meta=track(9)))
    wait_idle(core)
    assert core.snapshot["shuffle_enabled"] is False
    assert ids(core) == [9]
    assert rank_key() not in core.snapshot["queue"][0]


def test_a_bulk_replace_with_play_ends_shuffle(reverse_shuffle):
    core, _host, _dl, _persist = shuffle_core()
    core.run(SetShuffle(enabled=True))
    core.run(QueueAddBulk(tracks=[track(7), track(8)], play=True))
    wait_idle(core)
    assert core.snapshot["shuffle_enabled"] is False
    assert ids(core) == [7, 8]  # in the order given
    assert all(rank_key() not in t for t in core.snapshot["queue"])
    core.run(QueueAdd(meta=track(9)))  # no rank on a plain queue
    assert rank_key() not in core.snapshot["queue"][-1]


def test_clear_ends_shuffle_and_undo_brings_the_shuffled_queue_back(reverse_shuffle):
    core, _host, _dl, _persist = shuffle_core()
    core.run(SetShuffle(enabled=True))
    shuffled = ids(core)
    core.run(QueueClear())
    assert core.snapshot["shuffle_enabled"] is False
    assert core.snapshot["queue"] == []
    core.run(QueueUndoClear())
    assert core.snapshot["shuffle_enabled"] is True
    assert ids(core) == shuffled
    core.run(SetShuffle(enabled=False))  # the remembered order came back with it
    assert ids(core) == [1, 2, 3, 4, 5]


def test_undo_of_a_clear_made_while_off_stays_off():
    core, _host, _dl, _persist = shuffle_core()
    core.run(QueueClear())
    core.run(QueueUndoClear())
    assert core.snapshot["shuffle_enabled"] is False
    assert ids(core) == [1, 2, 3, 4, 5]


def test_a_toggle_drops_a_pending_clear_undo(reverse_shuffle):
    core, _host, _dl, _persist = shuffle_core()
    core.run(QueueClear())
    core.run(QueueAdd(meta=track(9)))
    core.run(SetShuffle(enabled=True))
    with pytest.raises(PlayerError) as e:
        core.run(QueueUndoClear())
    assert e.value.status == 404


def test_a_client_supplied_rank_is_discarded(reverse_shuffle):
    core, _host, _dl, _persist = make_core([])
    core.run(QueueAdd(meta=track(1, **{rank_key(): 0})))
    assert rank_key() not in core.snapshot["queue"][0]  # shuffle off: no rank at all
    core.run(QueueAddBulk(tracks=[track(2, **{rank_key(): 7})], play=False))
    assert rank_key() not in core.snapshot["queue"][1]
    core.run(SetShuffle(enabled=True))
    core.run(QueueAdd(meta=track(3, **{rank_key(): 0})))  # shuffled: the core's own rank
    core.run(QueueAddBulk(tracks=[track(4, **{rank_key(): 0})], play=False))
    assert [t[rank_key()] for t in core.snapshot["queue"] if t["id"] in (3, 4)] == [2, 3]
    core.run(PlayNew(meta=track(5, **{rank_key(): 0})))
    wait_idle(core)
    assert rank_key() not in core.snapshot["queue"][0]


def test_an_entry_of_a_published_snapshot_never_gains_or_loses_a_key(reverse_shuffle):
    """A request thread may be encoding the entry dicts of the last snapshot: a toggle swaps in
    new dicts and never edits the old ones."""
    core, _host, _dl, _persist = shuffle_core()
    held = core.snapshot["queue"]
    keys = [set(t) for t in held]
    core.run(SetShuffle(enabled=True))
    mid = core.snapshot["queue"]
    mid_keys = [set(t) for t in mid]
    core.run(SetShuffle(enabled=False))
    assert [set(t) for t in held] == keys
    assert [set(t) for t in mid] == mid_keys


def test_a_toggle_during_a_loads_fetch_stage_still_loads_the_same_track(reverse_shuffle):
    core, host, dl, _persist = shuffle_core(hold_downloads=True)
    core.run(QueuePlay(index=2))
    assert core.snapshot["mode"] == PlayerState.LOADING
    epoch = core.snapshot["epoch"]
    core.run(SetShuffle(enabled=True))
    assert core.snapshot["epoch"] == epoch  # the in-flight load stays valid
    assert core.snapshot["active_index"] == 0
    dl.release()
    wait_idle(core)
    assert uri(3) in host.loaded
    assert core.snapshot["mode"] == PlayerState.LOADING
    assert core.snapshot["loading_stage"] == "host"


def test_play_with_no_target_resumes_the_active_entry_after_a_toggle(reverse_shuffle):
    core, host, _dl, _persist = shuffle_core()
    core.run(SetShuffle(enabled=True))
    core.run(QueuePlay())  # reads the saved active_track_index
    wait_idle(core)
    assert core.snapshot["active_index"] == 0
    assert uri(3) in host.loaded


def test_next_and_prev_are_the_neighbours_of_the_shuffled_queue(reverse_shuffle):
    core, _host, _dl, _persist = shuffle_core()
    core.run(SetShuffle(enabled=True))  # [3, 5, 4, 2, 1]
    core.run(Next())
    wait_idle(core)
    assert core.snapshot["queue"][core.snapshot["active_index"]]["id"] == 5
    core.run(Prev())
    wait_idle(core)
    assert core.snapshot["queue"][core.snapshot["active_index"]]["id"] == 3


def test_next_with_no_active_entry_starts_the_top_of_a_shuffled_queue(reverse_shuffle):
    core, _host, _dl, _persist = shuffle_core(active=-1)
    core.run(SetShuffle(enabled=True))
    core.run(Next())
    wait_idle(core)
    assert core.snapshot["active_index"] == 0
    assert core.snapshot["queue"][0]["id"] == 5


def test_repeat_all_wraps_to_the_top_of_the_shuffled_queue(reverse_shuffle):
    core, _host, _dl, _persist = shuffle_core(n=3, active=1)
    core.run(SetShuffle(enabled=True))  # [2, 3, 1]
    core.run(SetRepeat(mode="all"))
    core.run(QueuePlay(index=2))
    wait_idle(core)
    assert core.snapshot["next_index"] == 0


# restart: the queue as saved, back through JSON, then the start's seeding


def restart(queue):
    restored = json.loads(json.dumps(queue))
    player.seed_entry_ids(restored)
    return restored


def test_a_restart_keeps_shuffle_on_and_off_still_restores_the_order(reverse_shuffle):
    core, _host, _dl, persist = shuffle_core()
    core.run(SetShuffle(enabled=True))
    saved = persist.saved_queues[-1]
    restored = restart(saved)
    core2, _h, _d, _p = make_core([], active=int(persist.settings["active_track_index"]))
    core2.queue = restored
    core2.shuffle_enabled = player.seed_shuffle(restored)
    core2._publish()
    assert core2.snapshot["shuffle_enabled"] is True
    assert ids(core2) == [3, 5, 4, 2, 1]
    assert core2.snapshot["mode"] == PlayerState.IDLE
    core2.run(SetShuffle(enabled=False))
    assert ids(core2) == [1, 2, 3, 4, 5]
    assert core2.snapshot["active_index"] == 2


def test_start_derives_shuffle_from_the_restored_queue(monkeypatch):
    """player.start itself: the queue's ranks make shuffle read on, and nothing is fetched."""
    monkeypatch.setattr(player, "core", player.core)
    monkeypatch.setattr(player, "downloads", player.downloads)
    for loop in ("_watch_loop", "_status_loop", "_prefetch_loop"):
        monkeypatch.setattr(player, loop, lambda: None)

    class Core(player.PlayerCore):
        def __init__(self, **kw):
            super().__init__(persist=FakePersist(), **kw)

    monkeypatch.setattr(player, "PlayerCore", Core)
    player.start([track(1), track(2)], 0, "off", False, 0)
    wait_idle(player.core)
    assert player.core.snapshot["shuffle_enabled"] is False
    ranked = [track(2, entry_id=2, **{rank_key(): 1}), track(1, entry_id=1, **{rank_key(): 0})]
    player.start(ranked, 0, "off", False, 0)
    wait_idle(player.core)
    assert player.core.snapshot["shuffle_enabled"] is True
    assert player.core.snapshot["mode"] == PlayerState.IDLE
    assert player.core.run(SetShuffle(enabled=False)) == {"enabled": False}
    assert ids(player.core) == [1, 2]


def test_seed_shuffle_without_ranks_is_off_and_drops_stray_keys():
    queue = [track(1, **{rank_key(): "x"}), track(2, **{rank_key(): True}), track(3)]
    assert player.seed_shuffle(queue) is False
    assert all(rank_key() not in t for t in queue)
    assert player.seed_shuffle([]) is False


def test_seed_shuffle_makes_a_partly_ranked_queue_whole():
    queue = [track(1, **{rank_key(): 1}), track(2), track(3, **{rank_key(): 0}), track(4)]
    assert player.seed_shuffle(queue) is True
    assert [t[rank_key()] for t in queue] == [1, 2, 0, 3]  # the strays after the highest, in order
