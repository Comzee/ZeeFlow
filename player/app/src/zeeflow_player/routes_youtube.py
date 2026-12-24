# SPDX-License-Identifier: MIT
"""YouTube URL resolver — extract videos/playlists and match to Tidal.

Flow:
  1. yt-dlp extracts titles from a YouTube video or playlist (no download)
  2. Each title is cleaned (strip "Official Video", "[HD]", etc.)
  3. Concurrent Tidal v2 searches find the single best match per entry
  4. Returns structured data; alternatives for one title are fetched lazily
     through GET /api/youtube/alternatives when the user opens the dropdown

Only YouTube hosts ever reach yt-dlp (exact-host allowlist + allowed_extractors).
"""

import logging
import re
import time
from concurrent.futures import ThreadPoolExecutor, wait
from urllib.parse import parse_qs, urlparse

import yt_dlp
import yt_dlp.version
from fastapi import HTTPException, Query
from pydantic import BaseModel
from youtube_title_parse import get_artist_title
from yt_dlp.utils import DownloadError, ExtractorError

from zeeflow_player import web
from zeeflow_player.tidal import service

log = logging.getLogger(__name__)

router = web.router()

# Matches returned per entry by the resolve (best only) and by the lazy
# alternatives endpoint (the dropdown).
RESOLVE_MATCHES_PER_TRACK = 1
MAX_ALTERNATIVES = 5
MAX_TITLE_LEN = 300
# The gateway's shared semaphore caps Tidal concurrency at 3 and owns the
# 429 retry policy; this pool just provides the parallelism.
SEARCH_CONCURRENCY = 3

# A YouTube Mix (list=RD...) is effectively endless (hundreds of entries); cap
# extraction so the resolve stays well inside the 60 s timeout of the page.
MIX_MAX_ENTRIES = 50
# Cap for every other playlist.
MAX_ENTRIES = 200
# One budget for the whole resolve (extraction + Tidal matching), inside the
# 60 s timeout of the page. When it runs out the matched tracks are returned
# with partial=true.
RESOLVE_BUDGET_S = 45
YTDLP_SOCKET_TIMEOUT_S = 10
MAX_URL_LEN = 2048
# Only these hosts may be handed to yt-dlp (SSRF: it would fetch any URL).
YOUTUBE_HOSTS = frozenset(
    {
        "youtube.com",
        "www.youtube.com",
        "m.youtube.com",
        "music.youtube.com",
        "youtu.be",
    }
)
_HTTP_STATUS_RE = re.compile(r"http error (\d{3})")
# Upstream/transport trouble: a YouTube outage, not a statement about the video.
_TRANSPORT_MARKERS = (
    "unable to download",
    "timed out",
    "timeout",
    "urlopen error",
    "connection",
    "name resolution",
    "network is unreachable",
    "ssl",
    "remote end closed",
)
# yt-dlp error text that means the video/playlist itself is gone or hidden.
_NOT_FOUND_MARKERS = (
    "private",
    "unavailable",
    "unviewable",
    "does not exist",
    "not available",
    "no longer available",
    "has been removed",
    "removed by",
    "terminated",
    "been deleted",
)
# Seed video id embedded in a Mix list id (RD<id>, RDAMVM<id>, RDMM<id>, RDQM<id>).
_MIX_SEED_RE = re.compile(r"^RD(?:AMVM|MM|QM)?([A-Za-z0-9_-]{11})$")

# Noise phrases/words to scrub from titles after artist/song has been split off.
# Order matters — strip longest multi-word phrases first so shorter single-word
# patterns don't leave orphans.
_NOISE_PATTERNS = [
    # Bracketed content — always noise
    r"\[[^\]]*\]",
    # Parenthetical content — usually noise (remix info, audio format, "feat.")
    r"\([^)]*\)",
    # Common audiophile/YouTube promo phrases
    r"\bhighest\s+audio\s+quality\s+possible\s+on\s+(?:youtube|yt)\b",
    r"\bhighest\s+(?:audio\s+)?quality\b",
    r"\bplayed\s+in\s+\d+\s*k\b",
    r"\bhi[-\s]?res(?:olution)?\s*audio\b",
    r"\bhigh[-\s]?res(?:olution)?\s*audio\b",
    r"\bhi[-\s]?res\b",
    r"\bhigh[-\s]?res\b",
    r"\bofficial\s+music\s+video\b",
    r"\bofficial\s+video\b",
    r"\bofficial\s+audio\b",
    r"\bmusic\s+video\b",
    r"\blyric(?:s)?\s+video\b",
    r"\blive\s+performance\b",
    r"\bfull\s+album\b",
    r"\bfull\s+song\b",
    # Audio format noise
    r"\bflac\s*\d+\s*bit\b",
    r"\b\d+\s*bit(?:\s*/\s*\d+\s*k?hz)?\b",
    r"\bflac\b",
    r"\bdsd\d*\b",
    r"\bmqa\b",
    r"\b\d+\s*khz\b",
    # Single-word noise
    r"\bofficial\b",
    r"\bvisualizer\b",
    r"\blyrics?\b",
    r"\btranslate(?:d)?\b",
    r"\bremastered\b",
    r"\bremaster\b",
    r"\bexplicit\b",
    r"\b(?:hd|hq|uhd|4k|8k|1080p|720p)\b",
    r"\bmv\b",
    # Emojis and symbols
    r"[\u2600-\u27BF\u2B00-\u2BFF\U0001F300-\U0001FAFF]",
]


def _scrub(text: str) -> str:
    """Remove known noise phrases from a string and normalize whitespace."""
    if not text:
        return ""
    out = text
    for pat in _NOISE_PATTERNS:
        out = re.sub(pat, " ", out, flags=re.IGNORECASE)
    # Cut at first sentence break — YouTubers append ads/descriptions after a period
    if len(out) > 20:
        m = re.search(r"\.\s+\S", out)
        if m:
            out = out[: m.start()]
    # Collapse whitespace and strip stray punctuation/separators
    out = re.sub(r"\s+", " ", out).strip(" -–—|:;.,")  # noqa: RUF001 (the dashes titles use)
    return out


def _build_query(title: str) -> str:
    """Turn a noisy YouTube title into a clean "artist song" Tidal search query.

    Primary strategy: use youtube-title-parse to split on common patterns
    ("Artist - Song", "Song by Artist", etc.), then scrub noise from both parts.
    Falls back to scrubbing the whole title if the library can't parse it.
    """
    if not title:
        return ""

    # youtube-title-parse handles "Artist - Song", "Song by Artist", etc.
    # It can throw on weird inputs — guard it.
    try:
        parsed = get_artist_title(title)
    except Exception:
        parsed = None

    if parsed:
        artist, song = parsed
        artist = _scrub(artist)
        song = _scrub(song)
        # Strip "feat. X" from the song portion — adds noise to search
        song = re.sub(r"\b(?:feat|ft)\.?\s+.+$", "", song, flags=re.IGNORECASE).strip()
        query = f"{artist} {song}".strip()
        if query:
            log.debug("Parsed title: %r -> artist=%r song=%r query=%r", title, artist, song, query)
            return query

    # Fallback: scrub the whole title and hope for the best
    fallback = _scrub(title) or title
    log.debug("Fallback scrub: %r -> %r", title, fallback)
    return fallback


def _is_mix_list(list_id: str) -> bool:
    """Mix/radio lists start with RD; RDCLAK... are real curated playlists."""
    return bool(list_id) and list_id.startswith("RD") and not list_id.startswith("RDCLAK")


def _is_mix_url(url: str) -> bool:
    try:
        list_id = parse_qs(urlparse(url).query).get("list", [None])[0]
    except Exception:
        return False
    return _is_mix_list(list_id or "")


def _normalize_url(url: str) -> str:
    """Rewrite list= URLs into a form yt-dlp can extract as a playlist.

    - Normal list ids: -> /playlist?list=<id> (the whole list, not one video).
    - Mix lists (RD..., not RDCLAK...): they have no /playlist page, so ->
      /watch?v=<seed>&list=<id>. The seed is the v param, the youtu.be path,
      or the id embedded in the list id. With no seed the URL is left as is.
    """
    try:
        parsed = urlparse(url)
        host = (parsed.hostname or "").lower()
        if host not in YOUTUBE_HOSTS:
            return url
        qs = parse_qs(parsed.query)
        list_id = qs.get("list", [None])[0]
        if not list_id:
            return url
        if not _is_mix_list(list_id):
            return f"https://www.youtube.com/playlist?list={list_id}"
        seed = qs.get("v", [None])[0]
        if not seed and host == "youtu.be":
            seed = parsed.path.strip("/").split("/")[0] or None
        if not seed:
            m = _MIX_SEED_RE.match(list_id)
            seed = m.group(1) if m else None
        if seed:
            return f"https://www.youtube.com/watch?v={seed}&list={list_id}"
    except Exception:
        pass
    return url


def _validate_url(raw: str) -> str:
    """Return a clean http(s) URL on an allowed YouTube host, else 400.

    A scheme-less paste ("youtube.com/watch?v=...") gets https://. Anything
    that is not exactly a YouTube host (LAN addresses, look-alike domains,
    "ytsearch:" pseudo-URLs, userinfo tricks) is refused before yt-dlp runs.
    """
    url = (raw or "").strip()
    if not url:
        raise HTTPException(400, "Paste a YouTube link")
    if len(url) > MAX_URL_LEN:
        raise HTTPException(400, "That link is too long")
    if "://" not in url:
        url = "https://" + url
    try:
        parsed = urlparse(url)
        host = (parsed.hostname or "").lower()
        port = parsed.port
    except ValueError:
        raise HTTPException(400, "Not a YouTube URL") from None
    if (
        parsed.scheme not in ("http", "https")
        or host not in YOUTUBE_HOSTS
        or parsed.username
        or parsed.password
        or port not in (None, 80, 443)
    ):
        raise HTTPException(400, "Not a YouTube URL")
    return url


_RETRY_DETAIL = "YouTube could not be read right now, try again in a moment"
_EXTRACTOR_DETAIL = (
    "YouTube could not be read: the extractor failed, so yt-dlp may need an update "
    "(uv lock --upgrade-package yt-dlp && uv sync)"
)


def _classify_extraction_error(e: Exception) -> str:
    """One of "bad_url", "not_found", "transport", "extractor" for a yt-dlp failure.

    "transport" is an upstream HTTP status (other than 404/410) or a network
    failure: an outage, not a yt-dlp problem. "extractor" is everything else
    (bot check, changed page layout, parse failures): the class an outdated
    yt-dlp produces.
    """
    msg = str(e).lower()
    if "no suitable extractor" in msg or "unsupported url" in msg:
        return "bad_url"
    # Upstream HTTP status and transport failures first: "HTTP Error 503:
    # Service Unavailable" is an outage, not a missing video.
    m = _HTTP_STATUS_RE.search(msg)
    if m:
        return "not_found" if m.group(1) in ("404", "410") else "transport"
    if any(t in msg for t in _TRANSPORT_MARKERS):
        return "transport"
    if any(k in msg for k in _NOT_FOUND_MARKERS):
        return "not_found"
    return "extractor"


def _map_extraction_error(e: Exception) -> HTTPException:
    """Plain-language HTTP error for a yt-dlp failure (never the raw text)."""
    kind = _classify_extraction_error(e)
    if kind == "bad_url":
        return HTTPException(400, "Not a YouTube URL")
    if kind == "not_found":
        return HTTPException(
            404, "That YouTube video or playlist is private, unavailable or does not exist"
        )
    if kind == "extractor":
        return HTTPException(502, _EXTRACTOR_DETAIL)
    return HTTPException(502, _RETRY_DETAIL)


def _extract_youtube(url: str) -> dict:
    """Extract video or playlist metadata via yt-dlp (no download).

    Returns: {"type": "video"|"playlist", "title": str,
              "entries": [{"title": str, "id": str}], "capped": bool}
    Raises HTTPException: 400 not a YouTube URL, 404 private/unavailable/missing,
    502 any other extraction failure.
    """
    url = _normalize_url(_validate_url(url))
    is_mix = _is_mix_url(url)
    cap = MIX_MAX_ENTRIES if is_mix else MAX_ENTRIES
    log.info("Extracting YouTube metadata from %s (cap %d%s)", url, cap, ", Mix" if is_mix else "")
    opts = {
        # nothing to keep: only titles are read
        "cachedir": False,
        "quiet": True,
        "no_warnings": True,
        # fast: don't resolve each video in a playlist, but do resolve a
        # top-level redirect (unavailable Mix -> its seed video)
        "extract_flat": "in_playlist",
        "skip_download": True,
        # one entry past the cap tells us the list really was cut
        "playlistend": cap + 1,
        "socket_timeout": YTDLP_SOCKET_TIMEOUT_S,
        # second layer behind _validate_url: no generic extractor, no fetching
        # of arbitrary URLs
        "allowed_extractors": ["youtube.*"],
        # a single video only needs its title; keep it when formats can't be
        # resolved (an unavailable video then shows the placeholder title)
        "ignore_no_formats_error": True,
    }
    try:
        with yt_dlp.YoutubeDL(opts) as ydl:  # pyright: ignore[reportArgumentType]
            info = ydl.extract_info(url, download=False)
    except (DownloadError, ExtractorError) as e:
        if _classify_extraction_error(e) == "extractor":
            log.error(
                "yt-dlp extractor failure for %s (yt-dlp %s, may need an update: "
                "uv lock --upgrade-package yt-dlp): %s",
                url,
                yt_dlp.version.__version__,
                e,
            )
        else:
            log.warning("yt-dlp failed for %s: %s", url, e)
        raise _map_extraction_error(e) from e
    except Exception as e:
        log.error("YouTube extraction crashed for %s: %s", url, e, exc_info=True)
        raise HTTPException(502, _RETRY_DETAIL) from e

    if not info:
        log.error("yt-dlp returned no info for %s", url)
        raise HTTPException(404, "Nothing playable was found at that link")

    # Playlist (has "entries")
    if info.get("_type") == "playlist" or "entries" in info:
        # Slice by playlist position first: missing (None) entries still
        # occupy a position, so they count against the cap.
        raw = list(info.get("entries") or [])  # pyright: ignore[reportArgumentType]
        capped = len(raw) > cap
        entries = []
        skipped = 0
        for e in raw[:cap]:
            if not e:
                skipped += 1
                continue
            t = e.get("title") or ""
            if not t or t.lower() in ("[deleted video]", "[private video]"):
                skipped += 1
                continue
            entries.append({"title": t, "id": e.get("id", "")})
        log.info(
            "Extracted playlist %r: %d entries (%d skipped%s)",
            info.get("title", "?"),
            len(entries),
            skipped,
            ", capped" if capped else "",
        )
        return {
            "type": "playlist",
            "title": info.get("title") or "Untitled Playlist",
            "entries": entries,
            "capped": capped,
        }

    # Unresolved redirect stub (_type "url"): no title, nothing to match
    title = (info.get("title") or "").strip()
    if info.get("_type") == "url" and not title:
        log.warning("yt-dlp returned an unresolved stub for %s", url)
        raise HTTPException(404, "Nothing playable was found at that link")

    # Single video; an empty or placeholder title means it is unavailable
    vid = info.get("id") or ""
    extractor = (info.get("extractor") or "youtube").replace(":", "-")
    placeholders = {f"{extractor} video #{vid}".lower(), f"youtube video #{vid}".lower()}
    if not title or (vid and title.lower() in placeholders):
        log.info("Video unavailable (title %r) for %s", title, url)
        raise HTTPException(
            404, "That YouTube video or playlist is private, unavailable or does not exist"
        )
    log.info("Extracted single video: %r", title)
    return {
        "type": "video",
        "title": title,
        "entries": [{"title": title, "id": info.get("id", "")}],
        "capped": False,
    }


def _search_tidal_until(title: str, deadline: float) -> list[dict] | None:
    """Resolve-pool worker: None (skipped, not checked) once the budget is spent."""
    if time.monotonic() >= deadline:
        return None
    return _search_tidal(title)


def _search_tidal(title: str, limit: int = RESOLVE_MATCHES_PER_TRACK) -> list[dict]:
    """Clean a YouTube title and return top Tidal track matches (serialized).
    The gateway retries 429s with backoff before giving up. Tidal errors are
    swallowed (right for the bulk resolve: one bad title must not sink the
    list); the alternatives endpoint calls the service directly instead."""
    query = _build_query(title)
    if not query:
        log.warning("Empty query for title: %r", title)
        return []

    try:
        matches = service.search_track_matches(query, limit=limit)
    except Exception as e:
        log.error("Tidal search failed for query %r: %s: %s", query, type(e).__name__, e)
        return []

    if not matches:
        log.info("No Tidal matches for query %r (title: %r)", query, title)
    else:
        log.debug("Found %d Tidal matches for query %r", len(matches), query)
    return matches[:limit]


class YouTubeResolveRequest(BaseModel):
    url: str


@router.post("/api/youtube/resolve")
def youtube_resolve(req: YouTubeResolveRequest):
    """Resolve a YouTube URL (video or playlist) to the best Tidal match per entry.

    Returns:
      {
        "type": "video" | "playlist",
        "title": "...",
        "tracks": [
          {
            "youtube_title": "...",
            "youtube_id": "...",
            "matches": [<one tidal track dict: the best match>],
          },
          ...
        ],
        "capped": bool,   # the entry list was cut at the cap
        "partial": bool,  # the time budget ran out before every entry was matched
      }

    Entries with no Tidal match are omitted. Alternatives for one entry come
    from GET /api/youtube/alternatives, on demand.
    Errors: 400 not a YouTube URL, 404 private/unavailable/missing, 502 other.
    """
    deadline = time.monotonic() + RESOLVE_BUDGET_S

    yt = _extract_youtube(req.url)

    entries = yt["entries"]
    capped = yt["capped"]
    if not entries:
        log.warning("No entries found for %s", req.url)
        return {
            "type": yt["type"],
            "title": yt["title"],
            "tracks": [],
            "capped": capped,
            "partial": False,
        }

    # Concurrent Tidal searches under the shared deadline
    log.info("Searching Tidal for %d entries from %r", len(entries), yt["title"])
    t_start = time.monotonic()
    results: list[dict | None] = [None] * len(entries)
    failed_titles: list[str] = []
    pool = ThreadPoolExecutor(max_workers=SEARCH_CONCURRENCY)
    try:
        futures = {
            pool.submit(_search_tidal_until, e["title"], deadline): i for i, e in enumerate(entries)
        }
        done, not_done = wait(futures, timeout=max(0.0, deadline - time.monotonic()))
    finally:
        # Queued searches are dropped; the (at most 3) running ones finish alone.
        pool.shutdown(wait=False, cancel_futures=True)
    partial = bool(not_done)
    for fut in done:
        idx = futures[fut]
        try:
            matches = fut.result()
        except Exception as e:
            log.error("Search future failed for %r: %s", entries[idx]["title"], e)
            matches = []
        if matches is None:  # skipped: the budget ran out before it started
            partial = True
            continue
        if matches:
            results[idx] = {
                "youtube_title": entries[idx]["title"],
                "youtube_id": entries[idx]["id"],
                "matches": matches[:RESOLVE_MATCHES_PER_TRACK],
            }
        else:
            failed_titles.append(entries[idx]["title"])

    tracks = [r for r in results if r is not None]
    elapsed = time.monotonic() - t_start
    log.info(
        "YouTube resolve complete: %d/%d matched in %.1fs%s",
        len(tracks),
        len(entries),
        elapsed,
        f" (partial: {len(not_done)} unchecked)" if partial else "",
    )
    if failed_titles:
        log.warning("Unmatched titles (%d): %s", len(failed_titles), "; ".join(failed_titles[:20]))
    return {
        "type": yt["type"],
        "title": yt["title"],
        "tracks": tracks,
        "capped": capped,
        "partial": partial,
    }


@router.get("/api/youtube/alternatives")
def youtube_alternatives(title: str = Query(..., max_length=MAX_TITLE_LEN)):
    """Up to 5 Tidal matches for one YouTube title, fetched when the user opens
    the alternatives dropdown. Same query cleaning as the resolve. An empty
    list means no match; a Tidal failure surfaces through the TidalError
    handler (not as an empty list)."""
    title = title.strip()
    if not title:
        raise HTTPException(400, "title required")
    query = _build_query(title)
    if not query:
        return {"matches": []}
    return {
        "matches": service.search_track_matches(query, limit=MAX_ALTERNATIVES)[:MAX_ALTERNATIVES]
    }
