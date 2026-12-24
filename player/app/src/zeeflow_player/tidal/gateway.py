# SPDX-License-Identifier: MIT
"""The single doorway to TIDAL.

Every call — tidalapi's own and plain HTTP — goes through here, so the limit of calls at once, the
waiting on 429 and the refresh of the login on 401 each exist exactly once. `resolve_stream()`
turns a track id into the ordered list of addresses of its audio, which is what the stream store
(`streamstore.py`) downloads.

tidalapi's own calls refresh the login internally (in memory only); the plain HTTP helpers here do
it on 401 and save it (auth_tidal.save_session), so a restart need not refresh again at once.
"""

import base64
import json
import logging
import threading
import time
import xml.etree.ElementTree as ET
from collections.abc import Callable
from dataclasses import dataclass
from typing import Any

import requests
from tidalapi.exceptions import ObjectNotFound, TooManyRequests

from zeeflow_player import auth_tidal, state
from zeeflow_player.tidal.errors import AuthRequired, NotFound, NotLoggedIn, RateLimited, Upstream

log = logging.getLogger(__name__)

V1_BASE = "https://api.tidal.com/v1/"
V2_BASE = "https://api.tidal.com/v2/"
# v2 view-all returns 400 without this header even with a valid token
TIDAL_CLIENT_VERSION = "2026.3.3"

MAX_CONCURRENT = 3  # about three at once, with backoff, never got us refused
RETRIES_429 = 3
BACKOFF_BASE = 0.8  # seconds; exponential fallback when Tidal sends no Retry-After
RETRY_AFTER_CAP = 15  # never park a request thread longer than this per attempt

_sem = threading.BoundedSemaphore(MAX_CONCURRENT)
_refresh_lock = threading.Lock()
_sleep = time.sleep  # patchable in tests


def session() -> Any:
    """The live tidalapi session, or NotLoggedIn while there is none."""
    s = state.tidal_session
    if s is None:
        raise NotLoggedIn("Not logged in to TIDAL (or TIDAL does not answer)")
    return s


def call(fn: Callable[..., Any], *args: Any, **kwargs: Any) -> Any:
    """Run a tidalapi callable under the shared semaphore with 429 retry.

    Maps library exceptions into the gateway taxonomy: ObjectNotFound ->
    NotFound, TooManyRequests -> retry then RateLimited. Everything else
    propagates unchanged (the route catch-alls still apply).
    """
    delay = BACKOFF_BASE
    for attempt in range(RETRIES_429 + 1):
        try:
            with _sem:
                return fn(*args, **kwargs)
        except ObjectNotFound as e:
            raise NotFound(str(e) or "Not found on Tidal") from e
        except TooManyRequests as e:
            wait = e.retry_after if e.retry_after and e.retry_after > 0 else delay
        except requests.HTTPError as e:
            # Some library paths leak the raw HTTPError instead of mapping it.
            status = getattr(e.response, "status_code", None)
            if status == 404:
                raise NotFound("Not found on Tidal") from e
            if status != 429:
                raise
            headers = e.response.headers if e.response is not None else {}
            wait = float(headers.get("Retry-After", 0) or 0) or delay
        if attempt >= RETRIES_429 or wait > RETRY_AFTER_CAP:
            raise RateLimited(retry_after=wait)
        log.warning("Tidal 429 (attempt %d/%d), retrying in %.1fs", attempt + 1, RETRIES_429, wait)
        _sleep(wait)
        delay *= 2


def call_once(fn: Callable[..., Any], *args: Any, **kwargs: Any) -> Any:
    """Run a tidalapi WRITE once under the shared semaphore, never retried: a tidalapi write
    re-reads its object after the mutation, so a retry after a 429 or a dropped connection
    could replay a write that already landed (a second playlist, a doubled add). Every failure
    is a TidalError: ObjectNotFound / HTTP 404 -> NotFound, a 429 -> RateLimited at once (the
    write's outcome is unknown), any other HTTP or transport failure -> Upstream (no response
    text in the message)."""
    try:
        with _sem:
            return fn(*args, **kwargs)
    except ObjectNotFound as e:
        raise NotFound(str(e) or "Not found on Tidal") from e
    except TooManyRequests as e:
        raise RateLimited(retry_after=e.retry_after or 0.0) from e
    except requests.HTTPError as e:
        status = getattr(e.response, "status_code", None)
        if status == 404:
            raise NotFound("Not found on Tidal") from e
        if status == 429:
            raise RateLimited() from e
        raise Upstream(f"Tidal refused the write (HTTP {status})") from e
    except requests.RequestException as e:
        raise Upstream(f"Tidal unreachable during the write ({type(e).__name__})") from e


# --- Raw HTTP (v1/v2 endpoints the library lacks or gets wrong) ---


def _refresh_session_token(sess):
    """Refresh the access token and persist it. Serialized so a burst of 401s
    triggers one refresh, not N."""
    with _refresh_lock:
        try:
            if not sess.token_refresh(sess.refresh_token):
                raise AuthRequired("Tidal refresh token rejected — re-auth required")
            auth_tidal.save_session(sess)
        except AuthRequired:
            raise
        except Exception as e:
            raise AuthRequired(f"Tidal token refresh failed: {e}") from e


def _http_get(url: str, params=None, headers=None, timeout: float = 15):
    """GET under the semaphore with the 429 policy and one 401 refresh+retry."""
    sess = session()
    hdrs = {"Authorization": f"Bearer {sess.access_token}"}
    if headers:
        hdrs.update(headers)
    delay = BACKOFF_BASE
    attempt = 0
    refreshed = False
    while True:
        with _sem:
            resp = requests.get(url, params=params, headers=hdrs, timeout=timeout)
        if resp.status_code == 200:
            return resp
        if resp.status_code == 401 and not refreshed:
            log.info("Tidal 401 on %s — refreshing access token", url)
            _refresh_session_token(sess)
            hdrs["Authorization"] = f"Bearer {sess.access_token}"
            refreshed = True
            continue
        if resp.status_code == 404:
            raise NotFound(f"Tidal 404: {url}")
        if resp.status_code == 429:
            wait = float(resp.headers.get("Retry-After", 0) or 0) or delay
            if attempt >= RETRIES_429 or wait > RETRY_AFTER_CAP:
                raise RateLimited(retry_after=wait)
            attempt += 1
            log.warning(
                "Tidal 429 on %s (attempt %d/%d), retrying in %.1fs",
                url,
                attempt,
                RETRIES_429,
                wait,
            )
            _sleep(wait)
            delay *= 2
            continue
        raise Upstream(f"Tidal HTTP {resp.status_code} for {url}: {resp.text[:200]}")


def v1_get(path: str, params=None, timeout: float = 10) -> dict:
    """GET api.tidal.com/v1/<path>; countryCode injected."""
    p = {"countryCode": session().country_code}
    if params:
        p.update(params)
    return _http_get(V1_BASE + path, params=p, timeout=timeout).json()


def v2_get(path: str, params=None, timeout: float = 15) -> dict:
    """GET api.tidal.com/v2/<path>; countryCode + client-version gate header."""
    p = {"countryCode": session().country_code}
    if params:
        p.update(params)
    return _http_get(
        V2_BASE + path,
        params=p,
        timeout=timeout,
        headers={
            "x-tidal-client-version": TIDAL_CLIENT_VERSION,
            "Accept": "application/json",
        },
    ).json()


# --- Stream resolution (what the stream store downloads) ---

# app quality names (state.QUALITY_MAP keys / DB setting) -> API enum strings
QUALITY_TO_API = {"lossless": "LOSSLESS", "hi_res": "HI_RES_LOSSLESS"}


def current_quality() -> str:
    """App-level quality name ("lossless"/"hi_res") from the live session.
    This is the only place that holds it; every fetch resolves at whatever this says right now."""
    return state.QUALITY_NAMES.get(session().audio_quality, "hi_res")


@dataclass
class StreamSource:
    track_id: int
    quality: str  # audioQuality actually served (ceiling, not guarantee)
    codec: str  # "flac", "mp4a.40.2", ...
    kind: str  # "bts" (single URL) | "dash" (init + numbered segments)
    urls: list  # ordered download URLs; concatenating the payloads = the file
    bit_depth: int | None
    sample_rate: int | None
    replay_gain: float | None
    peak: float | None
    # dash only — the compact form (the stream store reads the expanded
    # `urls` list, not this)
    # (init URL + $Number$ template + start + count instead of N URLs)
    init_url: str | None = None
    media_template: str | None = None
    start_number: int | None = None
    seg_count: int | None = None


def playback_info(track_id: int, api_quality: str) -> dict:
    """Raw playbackinfopostpaywall response. api_quality is the API enum
    string (LOSSLESS / HI_RES_LOSSLESS...)."""
    return v1_get(
        f"tracks/{track_id}/playbackinfopostpaywall",
        params={"playbackmode": "STREAM", "audioquality": api_quality, "assetpresentation": "FULL"},
    )


def resolve_stream(track_id: int, quality: str = "hi_res") -> StreamSource:
    """Track id -> ordered CDN URLs + codec info, manifest format abstracted
    away. `quality` accepts app names ("hi_res") or API strings."""
    api_q = QUALITY_TO_API.get(quality, quality)
    info = playback_info(track_id, api_q)
    manifest = base64.b64decode(info["manifest"])
    mime = info.get("manifestMimeType", "")
    dash = None
    if "dash" in mime:
        kind = "dash"
        codec, urls, dash = _parse_mpd(manifest)
    elif "bts" in mime or "vnd.tidal" in mime:
        kind = "bts"
        bts = json.loads(manifest)
        if (bts.get("encryptionType") or "NONE") != "NONE":
            raise Upstream(
                f"Track {track_id}: encrypted stream ({bts['encryptionType']}) — unsupported"
            )
        codec = bts.get("codecs", "")
        urls = list(bts.get("urls") or [])
    else:
        raise Upstream(f"Track {track_id}: unknown manifest type {mime!r}")
    if not urls:
        raise Upstream(f"Track {track_id}: manifest contained no URLs")
    return StreamSource(
        track_id=track_id,
        quality=info.get("audioQuality", ""),
        codec=codec,
        kind=kind,
        urls=urls,
        bit_depth=info.get("bitDepth"),
        sample_rate=info.get("sampleRate"),
        replay_gain=info.get("trackReplayGain"),
        peak=info.get("trackPeakAmplitude"),
        **(dash or {}),
    )


def _find_all(elem, tag: str) -> list:
    """Namespace-agnostic descendant search (MPDs use the DASH default ns)."""
    return [e for e in elem.iter() if e.tag.rsplit("}", 1)[-1] == tag]


def _parse_mpd(xml_bytes: bytes) -> tuple[str, list, dict]:
    """MPEG-DASH MPD -> (codec, [init_url, seg1_url, ...], compact-form dict).

    SegmentTimeline count = sum(r+1) over <S> entries; $Number$ runs from
    startNumber. ElementTree
    decodes &amp; for us. The expanded urls list is what the stream store downloads;
    the compact dict is kept for callers that want the template form.
    """
    try:
        root = ET.fromstring(xml_bytes)
    except ET.ParseError as e:
        raise Upstream(f"Unparseable DASH manifest: {e}") from e
    reps = _find_all(root, "Representation")
    if not reps:
        raise Upstream("DASH manifest has no Representation")
    rep = reps[0]
    codec = rep.get("codecs", "")
    templates = _find_all(rep, "SegmentTemplate") or _find_all(root, "SegmentTemplate")
    if not templates:
        raise Upstream("DASH manifest has no SegmentTemplate")
    tmpl = templates[0]
    media = tmpl.get("media", "")
    if "$Number$" not in media:
        raise Upstream("DASH media template lacks $Number$")
    start = int(tmpl.get("startNumber", "1"))
    total = sum(int(s.get("r", "0")) + 1 for s in _find_all(tmpl, "S")) or 1
    urls = []
    init = tmpl.get("initialization", "")
    if init:
        urls.append(init)
    urls.extend(media.replace("$Number$", str(n)) for n in range(start, start + total))
    return (
        codec,
        urls,
        {
            "init_url": init or None,
            "media_template": media,
            "start_number": start,
            "seg_count": total,
        },
    )
