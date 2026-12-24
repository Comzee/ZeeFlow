# SPDX-License-Identifier: MIT
"""Play All / Add All of a big collection under the gate's 64 KiB body cap: core/api.js
splits it into ordered batches, the first carrying `play`; each batch is a request the gate and
the core accept. The JavaScript runs under node when it is installed; the server half
always runs."""

import json
import shutil
import subprocess
from pathlib import Path

import pytest

from zeeflow_player import app as app_module
from zeeflow_player.web import MAX_BODY

API_JS = Path(app_module.STATIC) / "core" / "api.js"


def big_track(i: int) -> dict:
    return {
        "id": 100000 + i,
        "name": f"A fairly long track title number {i} (Remastered Deluxe Edition)",
        "artist": "Some Artist, Another Artist, A Third Featured Artist",
        "album": f"An Album With A Long Name, Volume {i % 7}",
        "duration": 245,
        "album_art": f"https://resources.tidal.com/images/{'ab12' * 8}/{i}/640x640.jpg",
        "replay_gain": -7.3,
        "quality": "HI_RES_LOSSLESS",
        "explicit": False,
        "artist_id": 1234567,
        "album_id": 7654321,
    }


TRACKS = [big_track(i) for i in range(400)]


def test_the_whole_collection_is_over_the_cap():
    body = json.dumps({"tracks": TRACKS, "play": True}).encode()
    assert len(body) > MAX_BODY


@pytest.mark.skipif(shutil.which("node") is None, reason="needs node")
def test_batches_keep_order_fit_the_cap_and_play_once(tmp_path):
    script = tmp_path / "run.mjs"
    script.write_text(
        f"import {{ bulkBatches }} from {json.dumps(API_JS.as_uri())};\n"
        "import { readFileSync } from 'node:fs';\n"
        "const tracks = JSON.parse(readFileSync(process.argv[2], 'utf8'));\n"
        "const batches = bulkBatches(tracks);\n"
        "const bodies = batches.map((b, i) => JSON.stringify({ tracks: b, play: i === 0 }));\n"
        "console.log(JSON.stringify(bodies));\n"
    )
    data = tmp_path / "tracks.json"
    data.write_text(json.dumps(TRACKS))
    out = subprocess.run(
        ["node", str(script), str(data)], capture_output=True, text=True, check=True
    ).stdout
    bodies = [json.loads(b) for b in json.loads(out)]
    assert len(bodies) > 1
    assert all(len(json.dumps(b).encode()) <= MAX_BODY for b in bodies)
    assert [t["id"] for b in bodies for t in b["tracks"]] == [t["id"] for t in TRACKS]
    assert [b["play"] for b in bodies] == [True] + [False] * (len(bodies) - 1)


def test_queue_add_bulk_sends_play_only_with_the_first_batch():
    src = API_JS.read_text()
    assert "i === 0 ? { tracks: batches[i], play }" in src
    assert "play: false, continues: bulk" in src


# --- the core: continuation batches only onto the queue their first batch made ---------------


def _core():
    from zeeflow_player import player

    from .fakes import FakeDownloads
    from .test_prefetch import make

    return player, make([], -1, FakeDownloads())


def _t(i):
    return {"id": i, "name": f"t{i}"}


def test_continuation_batches_append_in_order():
    player, core = _core()
    first = core.run(player.QueueAddBulk(tracks=[_t(1), _t(2)], play=False))
    core.run(player.QueueAddBulk(tracks=[_t(3)], play=False, continues=first["bulk"]))
    assert [t["id"] for t in core.snapshot["queue"]] == [1, 2, 3]


@pytest.mark.parametrize("superseder", ["play_all", "add_all", "clear", "play_new"])
def test_a_superseded_bulk_is_refused(superseder):
    player, core = _core()
    old = core.run(player.QueueAddBulk(tracks=[_t(1), _t(2)], play=False))
    if superseder == "play_all":
        core.run(player.QueueAddBulk(tracks=[_t(10)], play=True))
    elif superseder == "add_all":
        core.run(player.QueueAddBulk(tracks=[_t(10)], play=False))
    elif superseder == "clear":
        core.run(player.QueueClear())
    else:
        core.run(player.PlayNew(meta=_t(10)))
    before = [t["id"] for t in core.snapshot["queue"]]
    with pytest.raises(player.PlayerError) as e:
        core.run(player.QueueAddBulk(tracks=[_t(3)], play=False, continues=old["bulk"]))
    assert e.value.status == 409
    assert [t["id"] for t in core.snapshot["queue"]] == before  # no stale track landed


def test_a_continuation_cannot_start_playback():
    player, core = _core()
    first = core.run(player.QueueAddBulk(tracks=[_t(1)], play=True))
    with pytest.raises(player.PlayerError) as e:
        core.run(player.QueueAddBulk(tracks=[_t(2)], play=True, continues=first["bulk"]))
    assert e.value.status == 400


def test_the_client_sends_continues_and_stops_quietly_on_409():
    src = API_JS.read_text()
    assert "continues: bulk" in src
    assert "e.status === 409" in src


def test_bulk_ids_survive_a_restart_without_colliding():
    """A new core draws a fresh random id: a delayed batch from before the
    restart is refused by the new bulk, never appended to it."""
    player, before = _core()
    old = before.run(player.QueueAddBulk(tracks=[_t(1)], play=True))
    _, after = _core()
    new = after.run(player.QueueAddBulk(tracks=[_t(10)], play=True))
    assert old["bulk"] != new["bulk"]
    with pytest.raises(player.PlayerError) as e:
        after.run(player.QueueAddBulk(tracks=[_t(2)], play=False, continues=old["bulk"]))
    assert e.value.status == 409
    assert [t["id"] for t in after.snapshot["queue"]] == [10]
