# SPDX-License-Identifier: MIT
"""Save the queue as a new Tidal playlist or add it to one of the user's own
(POST /api/queue/save-to-playlist). Tidal is a fake: no live call."""

import json
import shutil
import subprocess
import uuid
from pathlib import Path
from types import SimpleNamespace

import pytest
import requests
from fastapi.testclient import TestClient
from tidalapi.exceptions import TooManyRequests

from zeeflow_player import app as app_module
from zeeflow_player import player, routes_player, state
from zeeflow_player.tidal import service
from zeeflow_player.tidal.errors import Forbidden, RateLimited, Upstream
from zeeflow_player.tidal.models import SaveToPlaylistOut

PL_ID = "0b6b2f1e-8a43-4c3e-9f7e-2d4c5a6b7c8d"
SAME_ORIGIN = {"Sec-Fetch-Site": "same-origin"}


class FakePlaylist:
    """A plain Playlist: someone else's, no `add`."""

    def __init__(self, pid=PL_ID, name="Mine", num_tracks=0):
        self.id = pid
        self.name = name
        self.description = ""
        self.num_tracks = num_tracks
        self.creator = SimpleNamespace(name="me")

    def image(self, size):
        return f"https://img/{size}.jpg"


class FakeUserPlaylist(FakePlaylist):
    def __init__(self, *a, already=(), fail_on_batch=None, error=None, **k):
        super().__init__(*a, **k)
        self.calls = []
        self.attempts = 0
        self.already = set(already)
        self.fail_on_batch = fail_on_batch
        self.error = error or _http_error(412)

    def add(self, media_ids, allow_duplicates=False, position=-1, limit=100):
        self.attempts += 1
        if self.fail_on_batch is not None and len(self.calls) == self.fail_on_batch:
            raise self.error
        self.calls.append((list(media_ids), allow_duplicates, limit))
        assert len(media_ids) <= limit <= 100
        added = [int(m) for m in media_ids if allow_duplicates or m not in self.already]
        self.num_tracks += len(added)
        return added


def _http_error(status):
    resp = requests.Response()
    resp.status_code = status
    return requests.HTTPError(response=resp)


@pytest.fixture
def fake_session(monkeypatch):
    sess = SimpleNamespace(created=[], fetched=[], playlists={})

    def create_playlist(title, description):
        sess.created.append((title, description))
        pl = FakeUserPlaylist(pid=str(uuid.uuid4()), name=title)
        sess.playlists[pl.id] = pl
        return pl

    def playlist(pid):
        sess.fetched.append(pid)
        return sess.playlists[pid]

    sess.user = SimpleNamespace(create_playlist=create_playlist)
    sess.playlist = playlist
    monkeypatch.setattr(state, "tidal_session", sess)
    state.cache_set("user_playlists", {"playlists": []})
    yield sess
    state.cache_pop("user_playlists")


def _entry(i, **extra):
    return {"id": i, "entry_id": 1000 + i, "name": f"t{i}", **extra}


# --- the order and what is saved ---------------------------------------------------------------


def test_unshuffled_order_is_the_queue_and_local_entries_are_skipped():
    snap = {
        "queue": [_entry(3), _entry(1, source="local"), _entry(2, unavailable=True)],
        "shuffle_enabled": False,
    }
    assert routes_player.queue_save_order(snap) == (["3", "2"], 1)


def test_shuffled_order_is_what_shuffle_off_restores():
    rk = player.RANK_KEY
    queue = [_entry(30, **{rk: 2}), _entry(10, **{rk: 0}), _entry(99), _entry(20, **{rk: 1})]
    snap = {"queue": queue, "shuffle_enabled": True}
    before = [dict(t) for t in queue]
    assert routes_player.queue_save_order(snap) == (["10", "20", "30", "99"], 0)
    assert queue == before
    assert [t["id"] for t in snap["queue"]] == [30, 10, 99, 20]


# --- the request ------------------------------------------------------------------------------


@pytest.mark.parametrize(
    "body",
    [
        {},
        {"name": "x", "playlist_id": PL_ID},
        {"name": "   "},
        {"name": "x" * 101},
        {"playlist_id": "../../users/1"},
        {"name": "x", "tracks": [1]},
    ],
)
def test_a_bad_target_is_refused(body):
    with pytest.raises(ValueError):
        state.SaveToPlaylistRequest.model_validate(body)


def test_the_name_is_trimmed():
    assert state.SaveToPlaylistRequest(name="  Road trip ").name == "Road trip"


# --- the service ------------------------------------------------------------------------------


def test_a_new_playlist_mirrors_the_queue_in_ordered_batches(fake_session):
    ids = [str(i) for i in range(1, 251)] + ["5"]
    res = service.save_to_playlist(ids, name="Road trip")
    assert fake_session.created == [("Road trip", "")]
    pl = fake_session.playlists[res["playlist"]["id"]]
    assert [len(c[0]) for c in pl.calls] == [100, 100, 51]
    assert [m for c in pl.calls for m in c[0]] == ids
    assert all(c[1] is True for c in pl.calls)  # duplicates kept
    assert res["created"] is True
    assert res["added"] == 251
    assert res["not_added"] == 0
    assert res["playlist"]["num_tracks"] == 251
    assert res["playlist"]["name"] == "Road trip"
    assert state.cache_get("user_playlists") is None


def test_adding_to_an_existing_playlist_skips_what_it_holds(fake_session):
    pl = FakeUserPlaylist(already={"1", "2"}, num_tracks=2)
    fake_session.playlists[PL_ID] = pl
    res = service.save_to_playlist(["1", "2", "3"], playlist_id=PL_ID)
    assert pl.calls == [(["1", "2", "3"], False, 3)]
    assert res["created"] is False
    assert res["added"] == 1
    assert res["not_added"] == 2
    assert fake_session.created == []
    SaveToPlaylistOut.model_validate({**res, "skipped_local": 0})


def test_someone_elses_playlist_is_forbidden_and_nothing_is_written(fake_session):
    fake_session.playlists[PL_ID] = FakePlaylist()
    with pytest.raises(Forbidden):
        service.save_to_playlist(["1"], playlist_id=PL_ID)
    assert state.cache_get("user_playlists") is not None  # nothing written, cache kept


def test_a_created_plain_playlist_is_fetched_again_as_ours(fake_session, monkeypatch):
    mine = FakeUserPlaylist(pid=PL_ID, name="N")
    fake_session.playlists[PL_ID] = mine
    fake_session.user.create_playlist = lambda title, desc: FakePlaylist(pid=PL_ID, name=title)
    res = service.save_to_playlist(["1"], name="N")
    assert fake_session.fetched == [PL_ID]
    assert mine.calls
    assert res["created"] is True


def test_a_failing_batch_is_an_upstream_error_and_drops_the_cache(fake_session):
    pl = FakeUserPlaylist(fail_on_batch=1)
    fake_session.playlists[PL_ID] = pl
    with pytest.raises(Upstream):
        service.save_to_playlist([str(i) for i in range(150)], playlist_id=PL_ID)
    assert len(pl.calls) == 1  # the first batch landed; no rollback
    assert state.cache_get("user_playlists") is None


@pytest.mark.parametrize(
    ("error", "expected"),
    [
        (_http_error(429), RateLimited),
        (TooManyRequests("slow down", 1), RateLimited),
        (requests.ConnectionError("reset"), Upstream),
        (requests.Timeout("slow"), Upstream),
    ],
)
def test_a_failing_add_is_never_replayed_and_is_a_tidal_error(fake_session, error, expected):
    pl = FakeUserPlaylist(fail_on_batch=1, error=error)
    fake_session.playlists[PL_ID] = pl
    with pytest.raises(expected):
        service.save_to_playlist([str(i) for i in range(150)], playlist_id=PL_ID)
    assert pl.attempts == 2  # batch 1 landed, batch 2 tried once: no retry
    assert state.cache_get("user_playlists") is None


def test_a_429_after_the_create_does_not_create_a_second_playlist(fake_session):
    """tidalapi's create re-reads the new playlist after the PUT: a 429 there must not replay
    the create."""
    calls = []

    def create_playlist(title, description):
        calls.append(title)
        raise TooManyRequests("slow down", 1)

    fake_session.user.create_playlist = create_playlist
    with pytest.raises(RateLimited):
        service.save_to_playlist(["1"], name="N")
    assert calls == ["N"]
    assert state.cache_get("user_playlists") is None


# --- the route ------------------------------------------------------------------------------


@pytest.fixture
def client(monkeypatch):
    app = app_module.create_app()
    snap = {"queue": [], "shuffle_enabled": False}
    monkeypatch.setattr(player, "core", SimpleNamespace(snapshot=snap))
    return TestClient(app, base_url="http://localhost", raise_server_exceptions=False), snap


def test_route_saves_and_counts(client, fake_session):
    c, snap = client
    snap["queue"] = [_entry(1), _entry(2, source="local"), _entry(3)]
    r = c.post("/api/queue/save-to-playlist", json={"name": "Q"}, headers=SAME_ORIGIN)
    assert r.status_code == 200, r.text
    body = r.json()
    assert set(body) == set(SaveToPlaylistOut.model_fields)
    assert body["added"] == 2
    assert body["skipped_local"] == 1
    assert body["created"] is True
    assert body["playlist"]["name"] == "Q"


def test_route_refuses_a_queue_without_tidal_tracks(client, fake_session):
    c, snap = client
    snap["queue"] = [_entry(1, source="local")]
    r = c.post("/api/queue/save-to-playlist", json={"name": "Q"}, headers=SAME_ORIGIN)
    assert r.status_code == 400
    assert fake_session.created == []


def test_route_maps_forbidden_and_bad_bodies(client, fake_session):
    c, snap = client
    snap["queue"] = [_entry(1)]
    fake_session.playlists[PL_ID] = FakePlaylist()
    r = c.post("/api/queue/save-to-playlist", json={"playlist_id": PL_ID}, headers=SAME_ORIGIN)
    assert r.status_code == 403
    r = c.post("/api/queue/save-to-playlist", json={}, headers=SAME_ORIGIN)
    assert r.status_code == 422
    r = c.post(
        "/api/queue/save-to-playlist",
        json={"name": "Q"},
        headers={"Sec-Fetch-Site": "cross-site"},
    )
    assert r.status_code == 403
    assert fake_session.created == []


# --- the shells' toast text (core/format.js) ----------------------------------------------------


@pytest.mark.skipif(shutil.which("node") is None, reason="needs node")
def test_the_toast_text(tmp_path):
    fmt = Path(app_module.STATIC) / "core" / "format.js"
    script = tmp_path / "run.mjs"
    script.write_text(
        f"import {{ savedToPlaylistText as f }} from {json.dumps(fmt.as_uri())};\n"
        "const pl = { name: 'Road <trip>' };\n"
        "console.log(JSON.stringify([\n"
        "  f({ playlist: pl, created: true, added: 42, skipped_local: 0, not_added: 0 }),\n"
        "  f({ playlist: pl, created: false, added: 1, skipped_local: 1, not_added: 3 }),\n"
        "]));\n"
    )
    out = subprocess.run(["node", str(script)], capture_output=True, text=True, check=True).stdout
    assert json.loads(out) == [
        'Saved 42 tracks to "Road <trip>"',
        'Added 1 track to "Road <trip>"; 1 local track skipped, '
        "3 not added (already there or unavailable)",
    ]
