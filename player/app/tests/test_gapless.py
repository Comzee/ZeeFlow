# SPDX-License-Identifier: MIT
"""Gapless: while a track plays, the core keeps the entry after it queued on the host, so the
host runs into it with no stop in between, and the core follows the host moving on by itself."""

import pytest

from zeeflow_player import player
from zeeflow_player.host import HostClient
from zeeflow_player.player import (
    Next,
    Pause,
    PlayerCore,
    Prev,
    QueueAdd,
    QueueClear,
    QueuePlay,
    QueueRemove,
    QueueUndoClear,
    SetRepeat,
    SetShuffle,
    SetVolumeMatch,
    Stop,
    _SyncNext,
)
from zeeflow_player.state import PlayerState

from .fake_host import FakeHost
from .fakes import FakeDownloads, FakePersist, follow, wait_idle


def uri(track_id):
    return player.stream_uri(track_id)


def track(i, **kw):
    return {"id": i, "name": f"Track {i}", "duration": 200, **kw}


@pytest.fixture
def rig(monkeypatch):
    """A core on the fake host; `play(n)` loads and confirms, `poll()` follows the host."""

    class Rig:
        pass

    r = Rig()
    r.host = FakeHost()
    client = HostClient(r.host.url)
    client.info = r.host.info()
    client.refresh()
    r.dl = FakeDownloads()
    r.core = PlayerCore(host=client, downloads=r.dl, persist=FakePersist())
    monkeypatch.setattr(player, "core", r.core)

    def setup(tracks, cached=()):
        r.core.queue = [track(i) for i in tracks]
        player.seed_entry_ids(r.core.queue)
        r.dl.cached |= set(cached)
        r.core._publish()
        r.core.start()

    def play(idx=0):
        r.core.run(QueuePlay(index=idx))
        wait_idle(r.core)
        r.host.starts()
        snap = r.poll()
        assert snap["mode"] == PlayerState.PLAYING
        return snap

    r.setup, r.poll, r.play = setup, lambda: follow(r.core), play
    yield r
    r.host.close()


# --- queueing the next entry ---


def test_an_uncached_next_is_queued_when_the_prefetch_has_it(rig):
    rig.setup([1, 2], cached={1})
    rig.play(0)
    assert rig.host.queued == []  # the listener would answer 404: never queued uncached
    rig.dl.cached.add(2)
    rig.core.run(_SyncNext())
    assert rig.host.queued == [uri(2)]


def test_the_prefetch_pass_tells_the_core_when_the_next_is_cached(rig, monkeypatch):
    rig.setup([1, 2], cached={1})
    rig.play(0)
    monkeypatch.setattr(player, "downloads", rig.dl)
    player._prefetch_pass()
    wait_idle(rig.core)
    assert rig.host.queued == [uri(2)]


def test_end_of_queue_queues_nothing(rig):
    rig.setup([1, 2], cached={1, 2})
    rig.play(1)
    assert rig.host.queued == []


# --- the output moves on by itself ---


def test_repeat_one_queues_the_same_track_and_follows_it(rig):
    rig.setup([1, 2], cached={1, 2})
    rig.core.run(SetRepeat(mode="one"))
    rig.play(0)
    assert rig.host.queued == [uri(1)]
    rig.host.ends()
    snap = rig.poll()
    assert snap["active_index"] == 0
    assert rig.host.queued == [uri(1)]
    assert len(rig.host.loaded) == 1


def test_repeat_all_queues_the_top_after_the_last_track(rig, monkeypatch):
    rig.setup([1, 2, 3], cached={1, 3})
    rig.core.run(SetRepeat(mode="all"))
    rig.play(2)
    assert rig.core.snapshot["next_index"] == 0
    assert rig.host.queued == [uri(1)]
    rig.host.ends()
    assert rig.poll()["active_index"] == 0


def test_shuffle_queues_the_new_neighbour_and_next_goes_to_the_same_entry(rig, monkeypatch):
    rig.setup([1, 2, 3, 4], cached={1, 2, 3, 4})
    monkeypatch.setattr(player.random, "shuffle", lambda seq: seq.reverse())
    rig.play(0)
    rig.core.run(SetShuffle(enabled=True))  # [1, 4, 3, 2]
    assert rig.core.snapshot["next_index"] == 1
    assert rig.host.queued == [uri(4)]
    rig.core.run(Next())
    wait_idle(rig.core)
    assert rig.core.snapshot["active_index"] == 1  # the entry the output had queued
    assert rig.core.snapshot["queue"][1]["id"] == 4


def test_the_prefetch_fetches_the_new_neighbour_after_a_shuffle(rig, monkeypatch):
    rig.setup([1, 2, 3, 4], cached={1})
    monkeypatch.setattr(player.random, "shuffle", lambda seq: seq.reverse())
    rig.play(0)
    rig.core.run(SetShuffle(enabled=True))  # [1, 4, 3, 2]
    monkeypatch.setattr(player, "downloads", rig.dl)
    fetched = []
    real = rig.dl.ensure
    rig.dl.ensure = lambda meta: (fetched.append(meta["id"]), real(meta))
    player._prefetch_pass()
    wait_idle(rig.core)
    assert 4 in fetched
    assert 2 not in fetched
    assert rig.host.queued == [uri(4)]
    assert 4 in rig.dl.protected


def test_the_output_moving_on_by_itself_after_a_toggle_follows_the_queued_entry(rig, monkeypatch):
    rig.setup([1, 2, 3, 4], cached={1, 2, 3, 4})
    monkeypatch.setattr(player.random, "shuffle", lambda seq: seq.reverse())
    rig.play(0)
    rig.core.run(SetShuffle(enabled=True))  # [1, 4, 3, 2]
    rig.host.ends()
    snap = rig.poll()
    assert snap["queue"][snap["active_index"]]["id"] == 4
    assert len(rig.host.loaded) == 1  # no reload: the output moved by itself
    assert rig.host.queued == [uri(3)]


def test_a_toggle_that_keeps_the_neighbour_sends_nothing(rig, monkeypatch):
    rig.setup([1, 2], cached={1, 2})
    rig.play(0)
    mark = len(rig.host.calls)
    rig.core.run(SetShuffle(enabled=True))  # [1, 2]: the same neighbour
    rig.core.run(SetShuffle(enabled=False))
    assert rig.host.calls[mark:] == []
    assert rig.host.queued == [uri(2)]


def test_a_toggle_protects_the_new_window_before_the_sync_checks_the_cache(rig, monkeypatch):
    rig.setup([1, 2, 3], cached={1, 2, 3})
    monkeypatch.setattr(player.random, "shuffle", lambda seq: seq.reverse())
    rig.play(0)
    seen = []
    real = rig.dl.is_downloaded
    rig.dl.is_downloaded = lambda tid: (seen.append((tid, set(rig.dl.protected))), real(tid))[1]
    rig.core.run(SetShuffle(enabled=True))  # [1, 3, 2]
    assert [protected for tid, protected in seen if tid == 3]
    assert all(3 in protected for tid, protected in seen if tid == 3)


def test_a_toggles_prefetch_nudge_comes_after_the_new_snapshot(rig, monkeypatch):
    rig.setup([1, 2, 3], cached={1, 2, 3})
    monkeypatch.setattr(player.random, "shuffle", lambda seq: seq.reverse())
    rig.play(0)
    seen = []
    monkeypatch.setattr(
        player, "nudge_prefetch", lambda: seen.append([t["id"] for t in rig.core.snapshot["queue"]])
    )
    rig.core.run(SetShuffle(enabled=True))
    assert seen
    assert all(order == [1, 3, 2] for order in seen)


# --- every change keeps the queued entry in step ---


def test_toggling_shuffle_replaces_the_queued_entry(rig, monkeypatch):
    rig.setup([1, 2, 3, 4], cached={1, 2, 3, 4})
    rig.play(0)
    assert rig.host.queued == [uri(2)]
    monkeypatch.setattr(player.random, "shuffle", lambda seq: seq.reverse())
    rig.core.run(SetShuffle(enabled=True))
    assert rig.host.queued == [uri(4)]
    rig.core.run(SetShuffle(enabled=False))
    assert rig.host.queued == [uri(2)]
    assert len(rig.host.loaded) == 1  # the playing track stays


def test_repeat_change_at_the_last_track(rig):
    rig.setup([1, 2], cached={1, 2})
    rig.play(1)
    assert rig.host.queued == []
    rig.core.run(SetRepeat(mode="all"))
    assert rig.host.queued == [uri(1)]
    rig.core.run(SetRepeat(mode="off"))
    assert rig.host.queued == []


def test_removing_the_queued_entry_replaces_it(rig):
    rig.setup([1, 2, 3], cached={1, 2, 3})
    rig.play(0)
    entry2 = rig.core.snapshot["queue"][1]["entry_id"]
    rig.core.run(QueueRemove(entry_id=entry2))
    assert rig.host.queued == [uri(3)]


def test_adding_at_the_end_of_the_last_track_queues_it_once_cached(rig):
    rig.setup([1], cached={1})
    rig.play(0)
    rig.core.run(QueueAdd(meta=track(9)))
    assert rig.host.queued == []
    rig.dl.cached.add(9)
    rig.core.run(_SyncNext())
    assert rig.host.queued == [uri(9)]
    mark = len(rig.host.calls)
    rig.core.run(_SyncNext())  # idempotent
    assert rig.host.calls[mark:] == []


def test_pause_keeps_the_queued_entry(rig):
    rig.setup([1, 2], cached={1, 2})
    rig.play(0)
    mark = len(rig.host.calls)
    rig.core.run(Pause())
    assert rig.host.queued == [uri(2)]
    assert rig.host.calls[mark:] == [("pause",)]


def test_a_jump_to_an_uncached_track_clears_the_queued_entry_at_once(rig):
    """The fetch can take seconds while the old track plays on: the output must not move to the
    old queued entry meanwhile."""
    rig.setup([1, 2, 3], cached={1, 2})
    rig.dl.hold = True
    rig.play(0)
    assert rig.host.queued == [uri(2)]
    rig.core.run(QueuePlay(index=2))
    assert rig.core.snapshot["loading_stage"] == "fetch"
    assert rig.host.state == "playing"
    assert rig.host.queued == []  # the old track plays on, nothing after it


def test_play_window_adds_the_next_entry_when_it_is_elsewhere():
    assert player.play_window(0, 1, 5) == [0, 1]
    assert player.play_window(4, 0, 5) == [4, 0]
    assert player.play_window(1, 3, 5) == [1, 3]
    assert player.play_window(1, 1, 5) == [1, 2]  # repeat one: the neighbour, for Next
    assert player.play_window(2, None, 5) == [2, 3]
    assert player.play_window(-1, None, 5) == []


def test_the_next_entry_is_queued_only_once_the_host_plays(rig):
    rig.setup([1, 2, 3], cached={1, 2})
    rig.core.run(QueuePlay(index=0))
    wait_idle(rig.core)
    assert rig.core.snapshot["mode"] == PlayerState.LOADING
    assert rig.host.queued == []
    rig.host.starts()
    rig.poll()
    assert rig.host.queued == [uri(2)]


def test_the_core_follows_the_host_moving_on_with_no_command_for_it(rig):
    rig.setup([1, 2, 3], cached={1, 2, 3})
    rig.play(0)
    mark = len(rig.host.calls)
    rig.host.ends()
    snap = rig.poll()
    assert (snap["active_index"], snap["mode"]) == (1, PlayerState.PLAYING)
    assert rig.host.calls[mark:] == [("queue", [uri(2), uri(3)])]  # only the list moves on
    assert rig.core.persist.settings["active_track_index"] == "1"
    rig.poll()
    assert len(rig.host.calls) == mark + 1  # nothing new
    ui = player.make_ui_state(rig.core.snapshot, rig.core.host)
    assert (ui["current_track"]["id"], ui["state"]) == (2, "2")


def test_a_whole_album_plays_through_with_one_load(rig):
    rig.setup([1, 2, 3, 4], cached={1, 2, 3, 4})
    rig.play(0)
    for expected in (1, 2, 3):
        rig.host.ends()
        assert rig.poll()["active_index"] == expected
    rig.host.ends()
    assert rig.poll()["mode"] == PlayerState.IDLE
    assert rig.host.loaded == [uri(1)]
    assert rig.host.named("stop") == []


def test_volume_match_replaces_the_queued_next_by_one_with_its_trim(rig):
    rig.setup([1, 2], cached={1, 2})
    rig.core.queue[1]["replay_gain"] = -7.0
    rig.play(0)
    assert "trim_db" not in rig.host.items[1]
    rig.core.run(SetVolumeMatch(enabled=True, baseline=None))
    assert rig.host.queued == [uri(2)]  # gapless goes on
    assert rig.host.items[1]["trim_db"] == -7.0
    assert len(rig.host.loaded) == 1  # the playing track is left alone
    rig.core.run(SetVolumeMatch(enabled=False, baseline=None))
    assert "trim_db" not in rig.host.items[1]


def test_next_loads_the_item_the_host_already_holds(rig):
    rig.setup([1, 2, 3], cached={1, 2, 3})
    rig.play(0)
    held = rig.host.items[1]["item_id"]
    rig.core.run(Next())
    assert rig.host.current == held
    rig.host.starts()
    rig.poll()
    assert rig.host.queued == [uri(3)]
    rig.core.run(Prev())
    assert rig.host.loaded[-1] == uri(1)
    assert rig.host.current != held


def test_stop_and_clear_send_no_new_list(rig):
    rig.setup([1, 2], cached={1, 2})
    rig.play(0)
    rig.core.run(Stop())
    assert rig.host.calls[-1] == ("stop",)
    rig.poll()
    rig.core.run(QueueClear())
    assert {c[0] for c in rig.host.calls[-2:]} == {"stop"}


def test_the_queue_changing_under_the_boundary_loads_the_right_next(rig):
    """The host moved to the old queued entry just before the core replaced it."""
    rig.setup([1, 2, 3], cached={1, 2, 3})
    rig.play(0)
    rig.host.ends()  # the host is already on track 2...
    entry2 = rig.core.snapshot["queue"][1]["entry_id"]
    rig.core.run(QueueRemove(entry_id=entry2))  # ...when the user removes it
    snap = rig.poll()
    assert snap["queue"][snap["active_index"]]["id"] == 3
    assert rig.host.loaded[-1] == uri(3)


def test_a_next_that_is_already_on_its_way_out_is_left_alone(rig, monkeypatch):
    rig.setup([1, 2, 3], cached={1, 2, 3})
    rig.play(0)
    rig.host.refuse["queue"] = (409, "too_late")
    entry2 = rig.core.snapshot["queue"][1]["entry_id"]
    rig.core.run(QueueRemove(entry_id=entry2))
    assert rig.core.snapshot["host_fault"] is None
    assert 2 in rig.dl.protected  # the host may still fetch it
    rig.host.ends()
    snap = rig.poll()
    assert snap["queue"][snap["active_index"]]["id"] == 3


def test_a_next_that_cannot_be_played_is_skipped(rig):
    rig.setup([1, 2, 3], cached={1, 2, 3})
    rig.play(0)
    rig.host.fails("bad_audio", next_one=True)
    snap = rig.poll()
    assert [bool(t.get("unavailable")) for t in snap["queue"]] == [False, True, False]
    assert snap["active_index"] == 2
    assert rig.host.loaded[-1] == uri(3)


def test_undo_of_a_clear_while_paused_queues_nothing(rig):
    rig.setup([1, 2], cached={1, 2})
    rig.play(0)
    rig.core.run(Pause())
    rig.core.run(QueueClear())
    rig.dl.cached |= {1, 2}
    mark = len(rig.host.calls)
    rig.core.run(QueueUndoClear())
    assert rig.core.snapshot["mode"] == PlayerState.PAUSED
    assert rig.host.calls[mark:] == []
