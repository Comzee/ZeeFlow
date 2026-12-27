# SPDX-License-Identifier: MIT
"""One normalizer per TIDAL entity.

Each serializer accepts EITHER a tidalapi object OR a raw API dict (v1 or v2 shape) and emits the
same field set, so routes can mix sources without the pages caring. Keep it that way: a second
function for one source once dropped `replay_gain`, and those tracks silently played without
loudness matching. tidal/models.py mirrors these field sets (tests assert that both input paths
produce identical keys).
"""

TIDAL_IMG = "https://resources.tidal.com/images"


def cover_url(cover_id: str, size: int = 320) -> str:
    if not cover_id:
        return ""
    return f"{TIDAL_IMG}/{cover_id.replace('-', '/')}/{size}x{size}.jpg"


def _safe(fn, default=None):
    try:
        return fn()
    except Exception:
        return default


def _main_artist(r: dict) -> dict:
    artists = r.get("artists") or ([r["artist"]] if r.get("artist") else [])
    return artists[0] if artists else {}


# --- Track ---


def serialize_track(t) -> dict:
    if isinstance(t, dict):
        return _track_from_dict(t)
    return _track_from_obj(t)


def _track_from_dict(r: dict) -> dict:
    album = r.get("album") or {}
    main = _main_artist(r)
    tags = (r.get("mediaMetadata") or {}).get("tags") or []
    if not tags and r.get("audioQuality"):
        tags = [r["audioQuality"]]
    cover = album.get("cover") or ""
    return {
        "id": r["id"],
        "name": r.get("title", ""),
        "version": r.get("version") or None,
        "artist": main.get("name", ""),
        "artist_id": main.get("id"),
        "album": album.get("title", ""),
        "album_id": album.get("id"),
        "duration": r.get("duration", 0) or 0,
        "album_art": cover_url(cover),
        "album_art_hires": cover_url(cover, 1280),
        "bpm": r.get("bpm") or None,
        "key": r.get("key") or None,
        "replay_gain": r.get("replayGain"),
        "peak": r.get("peak"),
        "explicit": bool(r.get("explicit", False)),
        "is_hi_res_lossless": "HIRES_LOSSLESS" in tags,
        "media_metadata_tags": tags,
        "unavailable": not r.get("streamReady", True),
    }


def _track_from_obj(track) -> dict:
    art = _safe(lambda: track.album.image(320), "")
    return {
        "id": track.id,
        "name": track.name,
        "version": getattr(track, "version", None) or None,
        "artist": track.artist.name,
        "artist_id": _safe(lambda: track.artist.id),
        "album": track.album.name,
        "album_id": track.album.id,
        "duration": track.duration,
        "album_art": art,
        "album_art_hires": _safe(lambda: track.album.image(1280), art),
        "bpm": getattr(track, "bpm", None) or None,
        "key": getattr(track, "key", None) or None,
        "replay_gain": getattr(track, "replay_gain", None) or None,
        "peak": getattr(track, "peak", None) or None,
        "explicit": bool(getattr(track, "explicit", False)),
        "is_hi_res_lossless": _safe(lambda: track.is_hi_res_lossless),
        "media_metadata_tags": getattr(track, "media_metadata_tags", None),
        "unavailable": not getattr(track, "available", True),
    }


# --- Album ---


def serialize_album(a) -> dict:
    if isinstance(a, dict):
        return _album_from_dict(a)
    return _album_from_obj(a)


def _album_from_dict(r: dict) -> dict:
    main = _main_artist(r)
    release = r.get("releaseDate") or ""
    year = int(release[:4]) if release[:4].isdigit() else None
    tags = (r.get("mediaMetadata") or {}).get("tags") or []
    if not tags and r.get("audioQuality"):
        tags = [r["audioQuality"]]
    return {
        "id": r.get("id"),
        "name": r.get("title", ""),
        "version": r.get("version") or None,
        "artist": main.get("name", ""),
        "artist_id": main.get("id"),
        "album_art": cover_url(r.get("cover") or ""),
        "year": year,
        "num_tracks": r.get("numberOfTracks"),
        "explicit": bool(r.get("explicit", False)),
        "media_metadata_tags": tags,
    }


def _album_from_obj(album) -> dict:
    return {
        "id": album.id,
        "name": album.name,
        "version": getattr(album, "version", None) or None,
        "artist": _safe(lambda: album.artist.name if album.artist else "", ""),
        "artist_id": _safe(lambda: album.artist.id if album.artist else None),
        "album_art": _safe(lambda: album.image(320), ""),
        "year": _safe(lambda: album.release_date.year if album.release_date else None),
        "num_tracks": getattr(album, "num_tracks", None),
        "explicit": bool(getattr(album, "explicit", False)),
        "media_metadata_tags": getattr(album, "media_metadata_tags", None),
    }


# --- Artist ---


def serialize_artist(a) -> dict:
    if isinstance(a, dict):
        return {
            "id": a["id"],
            "name": a.get("name", ""),
            "image": cover_url(a.get("picture") or ""),
        }
    return {
        "id": a.id,
        "name": a.name,
        "image": _safe(lambda: a.image(320), ""),
    }


# --- Playlist ---


def serialize_playlist(p) -> dict:
    if isinstance(p, dict):
        return {
            "id": p.get("uuid") or p.get("id", ""),
            "name": p.get("title", "") or "",
            "description": p.get("description", "") or "",
            "image": cover_url(p.get("squareImage") or p.get("image") or ""),
            "num_tracks": p.get("numberOfTracks", 0),
            "creator": _safe(lambda: (p.get("creator") or {}).get("name", ""), "") or "",
            "type": "playlist",
        }
    return {
        "id": p.id,
        "name": getattr(p, "name", ""),
        "description": getattr(p, "description", "") or "",
        "image": _safe(lambda: p.image(320), ""),
        "num_tracks": getattr(p, "num_tracks", 0),
        "creator": _safe(lambda: p.creator.name if p.creator else "", "") or "",
        "type": "playlist",
    }


# --- Mix (tidalapi page objects only — no raw-dict source exists) ---


def serialize_mix(mix) -> dict:
    img = _safe(lambda: mix.images.large if hasattr(mix.images, "large") else str(mix.images), "")
    return {
        "id": mix.id,
        "title": getattr(mix, "title", ""),
        "sub_title": getattr(mix, "sub_title", ""),
        "image": img,
    }
