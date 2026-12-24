# SPDX-License-Identifier: MIT
"""The functions the routes want. Routes translate HTTP <-> service call and nothing else; all
access to TIDAL goes through tidal.gateway and all shaping through tidal.serializers. Answers that
are slow and rarely change are cached for minutes (state.cache_*)."""

import logging

import requests
import tidalapi
from tidalapi.page import PageItem
from tidalapi.user import ItemOrder, OrderDirection

from zeeflow_player import state
from zeeflow_player.tidal import gateway
from zeeflow_player.tidal.errors import Forbidden, NotFound, TidalError, Upstream
from zeeflow_player.tidal.serializers import (
    cover_url,
    serialize_album,
    serialize_artist,
    serialize_mix,
    serialize_playlist,
    serialize_track,
)

log = logging.getLogger(__name__)

VIEW_ALL_PAGE_SIZE = 50  # v2 view-all hard-caps limit at 50 per request


# --- Search ---


def search(q: str) -> dict:
    """v2 search (far more results, esp. playlists) with v1 fallback."""
    try:
        data = gateway.v2_get(
            "search",
            params={
                "query": q,
                "limit": 30,
                "offset": 0,
                "types": "ARTISTS,ALBUMS,TRACKS,PLAYLISTS",
            },
        )
    except Exception as e:
        log.warning("v2 search failed (%s: %s) — falling back to v1", type(e).__name__, e)
        return _search_v1(q)

    def bucket(name, ser):
        items = (data.get(name) or {}).get("items") or []
        return [ser(i.get("resource", i)) for i in items[:50]]

    return {
        "tracks": bucket("tracks", serialize_track),
        "albums": bucket("albums", serialize_album),
        "artists": bucket("artists", serialize_artist),
        "playlists": bucket("playlists", serialize_playlist),
    }


def _search_v1(q: str) -> dict:
    results = gateway.call(gateway.session().search, q)
    playlists = []
    for p in (results.get("playlists") or [])[:50]:
        try:
            playlists.append(serialize_playlist(p))
        except Exception:
            continue
    return {
        "tracks": [serialize_track(t) for t in (results.get("tracks") or [])[:20]],
        "albums": [serialize_album(a) for a in (results.get("albums") or [])[:50]],
        "artists": [serialize_artist(a) for a in (results.get("artists") or [])[:50]],
        "playlists": playlists,
    }


def search_track_matches(query: str, limit: int = 5) -> list[dict]:
    """Track-only v2 search for the YouTube resolver. The gateway owns the
    429 retry policy."""
    data = gateway.v2_get(
        "search", params={"query": query, "limit": limit, "offset": 0, "types": "TRACKS"}
    )
    items = (data.get("tracks") or {}).get("items") or []
    matches = []
    for item in items[:limit]:
        try:
            matches.append(serialize_track(item.get("resource") or item))
        except Exception as e:
            log.warning("Failed to serialize search match for %r: %s", query, e)
    return matches


# --- Tracks ---


def track_meta(track_id: int) -> dict:
    """Serialized track for queueing. Raises NotFound for delisted ids."""
    return serialize_track(gateway.call(gateway.session().track, track_id))


def track_available(track_id: int) -> bool:
    """False = confirmed dead (404/delisted or availability flag off).
    Raises RateLimited/AuthRequired when the answer is UNKNOWN — callers must
    not treat those as unavailable."""
    try:
        track = gateway.call(gateway.session().track, track_id)
    except NotFound:
        return False
    return bool(getattr(track, "available", True))


def track_lyrics(track_id: int) -> str:
    track = gateway.call(gateway.session().track, track_id)
    try:
        return getattr(gateway.call(track.lyrics), "text", "") or ""
    except Exception:
        return ""


def track_radio(track_id: int, limit: int = 100) -> list[dict]:
    track = gateway.call(gateway.session().track, track_id)
    try:
        radio = gateway.call(track.get_track_radio, limit=limit)
    except Exception:
        radio = []
    return [serialize_track(t) for t in radio if hasattr(t, "duration")]


STREAM_INFO_FAIL_TTL = 30  # retry failed lookups after this many seconds


def _stream_info_key(track_id: int, quality: str) -> str:
    return f"stream_info:{track_id}:{quality}"


def record_stream_info(track_id: int, quality: str, bit_depth, sample_rate):
    """Stash {bit_depth, sample_rate} learned from a manifest resolve — the
    resolve already paid the playbackinfo call, so the UI lookup for a track
    we fetched is a pure cache read."""
    state.cache_set(
        _stream_info_key(track_id, quality), {"bit_depth": bit_depth, "sample_rate": sample_rate}
    )


def stream_info(track_id: int, allow_fetch: bool = True) -> dict:
    """{bit_depth, sample_rate} for the UI, from playbackinfo:
    present on DASH/hi-res responses, absent on BTS/AAC. Cached per
    (track, quality) for the process lifetime — the answer is stable, and a
    quality change lands on a fresh key; failures are cached briefly so the
    1 Hz poll loop can't hammer Tidal on a persistent error.

    A playbackinfo request registers a playback session with Tidal and
    boots the account's other devices off (one stream per account), so
    callers that aren't actually playing must pass allow_fetch=False and
    take cache-or-nothing. Never raises."""
    try:
        quality = gateway.current_quality()
    except Exception as e:  # no Tidal session (AuthRequired): nothing is known
        log.debug("stream_info(%s): no quality: %s", track_id, e)
        return {"bit_depth": None, "sample_rate": None}
    key = _stream_info_key(track_id, quality)
    cached = state.cache_get(key, ttl=float("inf"))
    if cached is not None:
        if not cached.get("_failed"):
            return cached
        if state.cache_get(key, ttl=STREAM_INFO_FAIL_TTL) is not None:
            return {"bit_depth": None, "sample_rate": None}
    if not allow_fetch:
        return {"bit_depth": None, "sample_rate": None}
    try:
        info = gateway.playback_info(track_id, gateway.QUALITY_TO_API[quality])
        result = {"bit_depth": info.get("bitDepth"), "sample_rate": info.get("sampleRate")}
    except Exception as e:
        log.debug("stream_info(%s) failed: %s", track_id, e)
        state.cache_set(key, {"_failed": True})
        return {"bit_depth": None, "sample_rate": None}
    state.cache_set(key, result)
    return result


# --- Albums ---


def album_detail(album_id: int) -> dict:
    album = gateway.call(gateway.session().album, album_id)
    tracks = gateway.call(album.tracks)
    return {"album": serialize_album(album), "tracks": [serialize_track(t) for t in tracks]}


def album_similar(album_id: int) -> list[dict]:
    album = gateway.call(gateway.session().album, album_id)
    try:
        similar = gateway.call(album.similar)
    except Exception:
        similar = []
    return [serialize_album(a) for a in similar]


def album_review(album_id: int) -> str:
    album = gateway.call(gateway.session().album, album_id)
    try:
        return gateway.call(album.review) or ""
    except Exception:
        return ""


# --- Artists ---


def artist_detail(artist_id: int) -> dict:
    artist = gateway.call(gateway.session().artist, artist_id)
    data = serialize_artist(artist)
    try:
        data["bio"] = gateway.call(artist.get_bio)
    except Exception:
        data["bio"] = None
    return data


def artist_top_tracks(artist_id: int, limit: int, offset: int) -> dict:
    artist = gateway.call(gateway.session().artist, artist_id)
    tracks = gateway.call(artist.get_top_tracks, limit=limit, offset=offset)
    return {"tracks": [serialize_track(t) for t in tracks], "offset": offset, "limit": limit}


def artist_albums(artist_id: int, limit: int, offset: int) -> dict:
    artist = gateway.call(gateway.session().artist, artist_id)
    albums = gateway.call(artist.get_albums, limit=limit, offset=offset)
    return {"albums": [serialize_album(a) for a in albums], "offset": offset, "limit": limit}


def artist_singles(artist_id: int, limit: int, offset: int) -> dict:
    artist = gateway.call(gateway.session().artist, artist_id)
    albums = gateway.call(artist.get_ep_singles, limit=limit, offset=offset)
    return {"albums": [serialize_album(a) for a in albums], "offset": offset, "limit": limit}


def artist_similar(artist_id: int) -> list[dict]:
    artist = gateway.call(gateway.session().artist, artist_id)
    try:
        similar = gateway.call(artist.get_similar)
    except Exception:
        similar = []
    return [serialize_artist(a) for a in similar]


# --- Favorites ---


def favorites_page(limit: int, offset: int) -> dict:
    favs = gateway.session().user.favorites
    tracks = gateway.call(
        favs.tracks,
        limit=limit,
        offset=offset,
        order=ItemOrder.Date,
        order_direction=OrderDirection.Descending,
    )
    return {"tracks": [serialize_track(t) for t in tracks], "offset": offset, "limit": limit}


def favorites_all() -> dict:
    """ALL favorite tracks, newest first, cached 5 min. Pagination trap
    : offset indexes the unfiltered server-side list while
     responses are filtered, so advance by raw count, dedup by id, and stop
     only on a fully empty page."""
    cached = state.cache_get("favorites_all", ttl=300)
    if cached:
        return cached
    favs = gateway.session().user.favorites
    all_tracks = []
    seen_ids = set()
    offset = 0
    while True:
        tracks = gateway.call(
            favs.tracks,
            limit=100,
            offset=offset,
            order=ItemOrder.Date,
            order_direction=OrderDirection.Descending,
        )
        if not tracks:
            break
        for t in tracks:
            if t.id in seen_ids:
                continue
            seen_ids.add(t.id)
            all_tracks.append(serialize_track(t))
        offset += len(tracks)
    resp = {"tracks": all_tracks, "count": len(all_tracks)}
    state.cache_set("favorites_all", resp)
    return resp


def favorite_track_ids() -> dict:
    """All favorite track ids for client-side heart state (cached 2 min)."""
    cached = state.cache_get("favorite_track_ids", ttl=120)
    if cached:
        return cached
    favs = gateway.session().user.favorites
    ids = []
    offset = 0
    while True:
        tracks = gateway.call(favs.tracks, limit=100, offset=offset)
        if not tracks:
            break
        ids.extend(t.id for t in tracks)
        offset += len(tracks)
    resp = {"ids": ids}
    state.cache_set("favorite_track_ids", resp)
    return resp


def _invalidate_favorites():
    state.cache_pop("favorite_track_ids")
    state.cache_pop("favorites_all")


def add_favorite_track(track_id: int):
    gateway.call(gateway.session().user.favorites.add_track, str(track_id))
    _invalidate_favorites()


def remove_favorite_track(track_id: int):
    gateway.call(gateway.session().user.favorites.remove_track, str(track_id))
    _invalidate_favorites()


def favorite_album_ids() -> dict:
    """All favorite album ids for client-side heart state (cached 2 min)."""
    cached = state.cache_get("favorite_album_ids", ttl=120)
    if cached:
        return cached
    favs = gateway.session().user.favorites
    ids = []
    offset = 0
    while True:
        albums = gateway.call(favs.albums, limit=100, offset=offset)
        if not albums:
            break
        ids.extend(a.id for a in albums)
        offset += len(albums)
    resp = {"ids": ids}
    state.cache_set("favorite_album_ids", resp)
    return resp


def add_favorite_album(album_id: int):
    gateway.call(gateway.session().user.favorites.add_album, str(album_id))
    state.cache_pop("favorite_album_ids")


def remove_favorite_album(album_id: int):
    gateway.call(gateway.session().user.favorites.remove_album, str(album_id))
    state.cache_pop("favorite_album_ids")


ALBUM_SORT_MAP = {
    "date": ItemOrder.Date,
    "name": ItemOrder.Name,
    "artist": ItemOrder.Artist,
    "release_date": ItemOrder.Date,
}


def favorite_albums(limit: int, offset: int, sort: str) -> dict:
    favs = gateway.session().user.favorites
    albums = gateway.call(
        favs.albums,
        limit=limit,
        offset=offset,
        order=ALBUM_SORT_MAP.get(sort, ItemOrder.Date),
        order_direction=OrderDirection.Descending,
    )
    return {"albums": [serialize_album(a) for a in albums], "offset": offset, "limit": limit}


def favorite_artists(limit: int, offset: int) -> dict:
    favs = gateway.session().user.favorites
    artists = gateway.call(
        favs.artists, limit=limit, offset=offset, order_direction=OrderDirection.Descending
    )
    return {"artists": [serialize_artist(a) for a in artists], "offset": offset, "limit": limit}


# --- Playlists ---


def user_playlists() -> dict:
    """The user's own playlists (cached 5 min)."""
    cached = state.cache_get("user_playlists")
    if cached:
        return cached
    playlists = gateway.call(gateway.session().user.playlists)
    resp = {"playlists": [serialize_playlist(p) for p in playlists]}
    state.cache_set("user_playlists", resp)
    return resp


def followed_playlists() -> dict:
    """Playlists the user follows but didn't create (cached 5 min)."""
    cached = state.cache_get("followed_playlists")
    if cached:
        return cached
    sess = gateway.session()
    user_id = sess.user.id
    result = []
    for pl in gateway.call(sess.user.favorites.playlists):
        creator_id = None
        try:
            if pl.creator:
                creator_id = pl.creator.id
        except Exception:
            pass
        if creator_id == user_id:
            continue
        result.append(serialize_playlist(pl))
    resp = {"playlists": result}
    state.cache_set("followed_playlists", resp)
    return resp


def playlist_tracks(playlist_id: str) -> dict:
    pl = gateway.call(gateway.session().playlist, playlist_id)
    tracks = gateway.call(pl.tracks, limit=200)
    return {
        "name": getattr(pl, "name", ""),
        "description": getattr(pl, "description", "") or "",
        "image": _safe_image(pl),
        "tracks": [serialize_track(t) for t in tracks if hasattr(t, "duration")],
    }


PLAYLIST_ADD_BATCH = 100  # UserPlaylist.add's per-request limit


def _read(fn, *args, **kwargs):
    """gateway.call (429 retries) for a read; a transport failure is an Upstream error."""
    try:
        return gateway.call(fn, *args, **kwargs)
    except TidalError:
        raise
    except requests.HTTPError as e:
        status = getattr(e.response, "status_code", None)
        raise Upstream(f"Tidal refused the request (HTTP {status})") from e
    except requests.RequestException as e:
        raise Upstream(f"Tidal unreachable ({type(e).__name__})") from e


def save_to_playlist(
    track_ids: list[str], *, name: str | None = None, playlist_id: str | None = None
) -> dict:
    """Add `track_ids` in order to a new playlist called `name` (duplicates kept: it mirrors the
    queue) or to the user's own playlist `playlist_id` (tracks it already holds are skipped).
    Batches of PLAYLIST_ADD_BATCH, one after another (each add re-reads the playlist's ETag and
    length). Writes go through gateway.call_once (never replayed). No rollback: a failing batch
    raises and the playlist keeps what landed. The
    user_playlists cache is dropped whenever anything may have been written."""
    if not track_ids:
        raise ValueError("no tracks to save")
    sess = gateway.session()
    wrote = False
    try:
        if name is not None:
            wrote = True
            # never retried: the create re-reads the new playlist, and a retry after a 429 on
            # that read would make a second one
            pl = gateway.call_once(sess.user.create_playlist, name, "")
            created = True
            if not hasattr(pl, "add"):  # factory() gave a plain Playlist: fetch it as ours
                pl = _read(sess.playlist, pl.id)
        else:
            pl = _read(sess.playlist, playlist_id)
            created = False
        if not hasattr(pl, "add"):
            raise Forbidden("Not one of your playlists")
        added = 0
        for i in range(0, len(track_ids), PLAYLIST_ADD_BATCH):
            batch = track_ids[i : i + PLAYLIST_ADD_BATCH]
            wrote = True
            # never retried either: add re-reads the playlist after its POST
            ids = gateway.call_once(pl.add, batch, allow_duplicates=created, limit=len(batch))
            added += len(ids or [])
    finally:
        if wrote:
            state.cache_pop("user_playlists")
    return {
        "playlist": serialize_playlist(pl),
        "created": created,
        "added": added,
        "not_added": max(0, len(track_ids) - added),
    }


def _safe_image(obj, size: int = 320) -> str:
    try:
        return obj.image(size)
    except Exception:
        return ""


# --- Mixes / browse / genres ---


def mixes() -> dict:
    cached = state.cache_get("mixes")
    if cached:
        return cached
    page = gateway.call(gateway.session().mixes)
    out = []
    for cat in page.categories:
        for item in getattr(cat, "items", []):
            if "video" in (getattr(item, "title", "") or "").lower():
                continue
            out.append(serialize_mix(item))
    result = {"mixes": out}
    state.cache_set("mixes", result)
    return result


def mix_tracks(mix_id: str) -> dict:
    cached = state.cache_get(f"mix_tracks:{mix_id}")
    if cached:
        return cached
    mix = tidalapi.mix.Mix(gateway.session(), mix_id)
    gateway.call(mix.get, mix_id)
    items = gateway.call(mix.items)
    result = {
        "title": getattr(mix, "title", ""),
        "sub_title": getattr(mix, "sub_title", ""),
        "tracks": [serialize_track(t) for t in items if hasattr(t, "duration")],
    }
    state.cache_set(f"mix_tracks:{mix_id}", result)
    return result


def _classify_item(item):
    """Detect a page item's tidalapi type -> serialized dict with a `type` key."""
    if isinstance(item, tidalapi.Album):
        return {**serialize_album(item), "type": "album"}
    if isinstance(item, tidalapi.Track):
        return {**serialize_track(item), "type": "track"}
    if isinstance(item, tidalapi.Artist):
        return {**serialize_artist(item), "type": "artist"}
    if isinstance(item, (tidalapi.mix.Mix, tidalapi.mix.MixV2)):
        return {**serialize_mix(item), "type": "mix"}
    if isinstance(item, (tidalapi.Playlist, tidalapi.playlist.UserPlaylist)):
        return serialize_playlist(item)
    if isinstance(item, PageItem):  # featured promotions
        return {
            "type": item.type.lower() if item.type else "unknown",
            "id": item.artifact_id,
            "name": item.short_header or item.header,
            "description": item.short_sub_header or item.text or "",
            "image": cover_url(item.image_id or ""),
        }
    return None


def _serialize_category(cat) -> dict | None:
    items = getattr(cat, "items", None)
    if items is None:
        return None
    serialized = []
    for item in items:
        try:
            s = _classify_item(item)
            if s:
                serialized.append(s)
        except Exception as e:
            log.debug("Failed to serialize browse item: %s", e)
    if not serialized:
        return None
    return {"title": getattr(cat, "title", "") or "", "items": serialized}


def _view_all_key(item) -> str | None:
    """Identity of a raw view-all item for de-duplication (None: no identity)."""
    data = item.get("data") if isinstance(item, dict) else None
    if not isinstance(data, dict):
        return None
    ident = data.get("uuid") or data.get("id")
    return None if ident is None else str(ident)


def view_all_items(module_id: str, limit: int = 100, counts_as_kept=None) -> list:
    """Raw items from v2 home/pages/<module>/view-all (50-cap pagination).

    Tidal filters pages server-side, so a page can come back shorter than asked
    while more exist: a short page is not the end. Pages of
    VIEW_ALL_PAGE_SIZE advance by the raw count returned (so they may overlap by
    the filtered items; duplicates are dropped), until an empty page, a page
    with nothing new, `limit` items, or the request cap, so a cold Browse load
    can never loop. The returned list is the raw items; the log line's `kept` is
    how many of them `counts_as_kept` accepts (default: all), so a caller that
    drops some (non-playlist items) logs the number it really shows."""
    items: list = []
    seen: set[str] = set()
    pages: list[int] = []
    offset = 0
    max_requests = limit // VIEW_ALL_PAGE_SIZE + 2
    while len(items) < limit and len(pages) < max_requests:
        try:
            data = gateway.v2_get(
                f"home/pages/{module_id}/view-all",
                params={
                    "locale": "en_US",
                    "deviceType": "BROWSER",
                    "platform": "WEB",
                    "limit": VIEW_ALL_PAGE_SIZE,
                    "offset": offset,
                },
            )
        except TidalError as e:
            log.warning("view-all %s offset=%d failed: %s", module_id, offset, e)
            break
        batch = data.get("items", []) or []
        pages.append(len(batch))
        if not batch:
            break
        offset += len(batch)
        added = 0
        for item in batch:
            key = _view_all_key(item)
            if key is not None:
                if key in seen:
                    continue
                seen.add(key)
            items.append(item)
            added += 1
        if not added:
            break
    items = items[:limit]
    kept = len(items) if counts_as_kept is None else sum(1 for i in items if counts_as_kept(i))
    log.info("view-all %s: pages=%s kept=%d", module_id, pages, kept)
    return items


def _view_all_playlist(raw: dict) -> dict | None:
    data = raw.get("data") or {}
    if not data.get("uuid"):
        return None
    return serialize_playlist(data)


def browse_home() -> dict:
    """Curated home-page content by category (cached 5 min)."""
    cached = state.cache_get("browse_home")
    if cached:
        return cached
    page = gateway.call(gateway.session().home)
    categories = []
    pinned = None
    for cat in page.categories:
        serialized = _serialize_category(cat)
        if not serialized or serialized["title"].lower() == "shortcuts":
            continue
        if getattr(cat, "module_id", "") == "RECOMMENDED_USERS_PLAYLISTS":
            try:
                raw = view_all_items(
                    "RECOMMENDED_USERS_PLAYLISTS",
                    limit=100,
                    counts_as_kept=lambda i: _view_all_playlist(i) is not None,
                )
                expanded = [s for s in (_view_all_playlist(i) for i in raw) if s]
                if expanded:
                    serialized["items"] = expanded
            except Exception as e:
                log.warning("Failed to expand RECOMMENDED_USERS_PLAYLISTS: %s", e)
            if pinned is None:
                # Tidal's module order is personalized and moves this row down
                # the page; it is the one the app expands on purpose: first.
                pinned = serialized
                continue
        categories.append(serialized)
    if pinned is not None:
        categories.insert(0, pinned)
    result = {"categories": categories}
    state.cache_set("browse_home", result)
    return result


def genres() -> dict:
    cached = state.cache_get("genres", ttl=3600)
    if cached:
        return cached
    genre_api = tidalapi.genre.Genre(gateway.session())
    genres_list = gateway.call(genre_api.get_genres)
    result = {
        "genres": [
            {
                "title": g.name,
                "path": g.path,
                "image": getattr(g, "image", "") or "",
            }
            for g in genres_list
        ]
    }
    state.cache_set("genres", result)
    return result


def _genre_sub(genre_path: str, sub: str, limit: int = 20) -> list:
    try:
        return gateway.v1_get(f"genres/{genre_path}/{sub}", params={"limit": limit}).get(
            "items", []
        )
    except TidalError as e:
        log.warning("genre %s/%s failed: %s", genre_path, sub, e)
        return []


def genre_content(genre_path: str) -> dict:
    categories = []
    pls = _genre_sub(genre_path, "playlists")
    if pls:
        categories.append({"title": "Playlists", "items": [serialize_playlist(p) for p in pls]})
    albs = _genre_sub(genre_path, "albums")
    if albs:
        categories.append(
            {"title": "Albums", "items": [{**serialize_album(a), "type": "album"} for a in albs]}
        )
    trks = _genre_sub(genre_path, "tracks")
    if trks:
        categories.append(
            {"title": "Tracks", "items": [{**serialize_track(t), "type": "track"} for t in trks]}
        )
    return {"title": genre_path, "categories": categories}


# --- Startup preloads (threads started by app.py) ---


def preload_library():
    """Background thread: warm the heavy library caches at startup."""
    for label, fn, count in (
        ("playlists", user_playlists, lambda r: len(r["playlists"])),
        ("followed playlists", followed_playlists, lambda r: len(r["playlists"])),
        ("favorite track IDs", favorite_track_ids, lambda r: len(r["ids"])),
        ("all favorite tracks", favorites_all, lambda r: r["count"]),
    ):
        try:
            log.info("Loading %s...", label)
            log.info("%s cached (%d items)", label, count(fn()))
        except Exception as e:
            log.error("%s preload failed: %s", label, e)


def preload_discover():
    """Background thread: warm mixes + browse caches at startup."""
    try:
        log.info("Loading mixes...")
        mixes()
        log.info("Mixes cached")
    except Exception as e:
        log.error("Mixes preload failed: %s", e)
    try:
        log.info("Loading browse home...")
        browse_home()
        log.info("Browse cached")
    except Exception as e:
        log.error("Browse preload failed: %s", e)
