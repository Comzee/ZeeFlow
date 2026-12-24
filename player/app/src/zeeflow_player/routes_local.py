# SPDX-License-Identifier: MIT
"""Browsing and playing local files (MUSIC_ROOT).

Cover art comes from the file itself — an embedded picture (FLAC PICTURE block / base64
METADATA_BLOCK_PICTURE / ID3 APIC), else an image file sitting in the track's
folder (cover.jpg and friends). Browse only decides *whether* art exists and
hands out an `/api/local/art` URL; the bytes are read lazily by that endpoint.

Audio properties: the same probe that looks for a picture also reports the
file's codec, sample rate, bit depth, channels and average bitrate (the `audio`
dict on a serialized track). For FLAC they come from the STREAMINFO block
during the same header walk; other formats take them from the tinytag read the
probe already does. Both answers share one per-(size, mtime) cache entry, so
neither costs a second read of the file.

Paths in the API and in the queue are relative to MUSIC_ROOT and always use `/`, on Windows too:
the page splits them, and a track's number is made from its path.
"""

import mimetypes
import os
import posixpath
import zlib
from urllib.parse import quote

from fastapi import HTTPException, Query, Request
from fastapi.responses import Response
from tinytag import TinyTag

from zeeflow_player import state, web
from zeeflow_player.streamstore import LOSSLESS_EXTENSIONS
from zeeflow_player.streamstore import parse_streaminfo as _parse_streaminfo

router = web.router()

AUDIO_EXTENSIONS = {".flac", ".mp3"}

# Folder-art fallback, for files that carry no embedded picture. Stems are
# matched case-insensitively and ranked in this order; any other image in the
# directory is the last resort.
FOLDER_ART_STEMS = ("cover", "folder", "front", "album", "albumart", "artwork")
IMAGE_EXTENSIONS = {".jpg", ".jpeg", ".png", ".webp", ".gif", ".bmp"}
MAX_FOLDER_ART_BYTES = 16 * 1024 * 1024

# FLAC metadata block types (spec §4).
_FLAC_STREAMINFO = 0
_FLAC_VORBIS_COMMENT = 4
_FLAC_PICTURE = 6
_PICTURE_FIELD = b"METADATA_BLOCK_PICTURE="

# Codecs whose decoded output is bit-exact; the UI treats the rest as lossy (no
# Hi-Res styling, and no bit depth: an MP3 has none of its own).
LOSSLESS_CODECS = set(LOSSLESS_EXTENSIONS)

# Probe results, keyed by path -> ((size, mtime_ns), has_art, audio). A browse re-reads
# the same directory on every navigation; without this the whole folder would be
# re-probed each time. Entries are invalidated by the stat key, so a retagged
# file is picked up with no restart (the library is ~2k files; the cap is a
# runaway guard, not a working limit).
_PROBE_CACHE: dict[str, tuple[tuple[int, int], bool, dict | None]] = {}
_FOLDER_ART_CACHE: dict[str, tuple[int, str | None]] = {}
_OWN_COVER_CACHE: dict[str, tuple[int, str | None, tuple[str, ...]]] = {}
_CACHE_CAP = 50_000

# A folder tile's cover: the folder's own art, else its first few subfolders',
# this many levels down (an artist folder of albums, a box set of discs).
FOLDER_COVER_DEPTH = 2
FOLDER_COVER_SUBDIRS = 4


def local_track_id(relative_path: str) -> int:
    """Hash a file's relative path to a stable positive 31-bit integer."""
    return zlib.crc32(relative_path.encode()) & 0x7FFFFFFF


def _safe_path(path: str) -> str:
    """Resolve a relative path under MUSIC_ROOT, preventing traversal."""
    if "\x00" in path:
        raise HTTPException(400, "Bad path")
    full = os.path.realpath(os.path.join(state.MUSIC_ROOT, path))
    if not state.inside_music_root(full):
        raise HTTPException(403, "Path traversal not allowed")
    return full


# --- Cover art ---------------------------------------------------------------


def _vorbis_block_has_picture(fh, length: int) -> bool:
    """True if a VORBIS_COMMENT block carries a METADATA_BLOCK_PICTURE field.

    Walks the field headers and reads only each field's name, seeking past the
    value — the value here is the base64 cover, which is exactly what must not
    be read during a browse. `fh` is positioned at the block's first byte.
    """
    end = fh.tell() + length
    vendor = fh.read(4)
    if len(vendor) < 4:
        return False
    fh.seek(int.from_bytes(vendor, "little"), 1)
    count_raw = fh.read(4)
    if len(count_raw) < 4:
        return False
    for _ in range(min(int.from_bytes(count_raw, "little"), 4096)):
        if fh.tell() >= end:
            return False
        size_raw = fh.read(4)
        if len(size_raw) < 4:
            return False
        size = int.from_bytes(size_raw, "little")
        name = fh.read(min(size, len(_PICTURE_FIELD)))
        if name.upper() == _PICTURE_FIELD:
            return True
        fh.seek(size - len(name), 1)
    return False


def _flac_probe(fh, file_size: int | None = None) -> tuple[bool, dict | None]:
    """(has_picture, audio) for a FLAC file. `fh` sits just past the `fLaC`
    magic. Reads block headers, the 34-byte STREAMINFO and comment field names
    only — never image payload (pictures are seeked over).

    The bitrate is the average over the audio frames: file size minus the
    metadata blocks (an embedded cover can be megabytes), over the duration.
    """
    has_picture = False
    info = None
    while True:
        header = fh.read(4)
        if len(header) < 4:
            break
        is_last = bool(header[0] & 0x80)
        block_type = header[0] & 0x7F
        length = int.from_bytes(header[1:4], "big")
        start = fh.tell()
        if block_type == _FLAC_STREAMINFO and info is None:
            info = _parse_streaminfo(fh.read(min(length, 64)))
        elif block_type == _FLAC_PICTURE or (
            block_type == _FLAC_VORBIS_COMMENT
            and not has_picture
            and _vorbis_block_has_picture(fh, length)
        ):
            has_picture = True
        fh.seek(start + length)
        if is_last:
            break
    if info is None:
        return has_picture, None

    audio_offset = fh.tell()
    if file_size is None:
        try:
            file_size = os.fstat(fh.fileno()).st_size
        except (OSError, AttributeError, ValueError):
            file_size = 0
    bitrate = None
    if info["total_samples"] and file_size > audio_offset:
        seconds = info["total_samples"] / info["sample_rate"]
        bitrate = round((file_size - audio_offset) * 8 / seconds / 1000)
    return has_picture, {
        "codec": "FLAC",
        "lossless": True,
        "sample_rate": info["sample_rate"],
        "bit_depth": info["bit_depth"],
        "channels": info["channels"],
        "bitrate": bitrate,
    }


def _flac_has_picture(fh) -> bool:
    """True if a FLAC file's metadata carries a picture. `fh` sits just past
    the `fLaC` magic. Reads block headers only — never image payload."""
    return _flac_probe(fh)[0]


def _tinytag_audio(tag, ext: str) -> dict | None:
    """The audio dict from a tinytag result, for formats the FLAC walk does
    not cover (MP3, and FLAC files with a leading ID3 tag)."""
    if tag is None or not tag.samplerate:
        return None
    codec = ext.lstrip(".").upper() or "UNKNOWN"
    lossless = codec in LOSSLESS_CODECS
    return {
        "codec": codec,
        "lossless": lossless,
        "sample_rate": int(tag.samplerate),
        # A lossy stream has no bit depth of its own (decoders pick one), so
        # it is omitted rather than reporting the decoder's choice.
        "bit_depth": int(tag.bitdepth) if lossless and tag.bitdepth else None,
        "channels": int(tag.channels) if tag.channels else None,
        "bitrate": round(tag.bitrate) if tag.bitrate else None,
    }


def _probe_file(path: str) -> tuple[bool, dict | None]:
    """(has embedded picture, audio properties) for one audio file.

    FLAC (the bulk of the library) is answered from its metadata block headers,
    so a 100-track folder costs ~100 small reads instead of ~100 covers pulled
    over the network. Other formats fall back to tinytag, which does read the payload —
    acceptable because the answer is cached per (size, mtime).
    """
    try:
        with open(path, "rb") as fh:
            if fh.read(4) == b"fLaC":
                return _flac_probe(fh)
    except OSError:
        return False, None
    try:
        tag = TinyTag.get(path, image=True)
    except Exception:
        return False, None
    return tag.images.any is not None, _tinytag_audio(tag, os.path.splitext(path)[1].lower())


def _probe_embedded_art(path: str) -> bool:
    """Does this audio file carry an embedded picture?"""
    return _probe_file(path)[0]


def _cached_probe(path: str, stat_result) -> tuple[bool, dict | None]:
    """Cached _probe_file, invalidated when the file changes."""
    key = (stat_result.st_size, stat_result.st_mtime_ns)
    cached = _PROBE_CACHE.get(path)
    if cached is not None and cached[0] == key:
        return cached[1], cached[2]
    found, audio = _probe_file(path)
    if len(_PROBE_CACHE) >= _CACHE_CAP:
        _PROBE_CACHE.clear()
    _PROBE_CACHE[path] = (key, found, audio)
    return found, audio


def _has_embedded_art(path: str, stat_result) -> bool:
    """Cached embedded-picture answer for one file."""
    return _cached_probe(path, stat_result)[0]


def local_audio(path: str, stat_result) -> dict | None:
    """Cached audio properties for one file (a copy: callers put it in queue
    entries, which must not alias the cache)."""
    audio = _cached_probe(path, stat_result)[1]
    return dict(audio) if audio else None


def _folder_art(directory: str) -> str | None:
    """Path of a cover image sitting beside the tracks, or None.
    Cached per directory mtime."""
    try:
        mtime = os.stat(directory).st_mtime_ns
    except OSError:
        return None
    cached = _FOLDER_ART_CACHE.get(directory)
    if cached is not None and cached[0] == mtime:
        return cached[1]

    best, best_rank = None, len(FOLDER_ART_STEMS) + 1
    try:
        for entry in os.scandir(directory):
            if entry.name.startswith(".") or not entry.is_file(follow_symlinks=False):
                continue
            stem, ext = os.path.splitext(entry.name.lower())
            if ext not in IMAGE_EXTENSIONS:
                continue
            rank = (
                FOLDER_ART_STEMS.index(stem) if stem in FOLDER_ART_STEMS else len(FOLDER_ART_STEMS)
            )
            if rank < best_rank or (rank == best_rank and best and entry.path < best):
                best, best_rank = entry.path, rank
    except OSError:
        best = None

    if len(_FOLDER_ART_CACHE) >= _CACHE_CAP:
        _FOLDER_ART_CACHE.clear()
    _FOLDER_ART_CACHE[directory] = (mtime, best)
    return best


def _own_cover(directory: str) -> tuple[str | None, tuple[str, ...]]:
    """(name of the file in `directory` whose art answer is the folder's cover,
    the first subfolder names). The file is the folder-art image, else the
    first audio file with an embedded picture. Cached per directory mtime."""
    try:
        mtime = os.stat(directory).st_mtime_ns
    except OSError:
        return None, ()
    cached = _OWN_COVER_CACHE.get(directory)
    if cached is not None and cached[0] == mtime:
        return cached[1], cached[2]

    cover = None
    subdirs: list[str] = []
    image = _folder_art(directory)
    if image:
        cover = os.path.basename(image)
    try:
        entries = sorted(os.scandir(directory), key=lambda e: e.name.lower())
    except OSError:
        entries = []
    for entry in entries:
        if entry.name.startswith("."):
            continue
        try:
            if entry.is_dir(follow_symlinks=False):
                if len(subdirs) < FOLDER_COVER_SUBDIRS:
                    subdirs.append(entry.name)
            elif (
                cover is None
                and entry.is_file()
                and os.path.splitext(entry.name)[1].lower() in AUDIO_EXTENSIONS
                and _has_embedded_art(entry.path, entry.stat())
            ):
                cover = entry.name
        except OSError:
            continue

    if len(_OWN_COVER_CACHE) >= _CACHE_CAP:
        _OWN_COVER_CACHE.clear()
    _OWN_COVER_CACHE[directory] = (mtime, cover, tuple(subdirs))
    return cover, tuple(subdirs)


def folder_cover(directory: str, relative: str, depth: int = FOLDER_COVER_DEPTH) -> str:
    """Art URL for a folder tile, or "" when the folder shows no cover. Never
    reads an image: it names the file the art endpoint will answer from."""
    cover, subdirs = _own_cover(directory)
    if cover:
        return art_url(posixpath.join(relative, cover))
    if depth > 0:
        for name in subdirs:
            found = folder_cover(
                os.path.join(directory, name), posixpath.join(relative, name), depth - 1
            )
            if found:
                return found
    return ""


def art_url(relative_path: str) -> str:
    """URL of the art endpoint for a track's relative path."""
    return "/api/local/art?path=" + quote(relative_path, safe="")


def backfill_local_art(queue: list[dict]) -> int:
    """Fill `album_art` on local queue entries that have none, returning the
    count filled.

    Entries queued before a track had art (or before this endpoint existed)
    are stored in the DB with `album_art: ""` and would sit on the placeholder
    until re-added. Called from the lifespan on the restored queue *before*
    `player.start()` takes ownership of it — never on live playback state.
    """
    filled = 0
    for entry in queue:
        if entry.get("source") != "local" or entry.get("album_art"):
            continue
        relative = entry.get("file_path") or ""
        if not relative:
            continue
        try:
            full = _safe_path(relative)
            stat_result = os.stat(full)
        except (HTTPException, OSError):
            continue
        if _has_embedded_art(full, stat_result) or _folder_art(os.path.dirname(full)):
            entry["album_art"] = entry["album_art_hires"] = art_url(relative)
            filled += 1
    return filled


def backfill_local_audio(queue: list[dict]) -> int:
    """Fill `audio` on local queue entries that lack it, returning the count
    filled. Same contract as backfill_local_art (restored queue, before
    `player.start()`); entries queued before the field existed get the real
    format/rate/depth/bitrate instead of a bare "Lossless"."""
    filled = 0
    for entry in queue:
        if entry.get("source") != "local" or entry.get("audio"):
            continue
        relative = entry.get("file_path") or ""
        if not relative:
            continue
        try:
            full = _safe_path(relative)
            stat_result = os.stat(full)
        except (HTTPException, OSError):
            continue
        audio = local_audio(full, stat_result)
        if audio:
            entry["audio"] = audio
            filled += 1
    return filled


def _extract_embedded_art(path: str) -> tuple[bytes, str] | None:
    """(bytes, mime) of a file's embedded cover, or None. tinytag handles both
    FLAC shapes (PICTURE block, base64 METADATA_BLOCK_PICTURE) and ID3 APIC."""
    try:
        image = TinyTag.get(path, image=True).images.any
    except Exception:
        return None
    if image is None or not image.data:
        return None
    return image.data, image.mime_type or "image/jpeg"


# --- Routes ------------------------------------------------------------------


def serialize_local_track(parent_path: str, entry: os.DirEntry) -> dict:
    """Read tags from a local audio file and return a track metadata dict."""
    relative = posixpath.join(parent_path, entry.name)
    track_id = local_track_id(relative)

    try:
        tag = TinyTag.get(entry.path)
    except Exception:
        tag = None

    ext = os.path.splitext(entry.name)[1].lower()

    # Only hand out an art URL when there is art to serve: a 404 per row would
    # fire the frontend's image-error fallback on every render for no reason.
    art = ""
    audio = None
    try:
        stat_result = entry.stat()
        audio = local_audio(entry.path, stat_result)
        if _has_embedded_art(entry.path, stat_result):
            art = art_url(relative)
        else:
            # One URL for every track that shows the folder's image, so a
            # browser fetches the cover once per folder, not once per row.
            image = _folder_art(os.path.dirname(entry.path))
            if image:
                art = art_url(posixpath.join(parent_path, os.path.basename(image)))
    except OSError:
        art = ""

    return {
        "id": track_id,
        "name": (tag.title if tag and tag.title else None) or os.path.splitext(entry.name)[0],
        "artist": (tag.artist if tag and tag.artist else None) or "Unknown Artist",
        "artist_id": None,
        "album": (tag.album if tag and tag.album else None)
        or posixpath.basename(parent_path)
        or "Unknown Album",
        "album_id": None,
        "duration": int(tag.duration) if tag and tag.duration else 0,
        "album_art": art,
        "album_art_hires": art,
        "source": "local",
        "file_path": relative,
        "unavailable": False,
        "media_metadata_tags": ["LOSSLESS"] if ext == ".flac" else [],
        # {codec, lossless, sample_rate, bit_depth, channels, bitrate(kbps)}
        # or None when the file could not be read; feeds the player's
        # stream_info for local playback.
        "audio": audio,
    }


@router.get("/api/local/browse")
def local_browse(path: str = Query(default="")):
    """Browse directories and audio files under MUSIC_ROOT."""
    full_path = _safe_path(path)

    if not os.path.isdir(full_path):
        raise HTTPException(404, "Directory not found")

    folders = []
    files = []
    try:
        entries = sorted(os.scandir(full_path), key=lambda e: e.name.lower())
    except PermissionError:
        raise HTTPException(403, "Permission denied") from None

    for entry in entries:
        if entry.name.startswith("."):
            continue
        if entry.is_dir(follow_symlinks=False):
            relative = posixpath.join(path, entry.name)
            folders.append(
                {
                    "name": entry.name,
                    "path": relative,
                    "art": folder_cover(entry.path, relative),
                }
            )
        elif entry.is_file() and os.path.splitext(entry.name)[1].lower() in AUDIO_EXTENSIONS:
            files.append(serialize_local_track(path, entry))

    return {"path": path, "folders": folders, "tracks": files}


@router.get("/api/local/art")
def local_art(request: Request, path: str = Query(...)):
    """Cover art for one local track: its embedded picture, else an image file
    in its folder. 404 when it has neither.

    Cacheable (unlike the rest of /api/, see web.Plumbing): the
    ETag is the source file's size+mtime, so a retagged file busts it.
    """
    full = _safe_path(path)
    if not os.path.isfile(full):
        raise HTTPException(404, "File not found")

    data = mime = None
    source = full
    if os.path.splitext(full)[1].lower() in AUDIO_EXTENSIONS:
        embedded = _extract_embedded_art(full)
        if embedded:
            data, mime = embedded

    if data is None:
        folder_art = _folder_art(os.path.dirname(full))
        if folder_art:
            source = folder_art
            try:
                with open(folder_art, "rb") as fh:
                    data = fh.read(MAX_FOLDER_ART_BYTES)
            except OSError:
                data = None
            mime = mimetypes.guess_type(folder_art)[0] or "image/jpeg"

    if not data:
        raise HTTPException(404, "No cover art")

    try:
        st = os.stat(source)
        etag = f'"{st.st_size:x}-{st.st_mtime_ns:x}"'
    except OSError:
        etag = f'"{len(data):x}"'

    headers = {"ETag": etag, "Cache-Control": "public, max-age=604800"}
    if request.headers.get("if-none-match") == etag:
        return Response(status_code=304, headers=headers)
    return Response(content=data, media_type=mime, headers=headers)
