# SPDX-License-Identifier: MIT
"""Stream store: makes a track exist as a plain FLAC file.

Owns a cache folder of plain `<id>.flac` files that the host fetches from the file listener
(`streamhttp.py`). `ensure(meta)` makes a track's file exist:

- TIDAL track: ask for its address (the resolver: a playbackinfo request, which tells TIDAL that
  this account plays now, so only the play path may call `ensure`), download every part in order
  with a small pool, then make a plain FLAC: a body that already starts with `fLaC` is kept as it
  is, FLAC in another container is rewrapped (`-c:a copy`), anything else (AAC) is decoded to
  FLAC. A failed download is retried once with a fresh address (signed addresses expire).
- Local track: `state.valid_local_relpath()` must pass, then a `.flac` is copied and anything
  else (or a `.flac` whose bytes are not FLAC) is decoded to FLAC.

Every file is built in a private work folder inside the cache and renamed into place, so a
half-written `<id>.flac` is never visible. ffmpeg runs from an argument list, never a shell.
"""

from __future__ import annotations

import logging
import os
import re
import shutil
import subprocess
import tempfile
import threading
import time
from concurrent.futures import ThreadPoolExecutor

from zeeflow_player import config, state

log = logging.getLogger("zeeflow_player.streamstore")

FLAC_MAGIC = b"fLaC"
DOWNLOAD_WORKERS = 4  # CDN downloads in flight at once per track
FETCH_RETRY_DELAY = 2.0  # seconds before the single fresh-resolve retry
FFMPEG_TIMEOUT = 900  # seconds; a long local transcode stays well inside
CHUNK = 256 * 1024
WORK_PREFIX = ".work-"
_NAME_RE = re.compile(r"^(\d{1,12})\.flac$")
# Source formats a FLAC can hold losslessly (a local file's extension;
# `routes_local.LOSSLESS_CODECS` is this set): a transcode of anything else is lossy at
# the source, whatever bit depth ffmpeg writes (it makes a lossy track's FLAC 24-bit).
LOSSLESS_EXTENSIONS = frozenset({"FLAC", "WAV", "AIFF", "ALAC", "APE", "WV"})
STREAMINFO_END = 42  # "fLaC" + block header (4) + the 34-byte STREAMINFO block


def parse_streaminfo(payload: bytes) -> dict | None:
    """(sample_rate, channels, bit_depth, total_samples) of a STREAMINFO block
    as a dict, or None if it is short or malformed. Spec section 8.2: bytes
    10..17 pack 20 bits rate | 3 bits channels-1 | 5 bits bps-1 | 36 bits samples."""
    if len(payload) < 18:
        return None
    packed = int.from_bytes(payload[10:18], "big")
    rate = packed >> 44
    if not rate:
        return None
    return {
        "sample_rate": rate,
        "channels": ((packed >> 41) & 0x7) + 1,
        "bit_depth": ((packed >> 36) & 0x1F) + 1,
        "total_samples": packed & 0xFFFFFFFFF,
    }


def read_streaminfo(path: str) -> dict | None:
    """The STREAMINFO of a plain FLAC file (the first metadata block, bytes 8..41),
    or None when the file is missing, short or not FLAC. Never raises: a cached
    file can be unlinked at any moment."""
    try:
        with open(path, "rb") as f:
            head = f.read(STREAMINFO_END)
    except OSError:
        return None
    if len(head) < STREAMINFO_END or head[:4] != FLAC_MAGIC:
        return None
    if head[4] & 0x7F != 0 or int.from_bytes(head[5:8], "big") != 34:  # STREAMINFO, 34 bytes
        return None
    return parse_streaminfo(head[8:])


def track_id_of(value) -> int:
    """A cache key: a positive integer. File names are built only from it."""
    if isinstance(value, bool):
        raise ValueError(f"invalid track id: {value!r}")
    tid = int(value)
    if tid <= 0 or tid >= 10**12:
        raise ValueError(f"invalid track id: {value!r}")
    return tid


def resolve_and_record(track_id: int):
    """The resolver in use: a playbackinfo request at the current quality, whose bit depth and
    sample rate are recorded so the UI never needs a playbackinfo call of its own."""
    from zeeflow_player.tidal import gateway as tidal_gateway
    from zeeflow_player.tidal import service as tidal_service

    quality = tidal_gateway.current_quality()
    src = tidal_gateway.resolve_stream(track_id, quality)
    tidal_service.record_stream_info(track_id, quality, src.bit_depth, src.sample_rate)
    return src


class _HttpFetcher:
    """Default CDN download: plain HTTP GET streamed to disk, one requests
    session per worker thread. The session refuses private and special-use
    addresses on every connection, redirects included (netguard.py)."""

    def __init__(self, timeout=(10, 60)):
        self._timeout = timeout
        self._local = threading.local()

    def _session(self):
        sess = getattr(self._local, "session", None)
        if sess is None:
            from zeeflow_player.netguard import guarded_session

            sess = guarded_session()
            self._local.session = sess
        return sess

    def __call__(self, url: str, out) -> None:
        with self._session().get(url, stream=True, timeout=self._timeout) as resp:
            resp.raise_for_status()
            for chunk in resp.iter_content(CHUNK):
                if chunk:
                    out.write(chunk)


class CacheCleared(RuntimeError):
    """A build was cancelled by clear() (the queue was replaced). Not a download
    failure: callers must not mark the track unavailable because of it."""


class FetchError(RuntimeError):
    """A CDN download failed (the one case that earns a fresh-resolve retry)."""


class StreamStore:
    def __init__(
        self,
        cache_dir: str | None = None,
        resolve=None,
        fetch=None,
        ffmpeg: str = "ffmpeg",
        retry_delay: float = FETCH_RETRY_DELAY,
        workers: int = DOWNLOAD_WORKERS,
    ):
        self.cache_dir = os.path.abspath(os.path.expanduser(cache_dir or config.STREAM_CACHE_DIR))
        self._resolve = resolve or resolve_and_record
        self._fetch = fetch or _HttpFetcher()
        self._ffmpeg = ffmpeg
        self._retry_delay = retry_delay
        self._workers = max(1, min(int(workers), DOWNLOAD_WORKERS))
        self._locks: dict[int, threading.Lock] = {}
        # id -> True when the published file was transcoded from a lossy source
        # (written with the file, under the publish lock; in memory only, since
        # start_stream() purges the cache at every start).
        self._lossy: dict[int, bool] = {}
        self._locks_guard = threading.Lock()
        # One limit of in-flight CDN requests for the whole store, so a play
        # fetch and a prefetch together still make at most DOWNLOAD_WORKERS.
        self._cdn_slots = threading.BoundedSemaphore(self._workers)
        # clear() bumps the generation; a build started before it never publishes.
        self._generation = 0
        self._publish_lock = threading.Lock()
        os.makedirs(self.cache_dir, exist_ok=True)
        self._sweep_work_dirs()

    # ---- cache view ------------------------------------------------------

    def path(self, track_id) -> str:
        return os.path.join(self.cache_dir, f"{track_id_of(track_id)}.flac")

    def has(self, track_id) -> bool:
        try:
            return os.path.isfile(self.path(track_id))
        except ValueError:
            return False

    def stream_format(self, track_id) -> dict | None:
        """What the cached file for `track_id` is: {sample_rate, bit_depth, lossy}
        from its STREAMINFO (42 bytes, no Tidal call), or None when it is not in
        the cache (or unreadable). `lossy` is the note of the build that published
        the file: a lossy source's FLAC says 24-bit, which it never had."""
        try:
            tid = track_id_of(track_id)
        except (TypeError, ValueError):
            return None
        # Under the publish lock, which a build holds from the note to the rename of its
        # file: the header and the note then describe the same published file.
        with self._publish_lock:
            info = read_streaminfo(self.path(tid))
            lossy = bool(self._lossy.get(tid, False))
        if info is None:
            return None
        return {
            "sample_rate": info["sample_rate"],
            "bit_depth": info["bit_depth"],
            "lossy": lossy,
        }

    def ids(self) -> set:
        out = set()
        try:
            names = os.listdir(self.cache_dir)
        except FileNotFoundError:
            return out
        for name in names:
            m = _NAME_RE.match(name)
            if m and int(m.group(1)) > 0:
                out.add(int(m.group(1)))
        return out

    def evict(self, track_id) -> bool:
        """Remove one cached file; waits for an ensure() of the same id.
        A listener already sending the file keeps its open descriptor."""
        tid = track_id_of(track_id)
        with self._lock(tid):
            return _unlink(self.path(tid))

    def discard(self, track_id) -> bool:
        """Remove one cached file without waiting for a build of the same id
        (never blocks the caller on a download). For a file that must not be
        served again: the next ensure() rebuilds it."""
        try:
            return _unlink(self.path(track_id))
        except ValueError:
            return False

    def clear(self) -> int:
        """Remove every cached file. A build already under way when clear()
        runs is invalidated: it does not publish its file afterwards."""
        with self._publish_lock:
            self._generation += 1
        n = 0
        for tid in self.ids():
            n += bool(self.evict(tid))
        return n

    def health(self) -> dict:
        """Cheap facts for /api/status: no file is written and no
        process is started (and never a Tidal call)."""
        return {
            "cache_writable": os.path.isdir(self.cache_dir)
            and os.access(self.cache_dir, os.W_OK | os.X_OK),
            "ffmpeg": shutil.which(self._ffmpeg) is not None,
        }

    # ---- ensure ----------------------------------------------------------

    def ensure(self, meta: dict, stale=None, on_dropped=None) -> str:
        """Blocking and idempotent: make `<id>.flac` exist and return its path.
        Serialized per track id: a concurrent second caller waits, then finds
        the file. Raises on failure, leaving nothing in the cache.

        `stale()` (optional) is asked inside the track lock: when true, the
        existing file is dropped and rebuilt, and `on_dropped()` runs right
        after the unlink, still inside the lock. A caller that marks a file
        suspect can therefore keep readers away from it until it is gone, and
        two concurrent retries rebuild once (the second finds the new file and
        `stale()` already false)."""
        tid = track_id_of(meta["id"])
        # The generation is read before waiting on the track lock: a caller
        # that was already waiting when clear() ran must not start a build
        # (and, with the production resolver, a playbackinfo declaration)
        # after the clear.
        with self._publish_lock:
            generation = self._generation
        with self._lock(tid):
            dst = self.path(tid)
            if stale is not None and stale():
                _unlink(dst)
                if on_dropped is not None:
                    on_dropped()
            if os.path.isfile(dst):
                return dst
            with self._publish_lock:
                if self._generation != generation:
                    raise CacheCleared(f"stream {tid}: cache cleared while waiting")
            work = tempfile.mkdtemp(prefix=f"{WORK_PREFIX}{tid}-", dir=self.cache_dir)
            try:
                t0 = time.monotonic()
                if meta.get("source") == "local":
                    out, lossy = self._build_local(tid, meta.get("file_path", ""), work)
                else:
                    out, lossy = self._build_tidal(tid, work)
                with self._publish_lock:
                    if self._generation != generation:
                        raise CacheCleared(f"stream {tid}: cache cleared during the build")
                    self._lossy[tid] = lossy
                    os.replace(out, dst)
                log.info(
                    "stream %d ready: %.1f MB in %.2fs",
                    tid,
                    os.path.getsize(dst) / 1e6,
                    time.monotonic() - t0,
                )
                return dst
            finally:
                shutil.rmtree(work, ignore_errors=True)

    def ensure_async(self, meta: dict, callback):
        """Run ensure() on a worker thread; callback(ok: bool, err: str|None)."""

        def _work():
            try:
                self.ensure(meta)
                callback(True, None)
            except Exception as e:
                callback(False, str(e))

        threading.Thread(target=_work, daemon=True).start()

    # ---- internals -------------------------------------------------------

    def _lock(self, tid: int) -> threading.Lock:
        with self._locks_guard:
            lock = self._locks.get(tid)
            if lock is None:
                lock = self._locks[tid] = threading.Lock()
            return lock

    def _sweep_work_dirs(self):
        """Work dirs left by a crash of an earlier process."""
        for name in os.listdir(self.cache_dir):
            if name.startswith(WORK_PREFIX):
                shutil.rmtree(os.path.join(self.cache_dir, name), ignore_errors=True)

    def _build_tidal(self, tid: int, work: str) -> tuple[str, bool]:
        """(path of the plain FLAC, whether its source was lossy)."""
        src = self._resolve(tid)
        try:
            body = self._download(src, work)
        except FetchError as e:
            log.warning("stream %d download failed (%s), re-resolving once", tid, e)
            if self._retry_delay:
                time.sleep(self._retry_delay)
            src = self._resolve(tid)
            body = self._download(src, work)
        out = os.path.join(work, "out.flac")
        if _starts_with_flac(body):
            return body, False
        if "flac" in (getattr(src, "codec", "") or "").lower():
            self._ffmpeg_to_flac(body, out, copy=True)
            return out, False
        self._ffmpeg_to_flac(body, out, copy=False)  # the AAC fallback
        return out, True

    def _download(self, src, work: str) -> str:
        """Download every URL of the source, in order, into one file.
        Each URL streams to its own part file (a hi-res track is up to a few
        hundred MB, never held in memory), then the parts are joined."""
        urls = list(getattr(src, "urls", None) or [])
        if not urls:
            raise RuntimeError("stream source has no URLs")
        parts_dir = tempfile.mkdtemp(prefix="parts-", dir=work)
        parts = [os.path.join(parts_dir, f"{i:05d}") for i in range(len(urls))]

        def _one(i):
            with self._cdn_slots, open(parts[i], "wb") as f:
                self._fetch(urls[i], f)
            if os.path.getsize(parts[i]) == 0:
                raise FetchError("empty part")

        failure = None
        with ThreadPoolExecutor(min(self._workers, len(urls))) as pool:
            futures = [pool.submit(_one, i) for i in range(len(urls))]
            for i, fut in enumerate(futures):
                try:
                    fut.result()
                except Exception as e:
                    # Never the exception text: requests puts the signed CDN
                    # URL in it, and this message reaches logs and callers.
                    failure = f"part {i + 1}/{len(urls)}: {_describe(e)}"
                    break
            if failure is not None:
                for fut in futures:
                    fut.cancel()
        if failure is not None:
            # raised outside the except block: no chained exception carries the URL
            raise FetchError(failure)
        body = os.path.join(work, "body.bin")
        with open(body, "wb") as out:
            for p in parts:
                with open(p, "rb") as f:
                    shutil.copyfileobj(f, out, CHUNK)
        shutil.rmtree(parts_dir, ignore_errors=True)
        return body

    def _build_local(self, tid: int, rel: str, work: str) -> tuple[str, bool]:
        """(path of the plain FLAC, whether the source file is a lossy format:
        decided by its extension, since a transcoded .wav is still lossless)."""
        if not isinstance(rel, str) or not state.valid_local_relpath(rel):
            raise RuntimeError(f"Rejected unsafe local path: {rel!r}")
        src = os.path.realpath(os.path.join(state.MUSIC_ROOT, rel))
        if not os.path.isfile(src):
            raise RuntimeError(f"Local file not found: {rel!r}")
        out = os.path.join(work, "out.flac")
        lossy = os.path.splitext(src)[1].lstrip(".").upper() not in LOSSLESS_EXTENSIONS
        if src.lower().endswith(".flac"):
            copy = os.path.join(work, "copy.flac")
            shutil.copyfile(src, copy)
            if _starts_with_flac(copy):
                return copy, False
            log.warning("stream %d: %r is not FLAC inside, transcoding", tid, rel)
            self._ffmpeg_to_flac(copy, out, copy=False)
            lossy = True  # its real codec is unknown (an MP3 named .flac): claim no depth
        else:
            self._ffmpeg_to_flac(src, out, copy=False)
        return out, lossy

    def _ffmpeg_to_flac(self, src: str, dst: str, copy: bool):
        cmd = [
            self._ffmpeg,
            "-nostdin",
            "-hide_banner",
            "-loglevel",
            "error",
            "-y",
            "-i",
            os.path.abspath(src),
            "-map",
            "0:a:0",
            "-vn",
            "-c:a",
            "copy" if copy else "flac",
            "-f",
            "flac",
            os.path.abspath(dst),
        ]
        try:
            res = subprocess.run(
                cmd,
                stdin=subprocess.DEVNULL,
                capture_output=True,
                timeout=FFMPEG_TIMEOUT,
                check=False,
            )
        except (OSError, subprocess.TimeoutExpired) as e:
            raise RuntimeError(f"ffmpeg failed: {e}") from e
        if res.returncode != 0:
            err = res.stderr.decode(errors="replace").strip()[-300:]
            raise RuntimeError(f"ffmpeg {'remux' if copy else 'transcode'} failed: {err}")
        if not _starts_with_flac(dst):
            raise RuntimeError("ffmpeg output is not FLAC")


class UnavailableStore:
    """Stands in for the store when it could not be created at startup (cache
    directory unusable): nothing is cached, every ensure() fails with a clear
    reason, and /api/status says so. The control app stays up."""

    cache_dir = ""

    def __init__(self, reason: str = "stream store unavailable"):
        self.reason = reason

    def ensure(self, meta, stale=None, on_dropped=None):
        raise RuntimeError(f"stream store unavailable: {self.reason}")

    def has(self, track_id):
        return False

    def stream_format(self, track_id):
        return None

    def ids(self):
        return set()

    def evict(self, track_id):
        return False

    def discard(self, track_id):
        return False

    def clear(self):
        return 0

    def health(self):
        return {"cache_writable": False, "ffmpeg": False}


def _describe(e: Exception) -> str:
    """An error summary safe to log: HTTP status or exception type, no URL."""
    if isinstance(e, FetchError):
        return str(e)
    status = getattr(getattr(e, "response", None), "status_code", None)
    if status is not None:
        return f"HTTP {status}"
    return type(e).__name__


def _unlink(path: str) -> bool:
    """True when the file is gone because of us. Windows does not let go of a file somebody is
    still reading (the host, fetching it): it stays, whole and valid, for a later pass."""
    try:
        os.unlink(path)
        return True
    except FileNotFoundError:
        return False
    except PermissionError:
        log.info("%s is still being read: left for later", os.path.basename(path))
        return False


def _starts_with_flac(path: str) -> bool:
    try:
        with open(path, "rb") as f:
            return f.read(4) == FLAC_MAGIC
    except OSError:
        return False
