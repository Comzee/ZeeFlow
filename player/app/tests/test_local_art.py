# SPDX-License-Identifier: MIT
"""Local cover art: embedded-picture probing, folder-art fallback, and the
/api/local/art endpoint. Local tracks have no Tidal cover id, so this is the
only artwork path they have."""

import os
from types import SimpleNamespace

import pytest
from fastapi import HTTPException

from zeeflow_player import routes_local, state
from zeeflow_player.routes_local import (
    _flac_has_picture,
    _folder_art,
    _has_embedded_art,
    _probe_embedded_art,
    art_url,
    folder_cover,
    local_art,
    local_browse,
    serialize_local_track,
)

# --- FLAC fixtures (hand-built: no tagging tool is installed on the host) ---


def _flac(blocks: list[tuple[int, bytes]]) -> bytes:
    """Assemble a FLAC stream from (block_type, payload) pairs."""
    out = b"fLaC"
    for i, (btype, payload) in enumerate(blocks):
        last = 0x80 if i == len(blocks) - 1 else 0x00
        out += bytes([last | btype]) + len(payload).to_bytes(3, "big") + payload
    return out


def _streaminfo() -> bytes:
    packed = (44100 << 44) | (1 << 41) | (15 << 36) | 44100  # rate|ch-1|bps-1|samples
    return (
        b"\x10\x00"
        + b"\x10\x00"
        + b"\x00" * 3
        + b"\x00" * 3
        + packed.to_bytes(8, "big")
        + b"\x00" * 16
    )


def _picture_block(data: bytes = b"\xff\xd8\xff\xd9", mime: bytes = b"image/jpeg") -> bytes:
    return (
        b"\x00\x00\x00\x03"  # type 3 = front cover
        + len(mime).to_bytes(4, "big")
        + mime
        + b"\x00\x00\x00\x00"  # empty description
        + (720).to_bytes(4, "big")
        + (720).to_bytes(4, "big")
        + (24).to_bytes(4, "big")
        + b"\x00" * 4  # depth, indexed colors
        + len(data).to_bytes(4, "big")
        + data
    )


def _vorbis_block(fields: list[bytes]) -> bytes:
    out = (6).to_bytes(4, "little") + b"vendor" + len(fields).to_bytes(4, "little")
    for f in fields:
        out += len(f).to_bytes(4, "little") + f
    return out


def _write(tmp_path, name: str, payload: bytes) -> str:
    path = os.path.join(tmp_path, name)
    with open(path, "wb") as fh:
        fh.write(payload)
    return path


@pytest.fixture(autouse=True)
def _clear_caches():
    routes_local._PROBE_CACHE.clear()
    routes_local._FOLDER_ART_CACHE.clear()
    yield
    routes_local._PROBE_CACHE.clear()
    routes_local._FOLDER_ART_CACHE.clear()


# --- Embedded-art probe ---


def test_flac_picture_block_detected(tmp_path):
    path = _write(tmp_path, "a.flac", _flac([(0, _streaminfo()), (6, _picture_block())]))
    assert _probe_embedded_art(path) is True


def test_flac_without_picture(tmp_path):
    path = _write(tmp_path, "a.flac", _flac([(0, _streaminfo()), (1, b"\x00" * 8)]))
    assert _probe_embedded_art(path) is False


def test_flac_vorbis_metadata_block_picture_detected(tmp_path):
    """The base64-in-a-comment shape some taggers write; tinytag reads it, so
    the probe must see it too."""
    payload = _vorbis_block([b"TITLE=x", b"METADATA_BLOCK_PICTURE=" + b"A" * 512])
    path = _write(tmp_path, "a.flac", _flac([(0, _streaminfo()), (4, payload)]))
    assert _probe_embedded_art(path) is True


def test_flac_vorbis_comments_without_picture(tmp_path):
    payload = _vorbis_block([b"TITLE=x", b"ARTIST=y", b"ALBUM=z"])
    path = _write(tmp_path, "a.flac", _flac([(0, _streaminfo()), (4, payload)]))
    assert _probe_embedded_art(path) is False


def test_probe_reads_no_image_payload(tmp_path, monkeypatch):
    """A browse must not pull covers over NFS: the FLAC path never falls through
    to tinytag, which would read the picture."""
    path = _write(tmp_path, "a.flac", _flac([(0, _streaminfo()), (6, _picture_block())]))
    monkeypatch.setattr(
        routes_local.TinyTag,
        "get",
        staticmethod(lambda *a, **k: pytest.fail("tinytag read the payload")),
    )
    assert _probe_embedded_art(path) is True


def test_probe_survives_truncated_file(tmp_path):
    assert _probe_embedded_art(_write(tmp_path, "a.flac", b"fLaC\x06")) is False


def test_probe_missing_file_is_false():
    assert _probe_embedded_art("/nonexistent/x.flac") is False


def test_probe_cache_invalidated_by_mtime(tmp_path):
    path = _write(tmp_path, "a.flac", _flac([(0, _streaminfo()), (1, b"\x00" * 8)]))
    assert _has_embedded_art(path, os.stat(path)) is False
    _write(tmp_path, "a.flac", _flac([(0, _streaminfo()), (6, _picture_block())]))
    assert _has_embedded_art(path, os.stat(path)) is True


def test_flac_has_picture_takes_handle_past_magic(tmp_path):
    path = _write(tmp_path, "a.flac", _flac([(0, _streaminfo()), (6, _picture_block())]))
    with open(path, "rb") as fh:
        fh.seek(4)
        assert _flac_has_picture(fh) is True


# --- Folder art ---


def test_folder_art_prefers_cover_over_random_image(tmp_path):
    _write(tmp_path, "zzz.png", b"x")
    _write(tmp_path, "cover.jpg", b"x")
    assert _folder_art(str(tmp_path)).endswith("cover.jpg")


def test_folder_art_ranks_front_over_screenshot(tmp_path):
    _write(tmp_path, "Spectre.PNG", b"x")
    _write(tmp_path, "front.jpg", b"x")
    assert _folder_art(str(tmp_path)).endswith("front.jpg")


def test_folder_art_falls_back_to_any_image(tmp_path):
    _write(tmp_path, "00-some-release.jpg", b"x")
    assert _folder_art(str(tmp_path)).endswith("00-some-release.jpg")


def test_folder_art_none_when_no_images(tmp_path):
    _write(tmp_path, "a.flac", b"fLaC")
    assert _folder_art(str(tmp_path)) is None


def test_folder_art_ignores_missing_dir():
    assert _folder_art("/nonexistent/dir") is None


# --- URL + serializer ---


def test_art_url_escapes_path():
    assert art_url("NCS/a b ｜ c.flac") == "/api/local/art?path=NCS%2Fa%20b%20%EF%BD%9C%20c.flac"


def _entry(directory, name):
    return next(e for e in os.scandir(directory) if e.name == name)


def test_serialize_emits_art_url_for_embedded_picture(tmp_path):
    _write(tmp_path, "t.flac", _flac([(0, _streaminfo()), (6, _picture_block())]))
    track = serialize_local_track("NCS", _entry(str(tmp_path), "t.flac"))
    assert track["album_art"] == art_url("NCS/t.flac")
    assert track["album_art_hires"] == track["album_art"]


def test_serialize_emits_art_url_for_folder_art(tmp_path):
    _write(tmp_path, "t.flac", _flac([(0, _streaminfo()), (1, b"\x00" * 8)]))
    _write(tmp_path, "cover.jpg", b"x")
    track = serialize_local_track("Alb", _entry(str(tmp_path), "t.flac"))
    # The image's own URL: every row of the folder shares one fetch.
    assert track["album_art"] == art_url("Alb/cover.jpg")


# --- Folder tiles ---


def _bare() -> bytes:
    return _flac([(0, _streaminfo()), (1, b"\x00" * 8)])


def test_folder_cover_is_the_folder_image(tmp_path):
    _write(tmp_path, "t.flac", _bare())
    _write(tmp_path, "cover.jpg", b"x")
    assert folder_cover(str(tmp_path), "Alb") == art_url("Alb/cover.jpg")


def test_folder_cover_falls_back_to_embedded_picture(tmp_path):
    _write(tmp_path, "a.flac", _bare())
    _write(tmp_path, "b.flac", _flac([(0, _streaminfo()), (6, _picture_block())]))
    assert folder_cover(str(tmp_path), "Alb") == art_url("Alb/b.flac")


def test_folder_cover_looks_into_subfolders(tmp_path):
    disc = tmp_path / "Cd1"
    disc.mkdir()
    _write(disc, "t.flac", _bare())
    _write(disc, "cover.jpg", b"x")
    assert folder_cover(str(tmp_path), "Box") == art_url("Box/Cd1/cover.jpg")
    assert folder_cover(str(tmp_path), "Box", depth=0) == ""


def test_folder_cover_empty_without_art(tmp_path):
    _write(tmp_path, "t.flac", _bare())
    assert folder_cover(str(tmp_path), "Alb") == ""


def test_folder_cover_follows_a_new_image(tmp_path):
    _write(tmp_path, "t.flac", _bare())
    assert folder_cover(str(tmp_path), "Alb") == ""
    _write(tmp_path, "cover.jpg", b"x")
    os.utime(tmp_path, ns=(1, 1))  # a coarse-mtime filesystem still moves it
    assert folder_cover(str(tmp_path), "Alb") == art_url("Alb/cover.jpg")


def test_browse_gives_each_folder_its_cover(tmp_path, monkeypatch):
    monkeypatch.setattr(state, "MUSIC_ROOT", str(tmp_path))
    for name, with_art in (("Bare", False), ("Covered", True)):
        (tmp_path / name).mkdir()
        _write(tmp_path / name, "t.flac", _bare())
        if with_art:
            _write(tmp_path / name, "cover.jpg", b"JPG")
    folders = {f["name"]: f for f in local_browse(path="")["folders"]}
    assert folders["Bare"]["art"] == ""
    assert folders["Covered"]["art"] == art_url("Covered/cover.jpg")
    # The URL a tile gets is one the art endpoint answers.
    assert local_art(_req(), path="Covered/cover.jpg").body == b"JPG"


def test_serialize_leaves_art_empty_without_any(tmp_path):
    _write(tmp_path, "t.flac", _flac([(0, _streaminfo()), (1, b"\x00" * 8)]))
    track = serialize_local_track("Alb", _entry(str(tmp_path), "t.flac"))
    assert track["album_art"] == ""
    assert track["album_art_hires"] == ""


# --- Endpoint ---


def _req(headers=None):
    return SimpleNamespace(headers=headers or {})


def test_art_endpoint_serves_embedded_picture(tmp_path, monkeypatch):
    monkeypatch.setattr(state, "MUSIC_ROOT", str(tmp_path))
    jpeg = b"\xff\xd8\xff\xe0" + b"\x00" * 64 + b"\xff\xd9"
    _write(tmp_path, "t.flac", _flac([(0, _streaminfo()), (6, _picture_block(jpeg))]))
    resp = local_art(_req(), path="t.flac")
    assert resp.status_code == 200
    assert resp.body == jpeg
    assert resp.media_type == "image/jpeg"
    assert resp.headers["cache-control"].startswith("public")


def test_art_endpoint_falls_back_to_folder_image(tmp_path, monkeypatch):
    monkeypatch.setattr(state, "MUSIC_ROOT", str(tmp_path))
    _write(tmp_path, "t.flac", _flac([(0, _streaminfo()), (1, b"\x00" * 8)]))
    _write(tmp_path, "cover.png", b"PNGDATA")
    resp = local_art(_req(), path="t.flac")
    assert resp.body == b"PNGDATA"
    assert resp.media_type == "image/png"


def test_art_endpoint_304_on_matching_etag(tmp_path, monkeypatch):
    monkeypatch.setattr(state, "MUSIC_ROOT", str(tmp_path))
    _write(tmp_path, "t.flac", _flac([(0, _streaminfo()), (6, _picture_block())]))
    etag = local_art(_req(), path="t.flac").headers["etag"]
    assert local_art(_req({"if-none-match": etag}), path="t.flac").status_code == 304


def test_art_endpoint_404_without_art(tmp_path, monkeypatch):
    monkeypatch.setattr(state, "MUSIC_ROOT", str(tmp_path))
    _write(tmp_path, "t.flac", _flac([(0, _streaminfo()), (1, b"\x00" * 8)]))
    with pytest.raises(HTTPException) as exc:
        local_art(_req(), path="t.flac")
    assert exc.value.status_code == 404


def test_art_endpoint_404_for_missing_file(tmp_path, monkeypatch):
    monkeypatch.setattr(state, "MUSIC_ROOT", str(tmp_path))
    with pytest.raises(HTTPException) as exc:
        local_art(_req(), path="nope.flac")
    assert exc.value.status_code == 404


def test_art_endpoint_rejects_traversal(tmp_path, monkeypatch):
    """C2/M2: the art path is a second file-reading entry point — it must keep
    the same containment guard as browse."""
    monkeypatch.setattr(state, "MUSIC_ROOT", str(tmp_path))
    with pytest.raises(HTTPException) as exc:
        local_art(_req(), path="../../etc/passwd")
    assert exc.value.status_code == 403


# --- Queue backfill ---


def test_backfill_fills_local_entries_without_art(tmp_path, monkeypatch):
    monkeypatch.setattr(state, "MUSIC_ROOT", str(tmp_path))
    _write(tmp_path, "t.flac", _flac([(0, _streaminfo()), (6, _picture_block())]))
    queue = [{"id": 1, "source": "local", "file_path": "t.flac", "album_art": ""}]
    assert routes_local.backfill_local_art(queue) == 1
    assert queue[0]["album_art"] == art_url("t.flac")
    assert queue[0]["album_art_hires"] == art_url("t.flac")


def test_backfill_skips_tidal_and_already_filled(tmp_path, monkeypatch):
    monkeypatch.setattr(state, "MUSIC_ROOT", str(tmp_path))
    _write(tmp_path, "t.flac", _flac([(0, _streaminfo()), (6, _picture_block())]))
    queue = [
        {"id": 1, "source": "tidal", "album_art": ""},
        {"id": 2, "source": "local", "file_path": "t.flac", "album_art": "/already"},
        {"id": 3, "source": "local", "file_path": "gone.flac", "album_art": ""},
        {"id": 4, "source": "local", "album_art": ""},
    ]
    assert routes_local.backfill_local_art(queue) == 0
    assert queue[0]["album_art"] == ""
    assert queue[1]["album_art"] == "/already"


def test_backfill_ignores_traversal_paths(tmp_path, monkeypatch):
    monkeypatch.setattr(state, "MUSIC_ROOT", str(tmp_path))
    queue = [{"id": 1, "source": "local", "file_path": "../../etc/passwd", "album_art": ""}]
    assert routes_local.backfill_local_art(queue) == 0
    assert queue[0]["album_art"] == ""
