# SPDX-License-Identifier: MIT
"""Queue entry identity + slim status.

Entry ids give queue entries a stable address so remove/play-at can't hit the
wrong track when the queue shifts between render and click. build_status is
the slim payload shared by GET /api/player/status and the SSE stream.
"""

import pytest

from zeeflow_player.player import (
    PlayerError,
    PlayNew,
    QueueAdd,
    QueueAddBulk,
    QueuePlay,
    QueueRemove,
    build_status,
    seed_entry_ids,
)
from zeeflow_player.state import PlayerState

from .fakes import wait_idle
from .test_core import make_core, track

# --- seed_entry_ids (restored queues) ---


def test_seed_stamps_missing_ids():
    q = [track(1), track(2), track(3)]
    next_id = seed_entry_ids(q)
    assert [t["entry_id"] for t in q] == [1, 2, 3]
    assert next_id == 4


def test_seed_preserves_existing_ids_and_continues_after_max():
    q = [track(1, entry_id=7), track(2), track(3, entry_id=12)]
    next_id = seed_entry_ids(q)
    assert q[0]["entry_id"] == 7
    assert q[2]["entry_id"] == 12
    assert q[1]["entry_id"] == 13  # stamped past the max
    assert next_id == 14


# --- stamping on the add paths ---


def test_queue_add_stamps_unique_ids():
    core, _host, _dl, _persist = make_core([])
    core.run(QueueAdd(meta=track(10)))
    core.run(QueueAdd(meta=track(11)))
    ids = [t["entry_id"] for t in core.snapshot["queue"]]
    assert len(ids) == len(set(ids)) == 2


def test_bulk_add_stamps_every_track_and_ignores_client_ids():
    core, _host, _dl, _persist = make_core([])
    # A client must not be able to smuggle in a colliding entry_id
    tracks = [track(1, entry_id=999), track(2, entry_id=999)]
    core.run(QueueAddBulk(tracks=tracks, play=False))
    ids = [t["entry_id"] for t in core.snapshot["queue"]]
    assert len(set(ids)) == 2
    assert 999 not in ids or ids.count(999) <= 1  # overwritten, no collision


def test_play_new_stamps():
    core, _host, _dl, _persist = make_core([])
    core.run(PlayNew(meta=track(5)))
    wait_idle(core)
    assert isinstance(core.snapshot["queue"][0]["entry_id"], int)


def test_same_track_twice_gets_distinct_entries():
    core, _host, _dl, _persist = make_core([])
    core.run(QueueAdd(meta=track(42)))
    core.run(QueueAdd(meta=track(42)))
    q = core.snapshot["queue"]
    assert q[0]["id"] == q[1]["id"] == 42
    assert q[0]["entry_id"] != q[1]["entry_id"]


# --- addressing by entry id ---


def test_remove_by_entry_id_removes_the_right_track():
    core, _host, _dl, _persist = make_core([])
    for i in (1, 2, 3):
        core.run(QueueAdd(meta=track(i)))
    target = core.snapshot["queue"][1]["entry_id"]
    core.run(QueueRemove(entry_id=target))
    assert [t["id"] for t in core.snapshot["queue"]] == [1, 3]


def test_remove_by_stale_entry_id_is_404():
    core, _host, _dl, _persist = make_core([])
    core.run(QueueAdd(meta=track(1)))
    with pytest.raises(PlayerError) as e:
        core.run(QueueRemove(entry_id=99999))
    assert e.value.status == 404
    assert len(core.snapshot["queue"]) == 1  # nothing removed


def test_remove_by_entry_id_survives_concurrent_shift():
    """the client rendered entry X at index 2, another actor
    removed index 0 — removing by entry id still hits X, not its neighbor."""
    core, _host, _dl, _persist = make_core([])
    for i in (1, 2, 3):
        core.run(QueueAdd(meta=track(i)))
    target = core.snapshot["queue"][2]["entry_id"]  # track 3
    first = core.snapshot["queue"][0]["entry_id"]
    core.run(QueueRemove(entry_id=first))  # someone else edits first
    core.run(QueueRemove(entry_id=target))
    assert [t["id"] for t in core.snapshot["queue"]] == [2]


def test_queue_play_by_entry_id():
    core, _host, _dl, _persist = make_core([])
    for i in (1, 2, 3):
        core.run(QueueAdd(meta=track(i)))
    target = core.snapshot["queue"][2]["entry_id"]
    core.run(QueuePlay(entry_id=target))
    wait_idle(core)
    assert core.snapshot["active_index"] == 2
    assert core.snapshot["mode"] == PlayerState.LOADING


def test_queue_play_by_stale_entry_id_is_404():
    core, _host, _dl, _persist = make_core([])
    core.run(QueueAdd(meta=track(1)))
    with pytest.raises(PlayerError) as e:
        core.run(QueuePlay(entry_id=424242))
    assert e.value.status == 404


# --- build_status (slim payload for /api/player/status + SSE) ---


def test_build_status_is_slim_and_versioned():
    ui = {
        "state": "2",
        "volume": "-13",
        "position": 4.2,
        "length": 200.0,
        "current_track": {"id": 1, "entry_id": 3},
        "track_index": 0,
    }
    snap = {"queue": [{"id": 1, "entry_id": 3}, {"id": 2}], "queue_version": 17, "active_index": 0}
    s = build_status(ui, snap)
    assert s["queue_length"] == 2
    assert s["queue_version"] == 17
    assert "queue_tracks" not in s
    assert "queue" not in s
    assert s["current_track"]["entry_id"] == 3  # identity rides current_track


def test_build_status_does_not_mutate_ui_dict():
    ui = {"state": "0"}
    snap = {"queue": [], "queue_version": 0, "active_index": -1}
    build_status(ui, snap)
    assert ui == {"state": "0"}
