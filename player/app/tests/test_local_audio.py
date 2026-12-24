# SPDX-License-Identifier: MIT
"""Local audio properties: codec / sample rate / bit depth / bitrate probed out
of music files for the now-playing quality badge (FLAC from STREAMINFO during
the art probe's header walk, other formats from tinytag), the restored-queue
backfill, and the player's local stream_info."""

import os

import pytest

from zeeflow_player import player, routes_local, state
from zeeflow_player.routes_local import (
    _flac_probe,
    _probe_file,
    backfill_local_audio,
    local_audio,
    serialize_local_track,
)

# --- Fixtures (hand-built: no encoder/tagger is assumed on the host) ---------


def _flac(blocks: list[tuple[int, bytes]], audio: bytes = b"") -> bytes:
    out = b"fLaC"
    for i, (btype, payload) in enumerate(blocks):
        last = 0x80 if i == len(blocks) - 1 else 0x00
        out += bytes([last | btype]) + len(payload).to_bytes(3, "big") + payload
    return out + audio


def _streaminfo(rate: int, channels: int, bps: int, samples: int) -> bytes:
    packed = (rate << 44) | ((channels - 1) << 41) | ((bps - 1) << 36) | samples
    return b"\x10\x00\x10\x00" + b"\x00" * 6 + packed.to_bytes(8, "big") + b"\x00" * 16


def _picture(size: int) -> bytes:
    mime = b"image/jpeg"
    return (
        b"\x00\x00\x00\x03"
        + len(mime).to_bytes(4, "big")
        + mime
        + b"\x00" * 4
        + b"\x00" * 16
        + size.to_bytes(4, "big")
        + b"\xab" * size
    )


def _mp3(frames: int = 40) -> bytes:
    """MPEG-1 Layer III, 320 kbps, 44.1 kHz, joint stereo, no ID3 tag."""
    header = b"\xff\xfb\xe0\x40"  # sync|MPEG1|L3|no CRC, br=14 (320), sr=0, JS
    frame_len = 144 * 320_000 // 44_100  # 1044, no padding
    return (header + b"\x00" * (frame_len - 4)) * frames


def _write(directory, name: str, payload: bytes) -> str:
    path = os.path.join(directory, name)
    with open(path, "wb") as fh:
        fh.write(payload)
    return path


def _entry(directory, name):
    return next(e for e in os.scandir(directory) if e.name == name)


@pytest.fixture(autouse=True)
def _clear_caches():
    routes_local._PROBE_CACHE.clear()
    routes_local._FOLDER_ART_CACHE.clear()
    yield
    routes_local._PROBE_CACHE.clear()
    routes_local._FOLDER_ART_CACHE.clear()


# --- FLAC --------------------------------------------------------------------


def test_flac_audio_from_streaminfo(tmp_path):
    # 10 s of 24-bit/48 kHz stereo, 2,304,000 bytes of frames -> 1843 kbps.
    path = _write(
        tmp_path,
        "a.flac",
        _flac([(0, _streaminfo(48000, 2, 24, 480_000))], audio=b"\x00" * 2_304_000),
    )
    has_art, audio = _probe_file(path)
    assert has_art is False
    assert audio == {
        "codec": "FLAC",
        "lossless": True,
        "sample_rate": 48000,
        "bit_depth": 24,
        "channels": 2,
        "bitrate": 1843,
    }


def test_flac_bitrate_excludes_embedded_cover(tmp_path):
    """A multi-megabyte embedded cover is metadata, not audio; counting it
    would inflate the shown bitrate."""
    path = _write(
        tmp_path,
        "a.flac",
        _flac(
            [(0, _streaminfo(44100, 2, 16, 441_000)), (6, _picture(500_000))],
            audio=b"\x00" * 1_000_000,
        ),
    )
    has_art, audio = _probe_file(path)
    assert has_art is True
    assert audio["bitrate"] == 800  # 1,000,000 B * 8 / 10 s
    assert (audio["bit_depth"], audio["sample_rate"]) == (16, 44100)


def test_flac_hires_rate_and_mono(tmp_path):
    path = _write(
        tmp_path,
        "a.flac",
        _flac([(0, _streaminfo(176400, 1, 24, 176_400))], audio=b"\x00" * 100_000),
    )
    audio = _probe_file(path)[1]
    assert (audio["sample_rate"], audio["bit_depth"], audio["channels"]) == (176400, 24, 1)


def test_flac_unknown_length_has_no_bitrate(tmp_path):
    path = _write(
        tmp_path, "a.flac", _flac([(0, _streaminfo(48000, 2, 24, 0))], audio=b"\x00" * 10)
    )
    assert _probe_file(path)[1]["bitrate"] is None


def test_flac_truncated_streaminfo_gives_no_audio(tmp_path):
    path = _write(tmp_path, "a.flac", _flac([(0, b"\x10\x00\x10")]))
    assert _probe_file(path) == (False, None)


def test_flac_audio_probe_never_calls_tinytag(tmp_path, monkeypatch):
    path = _write(
        tmp_path, "a.flac", _flac([(0, _streaminfo(48000, 2, 24, 48000)), (6, _picture(64))])
    )
    monkeypatch.setattr(
        routes_local.TinyTag,
        "get",
        staticmethod(lambda *a, **k: pytest.fail("tinytag read the file")),
    )
    assert _probe_file(path)[1]["codec"] == "FLAC"


def test_flac_probe_takes_handle_past_magic(tmp_path):
    path = _write(
        tmp_path, "a.flac", _flac([(0, _streaminfo(96000, 2, 24, 96000))], audio=b"\x00" * 10)
    )
    with open(path, "rb") as fh:
        fh.seek(4)
        assert _flac_probe(fh)[1]["sample_rate"] == 96000


# --- MP3 (tinytag path) -------------------------------------------------------


def test_mp3_audio_via_tinytag(tmp_path):
    path = _write(tmp_path, "a.mp3", _mp3())
    has_art, audio = _probe_file(path)
    assert has_art is False
    assert audio["codec"] == "MP3"
    assert audio["lossless"] is False
    assert audio["sample_rate"] == 44100
    assert audio["bitrate"] == 320
    assert audio["bit_depth"] is None  # lossy: no bit depth of its own
    assert audio["channels"] == 2


def test_unreadable_file_gives_no_audio(tmp_path):
    path = _write(tmp_path, "a.mp3", b"not audio at all")
    assert _probe_file(path)[1] is None
    assert _probe_file("/nonexistent/x.flac") == (False, None)


# --- Cache + serializer -------------------------------------------------------


def test_audio_and_art_share_one_probe(tmp_path, monkeypatch):
    path = _write(
        tmp_path, "t.flac", _flac([(0, _streaminfo(48000, 2, 24, 48000))], audio=b"\x00" * 10)
    )
    calls = []
    real = routes_local._probe_file
    monkeypatch.setattr(routes_local, "_probe_file", lambda p: calls.append(p) or real(p))
    serialize_local_track("NCS", _entry(str(tmp_path), "t.flac"))
    serialize_local_track("NCS", _entry(str(tmp_path), "t.flac"))
    assert calls == [path]


def test_local_audio_returns_a_copy(tmp_path):
    path = _write(
        tmp_path, "t.flac", _flac([(0, _streaminfo(48000, 2, 24, 48000))], audio=b"\x00" * 10)
    )
    local_audio(path, os.stat(path))["codec"] = "mutated"
    assert local_audio(path, os.stat(path))["codec"] == "FLAC"


def test_audio_cache_invalidated_by_mtime(tmp_path):
    path = _write(
        tmp_path, "t.flac", _flac([(0, _streaminfo(44100, 2, 16, 44100))], audio=b"\x00" * 10)
    )
    assert local_audio(path, os.stat(path))["bit_depth"] == 16
    _write(tmp_path, "t.flac", _flac([(0, _streaminfo(96000, 2, 24, 96000))], audio=b"\x00" * 20))
    assert local_audio(path, os.stat(path))["bit_depth"] == 24


def test_serialize_flac_carries_audio(tmp_path):
    _write(
        tmp_path,
        "t.flac",
        _flac([(0, _streaminfo(48000, 2, 24, 480_000))], audio=b"\x00" * 2_304_000),
    )
    track = serialize_local_track("NCS", _entry(str(tmp_path), "t.flac"))
    assert track["audio"]["codec"] == "FLAC"
    assert track["audio"]["bitrate"] == 1843
    assert track["media_metadata_tags"] == ["LOSSLESS"]


def test_serialize_mp3_carries_audio(tmp_path):
    _write(tmp_path, "t.mp3", _mp3())
    track = serialize_local_track("Alb", _entry(str(tmp_path), "t.mp3"))
    assert track["audio"]["codec"] == "MP3"
    assert track["audio"]["bitrate"] == 320
    assert track["media_metadata_tags"] == []


# --- Restored-queue backfill --------------------------------------------------


def test_backfill_audio_fills_missing(tmp_path, monkeypatch):
    monkeypatch.setattr(state, "MUSIC_ROOT", str(tmp_path))
    _write(tmp_path, "t.flac", _flac([(0, _streaminfo(48000, 2, 24, 48000))], audio=b"\x00" * 10))
    _write(tmp_path, "t.mp3", _mp3())
    queue = [
        {"id": 1, "source": "local", "file_path": "t.flac", "album_art": "/x"},
        {"id": 2, "source": "local", "file_path": "t.mp3"},
    ]
    assert backfill_local_audio(queue) == 2
    assert queue[0]["audio"]["bit_depth"] == 24
    assert queue[1]["audio"]["codec"] == "MP3"


def test_backfill_audio_skips_tidal_present_missing_and_traversal(tmp_path, monkeypatch):
    monkeypatch.setattr(state, "MUSIC_ROOT", str(tmp_path))
    _write(tmp_path, "t.flac", _flac([(0, _streaminfo(48000, 2, 24, 48000))], audio=b"\x00" * 10))
    present = {"codec": "FLAC", "sample_rate": 1}
    queue = [
        {"id": 1, "source": "tidal"},
        {"id": 2, "source": "local", "file_path": "t.flac", "audio": present},
        {"id": 3, "source": "local", "file_path": "gone.flac"},
        {"id": 4, "source": "local"},
        {"id": 5, "source": "local", "file_path": "../../etc/passwd"},
    ]
    assert backfill_local_audio(queue) == 0
    assert "audio" not in queue[0]
    assert queue[1]["audio"] is present


# --- Player stream_info -------------------------------------------------------


def test_local_stream_info_from_audio():
    track = {
        "source": "local",
        "audio": {
            "codec": "FLAC",
            "lossless": True,
            "sample_rate": 48000,
            "bit_depth": 24,
            "channels": 2,
            "bitrate": 1843,
        },
    }
    assert player.local_stream_info(track) == {
        "bit_depth": 24,
        "sample_rate": 48000,
        "codec": "FLAC",
        "bitrate": 1843,
        "lossless": True,
    }


def test_local_stream_info_lossy():
    track = {
        "source": "local",
        "audio": {
            "codec": "MP3",
            "lossless": False,
            "sample_rate": 44100,
            "bit_depth": None,
            "bitrate": 320,
        },
    }
    si = player.local_stream_info(track)
    assert (si["codec"], si["bit_depth"], si["lossless"]) == ("MP3", None, False)


@pytest.mark.parametrize(
    "track",
    [
        {"source": "local"},
        {"source": "local", "audio": None},
        {"source": "local", "audio": "junk"},
        {"source": "local", "audio": {"codec": "FLAC"}},
    ],
)
def test_local_stream_info_without_audio_keeps_old_shape(track):
    assert player.local_stream_info(track) == {"bit_depth": None, "sample_rate": None}
