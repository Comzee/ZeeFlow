# SPDX-License-Identifier: MIT
"""Serializer parity tests: the tidalapi-object path and the raw-dict
path must emit the SAME field set, and tidal/models.py must mirror it. This
is the mechanical guard against the ReplayGain class of bug (v2-search tracks
silently missing replay_gain and playing at baseline volume)."""

from datetime import date
from types import SimpleNamespace

from zeeflow_player.tidal.models import AlbumOut, ArtistOut, PlaylistOut, TrackOut
from zeeflow_player.tidal.serializers import (
    cover_url,
    serialize_album,
    serialize_artist,
    serialize_playlist,
    serialize_track,
)


def fake_track_obj(**over):
    t = SimpleNamespace(
        id=1,
        name="Song",
        duration=240,
        bpm=120,
        key="A",
        replay_gain=-6.4,
        peak=0.98,
        explicit=False,
        is_hi_res_lossless=True,
        media_metadata_tags=["LOSSLESS", "HIRES_LOSSLESS"],
        available=True,
        artist=SimpleNamespace(id=3, name="Art"),
        album=SimpleNamespace(id=2, name="Alb", image=lambda size: f"https://img/{size}.jpg"),
    )
    for k, v in over.items():
        setattr(t, k, v)
    return t


V2_TRACK = {
    "id": 1,
    "title": "Song",
    "duration": 240,
    "artists": [{"id": 3, "name": "Art"}],
    "album": {"id": 2, "title": "Alb", "cover": "aa-bb-cc"},
    "replayGain": -6.4,
    "peak": 0.98,
    "bpm": 120,
    "key": "A",
    "explicit": False,
    "streamReady": True,
    "mediaMetadata": {"tags": ["LOSSLESS", "HIRES_LOSSLESS"]},
}


def test_track_paths_emit_identical_keys():
    assert set(serialize_track(fake_track_obj())) == set(serialize_track(V2_TRACK))


def test_track_fields_match_response_model():
    # models.py must mirror serializers.py exactly, both directions
    assert set(TrackOut.model_fields) == set(serialize_track(V2_TRACK))


def test_v2_track_keeps_replay_gain():
    # THE regression: v2-search tracks used to drop replay_gain/peak
    d = serialize_track(V2_TRACK)
    assert d["replay_gain"] == -6.4
    assert d["peak"] == 0.98
    assert d["bpm"] == 120
    assert d["is_hi_res_lossless"] is True


def test_v2_track_not_stream_ready_is_unavailable():
    d = serialize_track({**V2_TRACK, "streamReady": False})
    assert d["unavailable"] is True
    assert serialize_track(V2_TRACK)["unavailable"] is False


def test_track_version_from_both_paths():
    # TIDAL keeps "Four Tet Remix" or "Live" out of the title: without it versions look the same
    assert serialize_track({**V2_TRACK, "version": "Live"})["version"] == "Live"
    assert serialize_track(fake_track_obj(version="Live"))["version"] == "Live"
    assert serialize_track({**V2_TRACK, "version": ""})["version"] is None
    assert serialize_track(fake_track_obj())["version"] is None


def test_track_models_validate_both_paths():
    TrackOut.model_validate(serialize_track(fake_track_obj()))
    TrackOut.model_validate(serialize_track(V2_TRACK))


def test_track_obj_art_and_ids():
    d = serialize_track(fake_track_obj())
    assert d["album_art"] == "https://img/320.jpg"
    assert d["album_art_hires"] == "https://img/1280.jpg"
    assert (d["artist_id"], d["album_id"]) == (3, 2)


def test_v1_raw_track_shape():
    # genre drill-down tracks arrive as v1 raw dicts with a single `artist`
    d = serialize_track(
        {
            "id": 9,
            "title": "T",
            "duration": 100,
            "artist": {"id": 7, "name": "Solo"},
            "album": {"id": 8, "title": "B", "cover": "x-y"},
        }
    )
    assert d["artist"] == "Solo"
    assert d["artist_id"] == 7
    assert d["album_art"] == cover_url("x-y")
    TrackOut.model_validate(d)


# --- Album ---


def fake_album_obj():
    return SimpleNamespace(
        id=2,
        name="Alb",
        version=None,
        num_tracks=10,
        release_date=date(2020, 5, 1),
        artist=SimpleNamespace(id=3, name="Art"),
        image=lambda size: f"https://img/{size}.jpg",
        explicit=True,
        media_metadata_tags=["LOSSLESS", "HIRES_LOSSLESS"],
    )


V2_ALBUM = {
    "id": 2,
    "title": "Alb",
    "version": None,
    "artists": [{"id": 3, "name": "Art"}],
    "cover": "aa-bb",
    "releaseDate": "2020-05-01",
    "numberOfTracks": 10,
    "explicit": True,
    "mediaMetadata": {"tags": ["LOSSLESS", "HIRES_LOSSLESS"]},
}


def test_album_paths_emit_identical_keys():
    assert set(serialize_album(fake_album_obj())) == set(serialize_album(V2_ALBUM))
    assert set(AlbumOut.model_fields) == set(serialize_album(V2_ALBUM))


def test_album_year_from_both_paths():
    assert serialize_album(fake_album_obj())["year"] == 2020
    assert serialize_album(V2_ALBUM)["year"] == 2020
    assert serialize_album({**V2_ALBUM, "releaseDate": None})["year"] is None


def test_album_models_validate_both_paths():
    AlbumOut.model_validate(serialize_album(fake_album_obj()))
    AlbumOut.model_validate(serialize_album(V2_ALBUM))


def test_album_variant_fields_from_both_paths():
    # Explicit flag + quality tags are what disambiguate Tidal's duplicate
    # album listings (explicit/clean x hi-res/lossless) in the UI.
    for d in (serialize_album(fake_album_obj()), serialize_album(V2_ALBUM)):
        assert d["explicit"] is True
        assert "HIRES_LOSSLESS" in d["media_metadata_tags"]


def test_album_dict_tags_fall_back_to_audio_quality():
    raw = {**V2_ALBUM, "mediaMetadata": None, "audioQuality": "LOSSLESS"}
    assert serialize_album(raw)["media_metadata_tags"] == ["LOSSLESS"]


# --- Artist ---


def test_artist_parity():
    obj = SimpleNamespace(id=3, name="Art", image=lambda size: "https://img/a.jpg")
    raw = {"id": 3, "name": "Art", "picture": "p-q"}
    assert set(serialize_artist(obj)) == set(serialize_artist(raw))
    assert set(ArtistOut.model_fields) == set(serialize_artist(raw))
    ArtistOut.model_validate(serialize_artist(obj))
    ArtistOut.model_validate(serialize_artist(raw))


# --- Playlist ---


def test_playlist_parity():
    obj = SimpleNamespace(
        id="uuid-1",
        name="PL",
        description="d",
        num_tracks=5,
        creator=SimpleNamespace(name="Me"),
        image=lambda size: "https://img/pl.jpg",
    )
    raw = {
        "uuid": "uuid-1",
        "title": "PL",
        "description": "d",
        "squareImage": "s-t",
        "numberOfTracks": 5,
        "creator": {"name": "Me"},
    }
    assert set(serialize_playlist(obj)) == set(serialize_playlist(raw))
    assert set(PlaylistOut.model_fields) == set(serialize_playlist(raw))
    assert serialize_playlist(raw)["creator"] == "Me"
    assert serialize_playlist(obj)["type"] == "playlist"
    PlaylistOut.model_validate(serialize_playlist(obj))
    PlaylistOut.model_validate(serialize_playlist(raw))


# --- TrackMeta request model ---


def test_track_meta_passes_extras_through():
    from zeeflow_player import state

    meta = state.TrackMeta(id=5, name="x", source="local", file_path="Artist/a.flac")
    dumped = meta.model_dump()
    assert dumped["source"] == "local"
    assert dumped["file_path"] == "Artist/a.flac"
    assert dumped["id"] == 5
