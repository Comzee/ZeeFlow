# SPDX-License-Identifier: MIT
"""The player core: one thread that owns all playback state.

The core owns the queue, the active row, the player mode and every command to the host. Everything
else (route handlers, the watcher of the host's event stream, the prefetch thread, download
workers) either puts a command or event into the core's mailbox or reads the immutable snapshot
the core publishes after every transition. Readers never lock: they read whole snapshot dicts
that are swapped in at once.

A newer wish of the user replaces an older one by an epoch counter: every playback command raises
it, and a download that finishes late (_TrackReady) carries the epoch it was born under and is
ignored if that has passed.

The host is followed by its state alone: every play of a queue row has an item id of its own, and
the host says which item it is on. `_follow` compares that with what the core asked for, after
every command and every event.

Downloads never run on the core thread. The core hands them to worker threads through
DownloadManager and stays responsive. The only store I/O it does itself is clearing the cache.
"""

import contextlib
import json
import logging
import os
import queue as _queuemod
import random
import threading
import time
import uuid
from typing import Any, ClassVar

from zeeflow_player import config, db, lifecycle, state, streamhttp, streamstore
from zeeflow_player.host import HostError, HostNotSet, HostRefused, HostUnreachable
from zeeflow_player.state import PlayerState
from zeeflow_player.tidal import errors as tidal_errors
from zeeflow_player.tidal import service as tidal_service

log = logging.getLogger(__name__)

MAX_CACHED = 2
WINDOW_BEHIND = 0
# Seconds of pause after which a host that streams while it plays may have lost its connection to
# our file: load again and seek. A host that keeps the whole track in RAM does not need it.
LONG_PAUSE_THRESHOLD = 30.0
MAX_AUTO_SKIPS = 10
# A stop this close to the end of the track is its end (`_was_at_the_end`).
END_TOLERANCE_S = 3.0
RECONNECT_DELAYS_S = (0.5, 1.0, 2.0, 5.0)
# The key an entry carries while the queue is shuffled: its place in the order before the
# shuffle (the way back for shuffle OFF), stored in the entry's own metadata so the one
# transaction that saves the queue saves both orders. Server-owned: `_stamp` discards a client's.
RANK_KEY = "unshuffled_pos"
# What the host reports about a track that the track itself is to blame for: mark it and go on to
# the next. Everything else is a fault of host, network or output: stop and say so.
TRACK_FAULTS = frozenset({"bad_audio", "track_too_large", "rate_not_supported"})


class PlayerError(Exception):
    """Command failed in a way the client should see as an HTTP error."""

    def __init__(self, status: int, detail: str, code: str | None = None):
        super().__init__(detail)
        self.status = status
        self.detail = detail
        self.code = code


# --- Pure helpers (unit-tested) ---


def window_range(idx: int, qlen: int) -> tuple[int, int]:
    """(start, end) indices of the download window around idx."""
    start = max(0, idx - WINDOW_BEHIND)
    end = min(qlen, idx + (MAX_CACHED - WINDOW_BEHIND - 1) + 1)
    return start, end


def play_window(idx: int, next_idx: int | None, qlen: int) -> list[int]:
    """The queue indices the stream cache keeps and the prefetch fills, in fetch order: the
    current entry and the core's next one (the neighbour in the queue, repeat-all's wrap to the
    top), so the entry the output gets queued is the one cached. With no other next (repeat one,
    the end of the queue) it is the download window around idx."""
    if not (0 <= idx < qlen):
        return []
    if next_idx is not None and next_idx != idx and 0 <= next_idx < qlen:
        return [idx, next_idx]
    start, end = window_range(idx, qlen)
    return list(range(start, end))


def matched_trim(track_meta, baseline: int) -> float:
    """Loudness matching: how much quieter (dB, never above 0) the host plays this track. The
    baseline plus the track's replay gain; a track without one plays at the baseline."""
    rg = track_meta.get("replay_gain") if track_meta else None
    try:
        rg = float(rg) if rg is not None else 0.0
    except (TypeError, ValueError):
        rg = 0.0
    if rg != rg:  # NaN
        rg = 0.0
    return max(-60.0, min(0.0, round(baseline + rg, 2)))


def seed_entry_ids(queue: list[dict]) -> int:
    """Give every queue entry a stable identity: an entry without an id gets one stamped here;
    returns the next free id. Called on
    the restored queue before the core starts (single-threaded at that point)."""
    existing = [t["entry_id"] for t in queue if isinstance(t.get("entry_id"), int)]
    next_id = max(existing) + 1 if existing else 1
    for t in queue:
        if not isinstance(t.get("entry_id"), int):
            t["entry_id"] = next_id
            next_id += 1
    return next_id


def seed_shuffle(queue: list[dict]) -> bool:
    """Shuffle is derived from the restored queue: an entry that carries the rank key
    (`unshuffled_pos`, its place in the order before the shuffle) is part of a shuffled queue,
    and shuffle reads on when the queue holds any rank. A queue where only some entries carry
    one (or a rank that is not a whole number) is made whole: the others take the next ranks, in
    queue order, as entries added while shuffled do. No valid rank at all: shuffle is off and
    the stray keys go. Returns whether shuffle is on. Called on the restored queue before the
    core starts (single-threaded at that point), like `seed_entry_ids`."""
    ranks = [t[RANK_KEY] for t in queue if _is_rank(t.get(RANK_KEY))]
    if not ranks:
        for t in queue:
            t.pop(RANK_KEY, None)
        return False
    nxt = max(ranks) + 1
    for t in queue:
        if not _is_rank(t.get(RANK_KEY)):
            t[RANK_KEY] = nxt
            nxt += 1
    return True


def _is_rank(value) -> bool:
    return isinstance(value, int) and not isinstance(value, bool) and value >= 0


def local_stream_info(track: dict) -> dict:
    """stream_info for a local track, from the `audio` dict the browse
    serializer probed out of the file. Same bit_depth/sample_rate keys as a
    Tidal stream, plus codec/bitrate/lossless which only local playback has
    (the frontend renders those as "FLAC · 24-bit · 48 kHz · 1,841 kbps").
    Entries without `audio` (unreadable file) keep the all-None shape."""
    audio = track.get("audio") or {}
    if not isinstance(audio, dict) or not audio.get("sample_rate"):
        return {"bit_depth": None, "sample_rate": None}
    return {
        "bit_depth": audio.get("bit_depth"),
        "sample_rate": audio.get("sample_rate"),
        "codec": audio.get("codec"),
        "bitrate": audio.get("bitrate"),
        "lossless": bool(audio.get("lossless")),
    }


def _local_format_info(track: dict, fmt: dict) -> dict:
    """stream_info for a local track that has no usable `audio` probe, from the
    cached FLAC's STREAMINFO (`fmt`, `StreamStore.stream_format`). The source's
    extension decides lossless: the depth of a transcoded lossy file is ffmpeg's,
    never the source's, so only a lossless source shows one."""
    ext = os.path.splitext(str(track.get("file_path") or ""))[1].lstrip(".").upper()
    lossless = not fmt["lossy"]
    return {
        "bit_depth": fmt["bit_depth"] if lossless else None,
        "sample_rate": fmt["sample_rate"],
        # a lossy note on a lossless-looking extension is a file that lies (an MP3 named
        # .flac): its codec is unknown, so none is claimed
        "codec": None if (ext in streamstore.LOSSLESS_EXTENSIONS and not lossless) else ext or None,
        "bitrate": None,
        "lossless": lossless,
    }


def _tidal_format_info(fmt: dict) -> dict:
    """stream_info for a Tidal track from the cached FLAC. A track served lossy
    (the AAC fallback, transcoded to FLAC) keeps the rate and no bit depth."""
    if fmt["lossy"]:
        return {"bit_depth": None, "sample_rate": fmt["sample_rate"], "lossless": False}
    return {"bit_depth": fmt["bit_depth"], "sample_rate": fmt["sample_rate"]}


def cached_stream_format(track_id) -> dict | None:
    """The cached FLAC's format for the poll, or None (not cached, no store, a read
    error). Reads 42 bytes on every call: the file can be replaced by a rebuild at
    another quality, so nothing about it is memoized. Never raises (a raise in the
    poll freezes the UI state), and never makes a Tidal call."""
    try:
        fn = getattr(getattr(downloads, "store", None), "stream_format", None)
        return fn(track_id) if fn is not None else None
    except Exception:
        return None


def current_stream_info(track: dict, state_str: str) -> dict:
    """The status payload's stream_info for the playing track: the file the host plays
    first (its STREAMINFO), then the recorded or fetched playbackinfo answer."""
    if track.get("source") == "local":
        info = local_stream_info(track)
        if info.get("sample_rate"):
            return info
        fmt = cached_stream_format(track["id"])
        return _local_format_info(track, fmt) if fmt else info
    fmt = cached_stream_format(track["id"])
    if fmt:
        return _tidal_format_info(fmt)
    # Fetching playbackinfo tells Tidal "this device is now playing" and kicks the
    # account's other devices off: a paused player sitting here overnight must not
    # do that, so paused ("1") gets cache-or-nothing.
    return tidal_service.stream_info(track["id"], allow_fetch=(state_str == "2"))


def build_status(ui: dict, snap: dict) -> dict:
    """The slim status: the fast-changing player state only. The queue itself is fetched
    separately when queue_version changes. Served by GET /api/player/status and the live stream."""
    s = dict(ui)
    # The entry the core holds as active comes from the core's own snapshot, which is newer than
    # the last pass of the status thread: a skip shows at once.
    idx = snap["active_index"]
    current = snap["queue"][idx] if 0 <= idx < len(snap["queue"]) else None
    if (current or {}).get("id") != (ui.get("current_track") or {}).get("id"):
        s["stream_info"] = None  # that format belongs to another track
    s["track_index"] = idx
    s["current_track"] = current
    s["queue_length"] = len(snap["queue"])
    s["queue_version"] = snap["queue_version"]
    # What the banner shows: {output, reason, code}, None when all is well.
    s["host_fault"] = snap.get("host_fault")
    return s


# --- Commands (routes construct these and pass them to run()) ---


class _Cmd:
    def __init__(self, **kw):
        self.__dict__.update(kw)
        self.done = threading.Event()
        self.result = None
        self.error = None


class PlayNew(_Cmd):
    pass  # meta


class Resume(_Cmd):
    pass


class Pause(_Cmd):
    pass


class Stop(_Cmd):
    pass  # [expect_output]


class Next(_Cmd):
    pass


class Prev(_Cmd):
    pass


class QueueAdd(_Cmd):
    pass  # meta


class QueueAddBulk(_Cmd):
    pass  # tracks, play


class QueuePlay(_Cmd):
    pass  # entry_id | index (None -> saved index or 0)


class QueueClear(_Cmd):
    pass


class QueueUndoClear(_Cmd):
    pass  # one-shot undo of the last QueueClear


class QueueRemove(_Cmd):
    pass  # entry_id | index (index: internal/tests only)


class SetRepeat(_Cmd):
    pass  # mode


class SetShuffle(_Cmd):
    pass  # enabled


class SetVolumeMatch(_Cmd):
    pass  # enabled, baseline


class SwitchOutput(_Cmd):
    pass  # name


class Seek(_Cmd):
    pass  # position


class SetVolume(_Cmd):
    pass  # value[, expect_output, from_value, allow_large_step]


class SetDsp(_Cmd):
    pass  # output, choose {kind: option id}, when ("next_track" or "now")


class Listening(_Cmd):
    pass  # body for the host's listening test, prepare (make the versions) or not (take the test)


class TakeControl(_Cmd):
    pass  # the user said yes: take the host from another player


class MarkUnavailable(_Cmd):
    pass  # track_id[, entry_id: only that queue entry]


# Internal events (submitted by the watcher thread and the download workers)
class _TrackReady(_Cmd):
    pass  # idx, track_id, epoch, ok, err


class _HostStatus(_Cmd):
    pass  # the host's state changed (it is in host.latest)


class _HostDown(_Cmd):
    pass  # failure: the event stream is lost and the host does not answer


class _SyncNext(_Cmd):
    pass  # the prefetch cached a track: the core may now queue the next entry on the host


def _fault_reason(e: Exception) -> str:
    """The banner's text: what failed, and what to look at."""
    code = getattr(e, "code", "")
    if isinstance(e, HostNotSet):
        return str(e)
    if isinstance(e, HostUnreachable):
        return f"The host is not answering: {e}. Check that it is on and HOST_URL is right."
    return {
        "output_unavailable": f"The output is not available ({e}). Check that the target is on.",
        "output_lost": f"The host lost the output ({e}). Check that the target is on.",
        "out_of_reach": f"{str(e)[:1].upper()}{str(e)[1:].rstrip('.')}. "
        "Turn it down at the amplifier.",
        "fetch_failed": f"The host could not fetch the track from this player ({e}). Check "
        "STREAM_BASE_URL, STREAM_ALLOWED_CLIENTS and the firewall.",
        "url_not_allowed": f"The host may not fetch from this player ({e}). Add this player's "
        "STREAM_BASE_URL to the origins the host allows.",
        "unauthorized": "The host does not accept this player's token: check HOST_TOKEN.",
        "forbidden": f"The host refuses this player at this address ({e}). Check HOST_URL, and "
        "the host's own names and listeners.",
        "dsp_failed": f"The host's DSP failed ({e}). Choose another filter or format.",
        "superseded": "Another player has taken control of the host.",
        "session_held": "Another player controls the host.",
        "host_restarted": "The host has restarted: press Play to go on. Its level is back at "
        "the start level.",
    }.get(code, f"The host refused: {e}")


def _host_fault_of(error: dict) -> HostRefused:
    """A `last_error` of the host."""
    code = str(error.get("code"))
    return HostRefused(503, code, str(error.get("detail") or code))


def _entry_id_of(item: dict) -> int:
    """The queue entry a host item was made for (`_make_item`)."""
    return int(item["item_id"].split("-")[1])


# --- Download manager: which files are in the cache, and who relies on them ---


def stream_uri(track_id) -> str:
    """The address the host fetches a cached track from: the file listener (streamhttp.py)."""
    return f"{config.stream_base_url()}/t/{track_id}.flac"


class DownloadManager:
    """Drives the stream store (`streamstore.StreamStore`): fetch, convert,
    cache. Downloader-domain state, deliberately outside the core: both the
    core (active track) and the prefetch thread use it concurrently.

    What is cached is read from the store (the cache directory) every time,
    never mirrored in memory: a mirror updated after the store's own lock was
    released could outlive an eviction or a clear and send the host a URL for a
    file that is gone. Files are published atomically, so a listed file is
    complete. Per-track serialization lives in the store.

    Two small sets live here, guarded by one lock that never covers a download
    (only the quick unlink of an eviction):
    - protected: ids the core is relying on (the play window). evict() leaves
      them alone, checked under the lock, so a prefetch pass that started under
      an older queue cannot delete the file the host is about to fetch.
    - suspect: ids the host failed on (`forget`). They count as not downloaded;
      the next ensure() rebuilds them. Nothing is deleted at forget time.

    The Tidal manifest is resolved by the store's resolver (the gateway, at the
    session's current quality: the play path, a playbackinfo request)."""

    def __init__(self, store):
        self.store = store
        self._guard = threading.Lock()
        self._protected = frozenset()
        self._suspect = set()

    def protect(self, track_ids):
        """Replace the protected set (called by the core on its own thread)."""
        with self._guard:
            self._protected = frozenset(track_ids)

    def is_downloaded(self, track_id: int) -> bool:
        with self._guard:
            if track_id in self._suspect:
                return False
        return self.store.has(track_id)

    def downloaded_ids(self) -> set:
        with self._guard:
            suspect = set(self._suspect)
        return self.store.ids() - suspect

    def cached_ids(self) -> set:
        """Every file in the cache, suspect ones included (for eviction)."""
        return self.store.ids()

    def ensure(self, meta: dict):
        """Blocking: make sure the track is in the cache. Raises on failure
        (`streamstore.CacheCleared` when a queue replacement cancelled the
        build). Serialized per track id by the store: a concurrent second
        caller waits, then finds the file. A suspect id is rebuilt: its file
        is dropped first, under that lock (this is the retry, not the failure)."""
        track_id = meta["id"]

        def stale():
            with self._guard:
                return track_id in self._suspect

        def dropped():
            with self._guard:
                self._suspect.discard(track_id)

        # The store asks stale() inside the track's lock. The id stays suspect
        # (not downloaded to any reader) until the old file is unlinked, and a
        # second concurrent retry finds the rebuilt file, not a stale flag.
        self.store.ensure(meta, stale=stale, on_dropped=dropped)

    def ensure_async(self, meta: dict, callback):
        """Run ensure() on a worker thread; callback(ok: bool, err: str|None)."""

        def _work():
            try:
                self.ensure(meta)
                callback(True, None)
            except Exception as e:
                callback(False, str(e))

        threading.Thread(target=_work, daemon=True).start()

    def evict(self, track_id: int) -> bool:
        """Remove a cached file that fell out of the play window. A protected
        id is left alone; the check and the unlink are one step under the lock,
        so protect() cannot slip in between. Never waits on a build."""
        with self._guard:
            if track_id in self._protected:
                return False
            self._suspect.discard(track_id)
            try:
                return self.store.discard(track_id)
            except Exception as e:
                log.warning("evict %s failed: %s", track_id, e)
                return False

    def forget(self, track_id: int):
        """The host failed on this id. Mark it suspect: not downloaded
        until it is rebuilt. The file stays where it is."""
        with self._guard:
            self._suspect.add(track_id)

    def clear_all(self):
        """Purge the cache. A build under way when the store clears is
        cancelled (`CacheCleared`) and does not publish its file."""
        with self._guard:
            self._suspect.clear()
        self.store.clear()

    def size(self, track_id: int) -> int | None:
        """Bytes of the cached file, None when it is not there."""
        try:
            return os.path.getsize(self.store.path(track_id))
        except (AttributeError, OSError, ValueError):
            return None


# --- The core ---


class PlayerCore:
    """The single writer. Do not touch its fields from outside the core
    thread — submit commands, or read .snapshot (atomically swapped dict)."""

    def __init__(self, host=None, downloads=None, persist=db, now=time.monotonic):
        self.host = host if host is not None else state.host
        self.downloads: Any = downloads
        self.persist = persist
        self.now = now

        self.queue: list[dict] = []
        self.active_index = -1
        self.mode = PlayerState.IDLE
        self.repeat_mode = "off"
        # True while the queue is in a shuffled order: every entry then carries RANK_KEY. Derived
        # from the queue at start (`seed_shuffle`), never stored on its own.
        self.shuffle_enabled = False
        self.volume_match_enabled = False
        self.volume_match_baseline = 0

        self.paused_position = 0.0
        self.pause_time = 0.0
        self.loading_since = 0.0
        self.loading_stage = None  # "fetch" (stream store download) | "host" (the host loads it)
        self._pending_seek = 0.0
        self._skips_left = MAX_AUTO_SKIPS
        self._epoch = 0
        self._queue_version = 0
        # The open multi-request bulk add (core/api.js batches a big Play All / Add All): its
        # continuation batches name it, and a newer bulk or a queue replacement closes it.
        # A random id per bulk (never a counter: one that restarts at 1 with the player would let
        # a delayed batch from before a restart append to a new bulk that drew the same id).
        self._bulk_open: str | None = None
        self._next_entry_id = 1
        self._undo_clear = None  # pre-clear snapshot while a clear is undoable
        # What is wrong with the host, one fault per cause, the newest last, which is
        # the one shown:
        # - "play": a play failed or was cut off;
        # - "command": the host did not carry out a command; gone with the next one it accepts;
        # - "link": the host does not answer.
        # A fault of the host is never a fault of the track: no queue entry is marked unavailable
        # because of one.
        self._faults: dict[str, dict] = {}
        self._sounds: set[str] = set()  # outputs whose target played from memory just now
        self._error_seen: tuple | None = None  # the host's last_error that was dealt with
        # What the host holds from us:
        # - _host_item: the item it was last told to play, or moved on to by itself.
        # - _out_next: {"entry", "item"} queued after it (`entry` is the queue entry dict itself:
        #   identity, not index or entry_id), or None.
        # - _out_dirty: a queue command had no answer, so what it holds after the current item is
        #   not known: the next sync sends the list again.
        self._host_item: dict | None = None
        self._out_next: dict | None = None
        self._out_dirty = False
        # The items of the player's last run, until the host's first state tells whether it still
        # plays one of them (`_take_up_play`), or the user wants something else.
        self._kept: list[dict] = []
        # (position, length, when) the host last said of the current track, `when` while it plays
        self._heard: tuple[float, float, float | None] = (0.0, 0.0, None)
        self._boot: str | None = None  # the host's boot_id those three belong to
        self._run = uuid.uuid4().hex[:8]  # item ids of two runs of the player never meet
        self._plays = 0
        # a prefetch nudge owed once the next snapshot is published (the pass reads the snapshot)
        self._nudge_after_publish = False

        self._mailbox: _queuemod.Queue = _queuemod.Queue()
        self._thread = None
        self.snapshot: dict = {}
        self._publish()

    # -- plumbing --

    @property
    def active_output(self) -> str | None:
        return self.host.active_output  # the host decides which output is active

    def start(self):
        self._thread = threading.Thread(target=self._loop, daemon=True, name="player-core")
        self._thread.start()

    def submit(self, cmd: _Cmd):
        self._mailbox.put(cmd)

    def run(self, cmd: _Cmd, timeout: float = 30.0):
        """Submit and wait. Raises PlayerError for client-visible failures."""
        self.submit(cmd)
        if not cmd.done.wait(timeout):
            raise PlayerError(503, "Player busy — command queued but not processed in time")
        if cmd.error is not None:
            if isinstance(cmd.error, PlayerError):
                raise cmd.error
            raise PlayerError(500, str(cmd.error))
        return cmd.result

    def _loop(self):
        while True:
            cmd = self._mailbox.get()
            try:
                cmd.result = self._dispatch(cmd)
            except PlayerError as e:
                cmd.error = e
            except Exception as e:
                log.error("Core error handling %s: %s", type(cmd).__name__, e, exc_info=True)
                cmd.error = e
            try:
                self._follow()
                self._sync_next()
            except Exception as e:
                log.error("Following the host failed: %s", e, exc_info=True)
            self._publish()
            cmd.done.set()
            nudge_status()

    def _dispatch(self, cmd):
        handler = self._HANDLERS.get(type(cmd))
        if handler is None:
            raise PlayerError(500, f"No handler for {type(cmd).__name__}")
        accepted, refused = self.host.accepted, self._faults.get("command")
        result = handler(self, cmd)
        if self.host.accepted != accepted and self._faults.get("command") is refused:
            self._clear_faults("the host accepted a command", "command")
        return result

    def _protect_window(self):
        """Tell the downloads which cached files the core is relying on (the
        play window around the active index), so a prefetch pass that decided
        to evict under an older snapshot cannot delete a file the host is
        about to be given."""
        if self.downloads is None:
            return
        qlen = len(self.queue)
        window = play_window(self.active_index, self._next_index(), qlen)
        keep = {self.queue[i]["id"] for i in window}
        if self._out_next is not None:
            # the entry queued on the host stays cached until `_sync_next` replaces it or the
            # host moves on: the host may fetch it at any moment
            keep.add(self._out_next["entry"]["id"])
        self.downloads.protect(keep)

    def _publish(self):
        self._protect_window()
        self.snapshot = {
            "queue": list(self.queue),
            "active_index": self.active_index,
            "next_index": self._next_index(),
            "mode": self.mode,
            "epoch": self._epoch,
            "queue_version": self._queue_version,
            "loading_since": self.loading_since,
            "loading_stage": self.loading_stage,
            "paused_position": self.paused_position,
            "repeat_mode": self.repeat_mode,
            "shuffle_enabled": self.shuffle_enabled,
            "volume_match": self.volume_match_enabled,
            "volume_match_baseline": self.volume_match_baseline,
            "active_output": self.active_output,
            "host_fault": dict(next(reversed(self._faults.values()))) if self._faults else None,
            "host_item_id": self._host_item["item_id"] if self._host_item else None,
        }
        if self._nudge_after_publish:
            self._nudge_after_publish = False
            nudge_prefetch()

    # -- faults of the host --

    def _set_fault(self, cause: str, e: Exception):
        fault = {
            "output": self.active_output,
            "reason": _fault_reason(e),
            "code": getattr(e, "code", "host_error"),
        }
        old = self._faults.pop(cause, None)
        if old is None or old["reason"] != fault["reason"]:
            log.warning("Host fault: %s", fault["reason"])
        self._faults[cause] = fault  # the newest is last

    def _clear_faults(self, why: str, *causes: str):
        """Those of `causes`, or all."""
        for cause in causes or tuple(self._faults):
            if self._faults.pop(cause, None):
                log.info("Host fault cleared: %s", why)

    def _failed(self, e: HostError) -> PlayerError:
        """The answer to the page for a command the host did not carry out. A 409 is a question
        of state (another player holds the host, the level moved), a 404 or 422 is about this one
        request: the page deals with them by their code. Anything else is a fault, which the
        banner keeps showing."""
        if isinstance(e, HostRefused) and e.status in (404, 409, 422):
            return PlayerError(e.status, str(e), e.code)
        self._set_fault("command", e)
        return PlayerError(503, _fault_reason(e), e.code)

    def _claim(self, refresh: bool = False) -> dict:
        """Before a user's action that needs control of the host. Raises before anything changes:
        when another player holds the host, the page asks the user (TakeControl)."""
        try:
            self.host.claim()
            if refresh or self._kept:
                self.host.refresh()
        except HostError as e:
            raise self._failed(e) from e
        # The newest state, which may be newer than the answer. Just started: the action is about
        # what the host plays now.
        st = self.host.latest or {}
        self._take_up_play(st)
        return st

    def _claim_to_play(self):
        """Before a play that changes the queue or the active track: a refused one leaves both."""
        self._claim(refresh=True)  # a session held is no proof that the host still answers
        self._refuse_while_out_of_reach()

    def _refuse_while_out_of_reach(self):
        """A target that plays from its memory cannot change the track: refused here, before the
        queue or the active track changes, or the page would show a track that nobody hears. After
        a stop a play is tried, even if the target seems to play on: it may have been restarted.
        The caller has just refreshed the state."""
        if self._plays_from_memory():
            raise PlayerError(
                409,
                "This output plays from its memory and cannot change the track. Press Stop first; "
                "then a new play is tried.",
                "out_of_reach",
            )

    def _plays_from_memory(self) -> bool:
        playing = (self.host.latest or {}).get("state") == "playing"
        return playing and self.active_output in self.host.plays_on()

    def _stopped_by_fault(self, e: Exception):
        """The host could not play for a reason of its own: stop, keep the queue, the active index
        and every track as they are (no unavailable flag, no skip); the next Play retries."""
        self._set_fault("play", e)
        self._end_play_intent()

    def _end_play_intent(self):
        self._new_intent()  # late events of the old intent no longer apply
        self._forget_host()
        self.mode = PlayerState.STOPPED
        self.loading_stage = None
        self.loading_since = 0.0
        self._pending_seek = 0.0

    def _forget_host(self):
        """Nothing the host holds is ours any more."""
        self._host_item = None
        self._out_next = None
        self._out_dirty = False

    def _new_intent(self):
        """A user playback action supersedes any in-flight load."""
        self._epoch += 1
        self._pending_seek = 0.0
        self._skips_left = MAX_AUTO_SKIPS
        self._kept = []

    # -- queue helpers --

    def _queue_changed(self):
        self._undo_clear = None  # any queue change invalidates a pending undo
        self._queue_version += 1
        self.persist.save_queue(self.queue)

    def _stamp(self, meta: dict, rank: int | None = None) -> dict:
        """Assign a fresh entry_id. Always overwrites: client-supplied metadata must never
        smuggle in a colliding id. Likewise the shuffle rank: a client's is discarded, and only
        the core gives one (`rank`, for an entry added while shuffled)."""
        meta["entry_id"] = self._next_entry_id
        self._next_entry_id += 1
        meta.pop(RANK_KEY, None)
        if rank is not None:
            meta[RANK_KEY] = rank
        return meta

    def _next_rank(self) -> int | None:
        """The rank of an entry added now: after every entry of the original order. None while
        shuffle is off (no rank)."""
        if not self.shuffle_enabled:
            return None
        ranks = [t[RANK_KEY] for t in self.queue if _is_rank(t.get(RANK_KEY))]
        return max(ranks) + 1 if ranks else 0

    def _index_for_entry(self, entry_id: int) -> int:
        """Resolve a stable entry id to the current index; PlayerError(404) if
        it's gone (the client rendered a queue that has since changed)."""
        for i, t in enumerate(self.queue):
            if t.get("entry_id") == entry_id:
                return i
        raise PlayerError(404, f"No queue entry {entry_id} (queue changed?)")

    def _active_entry(self) -> dict | None:
        return self.queue[self.active_index] if 0 <= self.active_index < len(self.queue) else None

    def _entry_index(self, entry) -> int | None:
        for i, t in enumerate(self.queue):
            if t is entry:
                return i
        return None

    def _next_index(self, skip: bool = False) -> int | None:
        """The queue index that plays after the active one, by repeat: the neighbour in the queue
        as it stands (shuffled or not), repeat-all's wrap to the top; None at the end. `skip`: for
        the Next button, which leaves a repeat-one track."""
        qlen = len(self.queue)
        a = self.active_index
        if not (0 <= a < qlen):
            return None
        if self.repeat_mode == "one" and not skip:
            return a
        if a + 1 < qlen:
            return a + 1
        return 0 if self.repeat_mode == "all" else None

    # -- what the host is told to play --

    def _trim(self, entry: dict) -> float:
        if not self.volume_match_enabled or not self.host.has("trim"):
            return 0.0
        return matched_trim(entry, self.volume_match_baseline)

    def _make_item(self, entry: dict) -> dict:
        """The host's item for one play of a queue entry. The id is new every time: the same song
        twice, or once more with another trim, are different items."""
        self._plays += 1
        try:
            url = stream_uri(entry["id"])
        except OSError as e:
            raise HostUnreachable(f"no network route to it ({type(e).__name__})") from e
        item: dict[str, Any] = {
            # run of the player, queue entry, count of loads: see _entry_id_of
            "item_id": f"{self._run}-{entry.get('entry_id', 0)}-{self._plays}",
            "url": url,
            "mime": "audio/flac",
        }
        size = self.downloads.size(entry["id"])
        if size:
            item["size_bytes"] = size
        if isinstance(entry.get("duration"), int | float) and entry["duration"] > 0:
            item["duration_s"] = entry["duration"]
        for key, name in (("title", "name"), ("artist", "artist"), ("album", "album")):
            if entry.get(name):
                item[key] = str(entry[name])[:512]
        trim = self._trim(entry)
        if trim < 0:
            item["trim_db"] = trim
        return item

    def _following(self) -> dict | None:
        """The host's item when it is the active entry's. None while the active track is still
        being fetched: the host may yet be playing the one before."""
        item, active = self._host_item, self._active_entry()
        if item is None or active is None or self.loading_stage == "fetch":
            return None
        return item if _entry_id_of(item) == active.get("entry_id", 0) else None

    def _wanted_next(self) -> dict | None:
        """The entry the host should hold after its current track, or None. Only while a track of
        ours plays or is paused, and only when the file is in the cache (the file listener never
        starts a fetch) or the host holds it already: after a restart of the player the cache is
        empty, and the host needs no second copy."""
        if self.mode not in (PlayerState.PLAYING, PlayerState.PAUSED) or not self._following():
            return None
        idx = self._next_index()
        if idx is None:
            return None
        entry = self.queue[idx]
        held = self._out_next if not self._out_dirty else None
        if held is not None and held["entry"] is entry:
            return entry
        if entry.get("unavailable") or not self.downloads.is_downloaded(entry["id"]):
            return None
        return entry

    def _sync_next(self):
        """Gapless: keep the track after the current one queued on the host, in step with the
        queue, after every command and event. Nothing is sent while nothing changed, nor while
        another player holds the host."""
        if self.downloads is None or self._host_item is None or not self.host.holds_session:
            return
        want = self._wanted_next()
        have = self._out_next
        same = (
            have is None
            if want is None
            else have is not None
            and have["entry"] is want
            and (
                have["item"].get("trim_db", 0.0) == self._trim(want)
                or not self.downloads.is_downloaded(want["id"])  # no file for a new item yet
            )
        )
        if same and not self._out_dirty:
            return
        try:
            new = {"entry": want, "item": self._make_item(want)} if want is not None else None
            self.host.set_queue([self._host_item, *([new["item"]] if new else [])])
        except HostRefused as e:
            # too_late: the queued one is already on its way out; current_missing: the host has
            # just moved on. Either way its next state tells, and what it holds is unchanged.
            log.info("The host kept its next track: %s", e.code)
            return
        except HostError as e:
            # Not a fault of its own: the watcher and the next load see the host.
            log.warning("Gapless queue update failed: %s", e)
            self._out_dirty = True
            return
        self._out_next = new
        self._out_dirty = False
        self._keep_items()
        if want is not None:
            log.info(
                "GAPLESS: queued idx=%s track_id=%s after the current track",
                self._entry_index(want),
                want["id"],
            )

    def _keep_items(self):
        """Save what the host was given, for the next run of the player (`_take_up_play`): whole,
        because the content of an item may never change under its id."""
        items = [self._host_item, *([self._out_next["item"]] if self._out_next else [])]
        self.persist.set_setting("host_items", json.dumps(items))

    def restore_items(self):
        """Before the start: what the last run gave the host."""
        with contextlib.suppress(ValueError):
            self._kept = json.loads(self.persist.get_setting("host_items") or "[]")

    # -- following the host --

    def _follow(self):
        """Bring the core in line with the newest state of the host."""
        st = self.host.latest
        if st is None:
            return
        if st["boot_id"] != self._boot:
            restarted, self._boot = self._boot is not None, st["boot_id"]
            if restarted:
                self._error_seen = None
                self._host_restarted()
                return
        self._take_up_play(st)
        self._follow_play(st)
        self._take_error(st)
        self._follow_memory()

    def _take_up_play(self, st: dict):
        """After a restart of the player the host may still play what the last run gave it: go on
        from there. Nothing is sent for the current track. The host's first state that is not
        `loading` decides: a host that did not play then is left alone."""
        first = self.host.first
        if not self._kept or first is None or st.get("state") == "loading":
            return
        kept, self._kept = self._kept, []
        plays = all(s.get("state") in ("playing", "waiting") for s in (first, st))
        if self.mode != PlayerState.IDLE or not plays:
            return
        entries = {t.get("entry_id"): t for t in self.queue}
        ids = [item["item_id"] for item in kept]
        current = st.get("current_item_id")
        at = ids.index(current) if current in ids else None
        idx = None if at is None else self._entry_index(entries.get(_entry_id_of(kept[at])))
        if at is None or idx is None:
            log.info("The host plays something that is not in the queue: left alone")
            return
        self._host_item = kept[at]
        log.info("The host still plays idx=%d: going on from there", idx)
        self._now_active(idx)
        self.mode = PlayerState.PLAYING
        rows = [(row["item_id"], row["load"]) for row in st["queue"]["items"]]
        after = rows[[item_id for item_id, _ in rows].index(current) + 1 :]
        queued = entries.get(_entry_id_of(kept[at + 1])) if at + 1 < len(kept) else None
        if queued is not None and [item_id for item_id, _ in after] == [ids[at + 1]]:
            self._out_next = {"entry": queued, "item": kept[at + 1]}
        # One we do not know, or that the host has not fetched yet (it is gone from the cache
        # since): the sync replaces it. Until the host agrees, it may still run into it.
        self._out_dirty = any(self._out_next is None or load != "ready" for _, load in after)
        self._nudge_after_publish = True  # the cache is empty

    def _follow_play(self, st: dict):
        item = self._following()
        if item is None or self.mode not in PLAYBACK_INTENT:
            return
        current = st.get("current_item_id")
        if current != item["item_id"]:
            if self._out_next is None or current != self._out_next["item"]["item_id"]:
                log.info("The host plays something else now: playback here ends")
                self._end_play_intent()
                return
            self._output_advanced()
            if self._following() is None:
                return
        host_state = st.get("state")
        if host_state == "stopped":
            self._host_stopped(st)
            return
        self._heard = (
            float(st.get("position_s") or 0.0),
            float(st.get("duration_s") or 0.0),
            self.now() if host_state == "playing" else None,
        )
        if host_state == "loading":
            return
        if host_state == "paused":
            if self.mode == PlayerState.PLAYING:  # paused by somebody else
                self.mode = PlayerState.PAUSED
                self.paused_position = float(st.get("position_s") or 0.0)
                self.pause_time = self.now()
        elif host_state in ("playing", "waiting"):
            self._host_plays()

    @staticmethod
    def _error_key(error: dict) -> tuple:
        return error.get("play_serial"), error.get("code"), error.get("detail")

    def _take_error(self, st: dict):
        """The host's `last_error` when nothing of ours plays any more: it can come a moment after
        a stop. Another player's errors are not shown here."""
        error = st.get("last_error")
        if not error:
            if self._error_seen is not None:
                self._error_seen = None
                self._clear_faults("the host has begun another play", "play")
            return
        if self._error_key(error) != self._error_seen:
            self._error_seen = self._error_key(error)
            fault = _host_fault_of(error)
            if self.host.holds_session and fault.code not in TRACK_FAULTS:
                self._set_fault("play", fault)

    def _follow_memory(self):
        """A play that was refused because the target still plays from its memory: the fault is
        over with that music. Hosts say how long it lasts (`plays_on_s`)."""
        fault, sounds = self._faults.get("play"), self._sounds
        self._sounds = set(self.host.plays_on())
        over = sounds - self._sounds
        if fault and fault["code"] == "out_of_reach" and fault["output"] in over:
            self._clear_faults("the target has finished", "play")

    def _host_restarted(self):
        """Session, queue and levels are gone there. Playing again is the user's decision."""
        log.warning("The host has restarted")
        interrupted = self._host_item is not None and self.mode in PLAYBACK_INTENT
        self._forget_host()
        if self.loading_stage == "fetch":
            return  # the user's Play is still fetching: it loads on the new host
        if interrupted:
            self._stopped_by_fault(HostRefused(503, "host_restarted", "the host restarted"))

    def _host_plays(self):
        if self.mode == PlayerState.PLAYING:
            return
        log.info("%s -> PLAYING confirmed", self.mode.name)
        self.mode = PlayerState.PLAYING
        self.loading_stage = None
        self.loading_since = 0.0
        self.pause_time = 0.0
        self._mark_available(self._active_entry())

    def _mark_available(self, entry: dict | None):
        """It plays, so it is not unavailable (a flag from an earlier failure)."""
        if entry is not None and entry.get("unavailable"):
            entry["unavailable"] = False
            self._queue_version += 1
            self.persist.save_queue(self.queue)

    def _output_advanced(self):
        """The host ran into the queued next track by itself: it is now the active one (nothing
        is sent). If the entry has left the queue meanwhile, load the queue's own next."""
        queued = self._out_next
        assert queued is not None
        idx = self._entry_index(queued["entry"])
        self._host_item = queued["item"]
        self._heard = (0.0, 0.0, None)
        self._out_next = None
        if idx is None:
            log.warning("The host moved to a track that has left the queue: loading the next one")
            self._advance()
            return
        log.info("GAPLESS: the host moved on to idx=%d by itself", idx)
        self._now_active(idx)
        nudge_prefetch()

    def _now_active(self, idx: int):
        """The host plays queue[idx] without a load of ours."""
        self._new_intent()  # late events of the old track no longer apply
        self.active_index = idx
        self.loading_stage = None
        self.loading_since = 0.0
        self.paused_position = 0.0
        self.pause_time = 0.0
        self.persist.set_setting("active_track_index", str(idx))
        self._mark_available(self.queue[idx])
        self._protect_window()

    def _host_stopped(self, st: dict):
        """The host stopped by itself or by somebody else's hand: an error, the end of the list,
        or a stop command."""
        error, queued = st.get("last_error"), self._out_next
        if error:
            self._error_seen = self._error_key(error)
            if queued is not None and error.get("item_id") == queued["item"]["item_id"]:
                self._output_advanced()  # it failed on the track after this one
            fault = _host_fault_of(error)
            if fault.code in TRACK_FAULTS:
                self._fail_current(f"{fault.code}: {fault}")
            else:
                self._stopped_by_fault(fault)
            return
        why = st.get("stopped_by")
        if why is None:  # a host may leave it out
            why = "end" if queued is None and self._was_at_the_end() else "command"
        if why == "end":
            log.info("Track ended, advancing (epoch=%d)", self._epoch)
            self._advance()
        else:
            log.info("Stopped on the host by somebody else")
            self._end_play_intent()

    def _was_at_the_end(self) -> bool:
        """For a host that does not say why it stopped: the last position heard tells. In doubt it
        was a stop, for silence is the safe mistake."""
        position, length, since = self._heard
        if since is not None:
            position += self.now() - since
        return length > 0 and position >= length - END_TOLERANCE_S

    # -- load pipeline --

    def _start_load(self, idx: int, resume_pos: float = 0.0):
        """Begin loading queue[idx]: dispatch the download (async) or, if the
        cache already has it, load straight into the host."""
        if idx >= len(self.queue):
            log.info("End of queue at idx=%d", idx)
            self.mode = PlayerState.IDLE
            self.loading_stage = None
            self.loading_since = 0.0
            return
        meta = self.queue[idx]
        log.info(
            "start_load(%d) track_id=%s name=%s epoch=%d",
            idx,
            meta["id"],
            meta.get("name", "?"),
            self._epoch,
        )
        self.active_index = idx
        self._protect_window()  # before anything slow: the load's file is safe
        self.persist.set_setting("active_track_index", str(idx))
        self.mode = PlayerState.LOADING
        self.loading_stage = "fetch"
        self.loading_since = self.now()
        self._pending_seek = resume_pos
        epoch = self._epoch
        if self.downloads.is_downloaded(meta["id"]):
            self._load_into_host(meta)
        else:
            self.downloads.ensure_async(
                meta,
                lambda ok, err, _idx=idx, _tid=meta["id"], _ep=epoch: self.submit(
                    _TrackReady(idx=_idx, track_id=_tid, epoch=_ep, ok=ok, err=err)
                ),
            )
        nudge_prefetch()

    def _load_into_host(self, entry: dict):
        queued = self._out_next
        try:
            # a skip to the track the host already holds keeps its item, so it need not fetch again
            if (
                queued is not None
                and queued["entry"] is entry
                and queued["item"].get("trim_db", 0.0) == self._trim(entry)
            ):
                item = queued["item"]
            else:
                item = self._make_item(entry)
            self.host.load(item, self._pending_seek, output=self.active_output)
        except HostError as e:
            # This says nothing about the track. Stop, report the fault, keep the track.
            log.error("The host did not take the load of track %s: %s", entry["id"], e)
            self._stopped_by_fault(e)
            return
        self._clear_faults("the host accepted a load")
        self._host_item = item
        self._heard = (0.0, 0.0, None)
        self._out_next = None
        self._out_dirty = False
        self._keep_items()
        self._boot = (self.host.latest or {}).get("boot_id", self._boot)
        self._pending_seek = 0.0
        self.loading_stage = "host"
        self.loading_since = self.now()

    def _fail_current(self, reason: str):
        """Active track failed to fetch/load: mark unavailable, auto-skip."""
        idx = self.active_index
        if 0 <= idx < len(self.queue):
            self.queue[idx]["unavailable"] = True
            self._queue_version += 1
            # The host couldn't play this file (or it never arrived): distrust it so a later
            # retry rebuilds it. The file is not touched now: the host may still be reading it.
            self.downloads.forget(self.queue[idx]["id"])
            log.warning("Track at idx=%d unavailable (%s)", idx, reason)
        if self._skips_left > 0:
            self._skips_left -= 1
            self._start_load(idx + 1)
        else:
            log.warning("Skipped %d unavailable tracks in a row, giving up", MAX_AUTO_SKIPS)
            self.mode = PlayerState.IDLE
            self.loading_stage = None
            self.loading_since = 0.0

    def _advance(self):
        """Track ended: the next track per repeat."""
        self._new_intent()
        next_idx = self._next_index()  # the same neighbour the host was given
        if next_idx is not None:
            log.info("AUTO-ADVANCE: advancing to idx=%d", next_idx)
            self._start_load(next_idx)
        else:
            log.info("End of queue, stopping")
            self.mode = PlayerState.IDLE

    # -- command handlers --

    def _h_play_new(self, cmd):
        self._claim_to_play()
        self._bulk_open = None
        self._new_intent()
        self.shuffle_enabled = False  # a replaced queue has no "before" to go back to
        self.queue = [self._stamp(cmd.meta)]
        # The cache is kept: files are published whole, so they stay valid, and
        # the prefetch pass evicts what falls outside the new window.
        self._queue_changed()
        self._start_load(0)
        return {"ok": True, "track": cmd.meta}

    def _check_expected_output(self, cmd):
        """A command that names the output it is for (`expect_output`) is refused, nothing done,
        when another output is the active one."""
        want = getattr(cmd, "expect_output", None)
        if want is not None and want != self.active_output:
            raise PlayerError(
                409,
                f"The active output is {self.active_output!r}, not {want!r}: nothing was done",
                "output_moved",
            )

    def _h_resume(self, cmd):
        if not self.queue:
            return {"ok": False, "error": "Queue empty"}
        if self.active_index < 0:
            self._claim_to_play()
            # Cold start: no active track but queue exists — start from the top
            log.info("COLD START — playing idx=0 (queue_len=%d)", len(self.queue))
            self._new_intent()
            self._start_load(0)
            self.pause_time = 0.0
            return {"ok": True}
        st = self._claim(refresh=True)
        paused_long = (
            self.pause_time > 0
            and (self.now() - self.pause_time) > LONG_PAUSE_THRESHOLD
            and not self.host.has("whole_track_in_ram")
        )
        item = self._following()
        holds_it = (
            item is not None
            and st.get("current_item_id") == item["item_id"]
            and st.get("state") != "stopped"
        )
        if holds_it and not paused_long:
            log.info("RESUME — the host holds the track (%s)", st.get("state"))
            try:
                self.host.play()
                self.mode = PlayerState.LOADING  # until the host's state confirms it
                self.loading_stage = "host"
                self.loading_since = self.now()
                self.pause_time = 0.0
                return {"ok": True}
            except HostRefused as e:
                log.info("The host cannot go on with it (%s): loading it again", e.code)
            except HostError as e:
                self._stopped_by_fault(e)
                raise PlayerError(503, _fault_reason(e), e.code) from e
        self._refuse_while_out_of_reach()
        resume_pos = self.paused_position if self.mode == PlayerState.PAUSED else 0.0
        log.info("RESUME — loading idx=%d at %.1fs", self.active_index, resume_pos)
        self._new_intent()
        self._start_load(self.active_index, resume_pos=resume_pos)
        self.pause_time = 0.0
        return {"ok": True}

    def _h_pause(self, cmd):
        position = self._pending_seek  # mid-fetch: where the load would have started
        if (self.host.latest or {}).get("state", "stopped") != "stopped":
            self._claim()
            following = self._following() is not None
            try:
                st = self.host.pause()
            except HostError as e:
                if isinstance(e, HostUnreachable):
                    self._stopped_by_fault(e)
                raise self._failed(e) from e
            if following or self.mode == PlayerState.IDLE:
                position = float(st.get("position_s") or 0.0)
        self.paused_position = position
        self.pause_time = self.now()
        self.mode = PlayerState.PAUSED
        # Pausing mid-load holds the pause: the in-flight _TrackReady sees
        # mode != LOADING and drops the track (resume reloads it from cache).
        self.loading_stage = None
        self.loading_since = 0.0
        return {"ok": True}

    def _h_stop(self, cmd):
        """Needs no control of the host: stop always works."""
        self._check_expected_output(cmd)
        try:
            self.host.stop()
        except HostError as e:
            if isinstance(e, HostUnreachable):
                self._stopped_by_fault(e)
            raise self._failed(e) from e
        self._end_play_intent()
        self.paused_position = 0.0
        self.pause_time = 0.0
        return {"ok": True}

    def _stop_quietly(self, why: str):
        """Stop as a part of something else, which goes on whether the host answers or not."""
        try:
            self.host.stop()
        except HostError as e:
            log.warning("Stop during %s failed: %s", why, e)

    def _h_seek(self, cmd):
        self._claim()
        item = self._following()
        item_id = item["item_id"] if item else (self.host.latest or {}).get("current_item_id")
        if item_id is None:
            raise PlayerError(409, "Nothing is loaded to seek in", "nothing_loaded")
        try:
            self.host.seek(item_id, cmd.position)
        except HostError as e:
            raise self._failed(e) from e
        if self.mode == PlayerState.PAUSED:
            self.paused_position = cmd.position
        return {"ok": True}

    def _h_set_volume(self, cmd):
        """The host holds the limits (ceiling, largest step) and refuses, never clamps. Louder
        needs control of the host and the level the user saw; quieter always works."""
        self._check_expected_output(cmd)
        output = self.active_output
        now = self.host.level(output)
        if output is None or now is None:
            raise PlayerError(503, "The host has not said its level yet", "host_unreachable")
        seen = getattr(cmd, "from_value", None)
        if cmd.value > now:
            self._claim()
        try:
            self.host.set_volume(
                output,
                cmd.value,
                now if seen is None else seen,
                allow_large_step=getattr(cmd, "allow_large_step", False),
            )
        except HostError as e:
            raise self._failed(e) from e
        return {"ok": True, "volume": self.host.level(output)}

    def _h_next(self, cmd):
        self._claim_to_play()
        self._new_intent()
        next_idx = self._next_index(skip=True)
        no_active = not (0 <= self.active_index < len(self.queue))
        wraps = self.active_index < 0 or self.repeat_mode == "all"
        if next_idx is None and self.queue and no_active and wraps:
            next_idx = 0  # no active entry: the top
        if next_idx is not None:
            self._start_load(next_idx)
        return {"ok": True}

    def _h_prev(self, cmd):
        self._claim_to_play()
        self._new_intent()
        prev_idx = self.active_index - 1
        if prev_idx >= 0:
            self._start_load(prev_idx)
        return {"ok": True}

    def _h_queue_add(self, cmd):
        self.queue.append(self._stamp(cmd.meta, self._next_rank()))
        self._queue_changed()
        nudge_prefetch()
        return {"ok": True, "queue_length": len(self.queue), "track": cmd.meta}

    def _h_queue_add_bulk(self, cmd):
        continues = getattr(cmd, "continues", None)
        if continues is not None:
            # A later batch of a big collection: only onto the queue its first batch made. A
            # newer Play All / Add All, a clear or a single Play has superseded it: refuse, so
            # stale tracks never land on the newer queue.
            if continues != self._bulk_open:
                raise PlayerError(409, "Queue changed: this bulk add was superseded")
            if cmd.play:
                raise PlayerError(400, "A continuation batch cannot start playback")
        if cmd.play:
            self._claim_to_play()
        if continues is None:
            self._bulk_open = uuid.uuid4().hex
        if cmd.play:
            self._stop_quietly("bulk replace")
            self._end_play_intent()
            self.active_index = -1
            self.queue = []
            self.shuffle_enabled = False  # a replaced queue ends shuffle
            try:
                self.downloads.clear_all()
            except Exception as e:
                log.warning("stream cache clear during bulk replace failed: %s", e)
        first_rank = self._next_rank()
        self.queue.extend(
            self._stamp(t, None if first_rank is None else first_rank + i)
            for i, t in enumerate(cmd.tracks)
        )
        self._queue_changed()
        started = cmd.play and bool(self.queue)
        if started:
            self._start_load(0)
        nudge_prefetch()
        return {
            "ok": True,
            "added": len(cmd.tracks),
            "queue_length": len(self.queue),
            "bulk": self._bulk_open,
        }

    def _h_queue_play(self, cmd):
        if not self.queue:
            raise PlayerError(400, "Queue is empty")
        # Resolve the stable entry id first — index addressing races concurrent queue edits and
        # is kept only for internal callers/tests.
        entry_id = getattr(cmd, "entry_id", None)
        if entry_id is not None:
            idx = self._index_for_entry(entry_id)
            self._claim_to_play()
            self._new_intent()
            self._start_load(idx)
            return {"ok": True}
        # Resolve the target BEFORE advancing the epoch: a failing lookup must not leave an
        # in-flight load invalidated with no replacement started.
        target = None
        index = getattr(cmd, "index", None)
        if index is not None and 0 <= index < len(self.queue):
            target = index
        if target is None:
            try:
                saved = self.persist.get_setting("active_track_index")
                idx = int(saved) if saved is not None else None
            except Exception as e:
                # The database is away (or a bad value): the in-memory active index is as good.
                log.warning(
                    "saved active_track_index unreadable (%s); using the in-memory one",
                    type(e).__name__,
                )
                idx = self.active_index
            if idx is not None and 0 <= idx < len(self.queue):
                target = idx
            if target is None:
                target = 0
        self._claim_to_play()
        self._new_intent()
        self._start_load(target)
        return {"ok": True}

    def _h_queue_clear(self, cmd):
        self._bulk_open = None
        if not self.queue:
            # Nothing to clear — and a double-tapped Clear button must not
            # destroy the first tap's undo snapshot.
            return {"ok": True, "can_undo": self._undo_clear is not None}
        undo = {
            "queue": list(self.queue),
            "active_index": self.active_index,
            "mode": self.mode,
            "paused_position": self.paused_position,
            "pause_time": self.pause_time,
            "shuffle_enabled": self.shuffle_enabled,  # the entries carry their ranks
        }
        self._stop_quietly("queue clear")
        self._end_play_intent()
        self.queue = []
        self.active_index = -1
        self.shuffle_enabled = False
        self._queue_changed()
        self._undo_clear = undo  # after _queue_changed's invalidation
        self.persist.set_setting("active_track_index", "-1")
        with contextlib.suppress(Exception):
            self.downloads.clear_all()
        self.mode = PlayerState.IDLE
        return {"ok": True, "can_undo": True}

    def _h_queue_undo_clear(self, cmd):
        """One-shot undo of the last QueueClear: restores the entries (with
        their original entry_ids), active index, and playback mode. Any queue
        change since the clear invalidated the snapshot (_queue_changed)."""
        self._bulk_open = None
        saved = self._undo_clear
        if saved is None:
            raise PlayerError(404, "Nothing to undo (queue changed since clear?)")
        plays = saved["mode"] in (PlayerState.PLAYING, PlayerState.LOADING) and (
            0 <= saved["active_index"] < len(saved["queue"])
        )
        if plays:
            self._claim()
        self.queue = saved["queue"]
        self.active_index = saved["active_index"]
        self.shuffle_enabled = saved["shuffle_enabled"]
        self._queue_changed()  # bumps version, persists, re-invalidates undo
        self.persist.set_setting("active_track_index", str(self.active_index))
        self.paused_position = saved["paused_position"]
        self.pause_time = saved["pause_time"]
        if plays:
            # Was audibly playing (or starting to) — restart the active track.
            # The clear wiped the stream cache, so this re-fetches from the top.
            self._new_intent()
            self._start_load(self.active_index)
        else:
            self.mode = saved["mode"]
        nudge_prefetch()
        return {"ok": True, "queue_length": len(self.queue)}

    def _h_queue_remove(self, cmd):
        entry_id = getattr(cmd, "entry_id", None)
        index = self._index_for_entry(entry_id) if entry_id is not None else cmd.index
        if index < 0 or index >= len(self.queue):
            raise PlayerError(400, "Invalid index")
        self.queue.pop(index)
        # Removing a non-active track must NOT supersede an in-flight load of
        # the active one — index shifts are safe because _TrackReady re-targets
        # by track id at the (adjusted) active index.
        if index < self.active_index:
            self.active_index -= 1
        elif index == self.active_index:
            # Stop playback since the current track was removed
            self._stop_quietly("the removal of the active track")
            self._end_play_intent()
            self.active_index = -1
        if not self.queue:
            self.shuffle_enabled = False  # nothing left to be in a shuffled order
        self._queue_changed()
        return {"ok": True, "queue_length": len(self.queue)}

    def _h_set_repeat(self, cmd):
        self.repeat_mode = cmd.mode
        self.persist.set_setting("repeat_mode", cmd.mode)
        return {"mode": self.repeat_mode}

    def _h_set_shuffle(self, cmd):
        """Shuffle really reorders the queue. ON: every entry's place is remembered (RANK_KEY),
        the active entry goes first and stays the active one, the rest follow at random. OFF:
        the remembered order is back (entries added meanwhile after the original ones), the
        active entry at its restored place. Idempotent; an empty queue cannot be shuffled.
        Playback is not touched: no new intent (the epoch and an in-flight load carry on) and
        nothing sent to the host here: the loop's `_sync_next` replaces the entry queued there
        with the new neighbour.
        The entries are copied, never edited: a published snapshot holds the old dicts, which a
        request thread may be encoding."""
        if cmd.enabled == self.shuffle_enabled:
            return {"enabled": self.shuffle_enabled}
        if cmd.enabled and not self.queue:
            return {"enabled": False}
        if cmd.enabled:
            # (old entry, its new dict) pairs, in the new order
            pairs = [(t, {**t, RANK_KEY: i}) for i, t in enumerate(self.queue)]
            first = []
            if 0 <= self.active_index < len(pairs):
                first = [pairs.pop(self.active_index)]  # the playing entry stays on top
            random.shuffle(pairs)
            pairs = first + pairs
        else:
            pairs = sorted(
                ((t, {k: v for k, v in t.items() if k != RANK_KEY}) for t in self.queue),
                key=lambda p: p[0][RANK_KEY] if _is_rank(p[0].get(RANK_KEY)) else float("inf"),
            )
        new_queue = [new for _old, new in pairs]
        by_old = {id(old): new for old, new in pairs}
        new_active = self.active_index
        if 0 <= self.active_index < len(self.queue):
            target = by_old[id(self.queue[self.active_index])]
            new_active = next(i for i, t in enumerate(new_queue) if t is target)
        queued = self._out_next
        self.queue = new_queue
        self.active_index = new_active
        self.shuffle_enabled = cmd.enabled
        if queued is not None and id(queued["entry"]) in by_old:
            # the entry queued on the host is the same entry in its new dict (identity is what
            # `_sync_next` and `_output_advanced` compare)
            self._out_next = {**queued, "entry": by_old[id(queued["entry"])]}
        # The queue first, then the index: a Play with no target reads the saved index.
        self._queue_changed()
        self.persist.set_setting("active_track_index", str(self.active_index))
        # The new window is protected before `_sync_next` checks the cache (a prefetch pass on the
        # old snapshot must not evict the new neighbour), and the prefetch is nudged only once
        # the new snapshot is published (`_publish`).
        self._protect_window()
        self._nudge_after_publish = True
        return {"enabled": self.shuffle_enabled}

    def _h_set_volume_match(self, cmd):
        """Loudness matching by ReplayGain: a trim per track, applied inside the host exactly at
        the track change, so gapless keeps working and the volume stays where the user set it.
        It takes effect with the next track: `_sync_next` queues that one again with its trim."""
        if cmd.enabled and self.host.info is not None and not self.host.has("trim"):
            raise PlayerError(409, "This host cannot match loudness (no `trim`)", "no_trim")
        self.volume_match_enabled = cmd.enabled
        if cmd.baseline is not None:
            self.volume_match_baseline = max(-60, min(0, int(cmd.baseline)))
        elif cmd.enabled:
            # Without a baseline each track plays at its ReplayGain offset.
            self.volume_match_baseline = 0
        self.persist.set_setting("volume_match_enabled", str(self.volume_match_enabled).lower())
        self.persist.set_setting("volume_match_baseline", str(self.volume_match_baseline))
        log.info(
            "Volume match: enabled=%s baseline=%s dB",
            self.volume_match_enabled,
            self.volume_match_baseline,
        )
        return {"enabled": self.volume_match_enabled, "baseline": self.volume_match_baseline}

    def _h_switch_output(self, cmd):
        """The host stops first and does not play on by itself; the level is the new output's
        own. Queue and active index are preserved."""
        name = cmd.name
        known = [o["output_id"] for o in (self.host.info or {}).get("outputs", [])]
        if known and name not in known:
            raise PlayerError(400, f"Unknown output: {name}")
        if name == self.active_output:
            return {"active": name}
        self._claim()
        try:
            self.host.set_active_output(name)
        except HostError as e:
            raise self._failed(e) from e
        self._end_play_intent()
        self.paused_position = 0.0
        self.pause_time = 0.0
        self._clear_faults("the output was switched", "play")
        log.info("Output switched to %s", name)
        return {"active": name, "responding": True}

    def _h_set_dsp(self, cmd):
        """Only the kinds in `choose` change, all or none. With "now" the host starts the current
        track again at its place; nothing changes in the queue here."""
        self._claim()
        try:
            self.host.set_dsp(cmd.output, cmd.choose, cmd.when)
        except HostError as e:
            raise self._failed(e) from e
        return {"ok": True}

    def _h_listening(self, cmd):
        """The host plays the passage in the place of the track; nothing changes in the queue here.
        The music pauses while the versions are made and their report is read: if the track ended
        meanwhile, the host would have let go of it, and there would be nothing left to test."""
        self._claim()
        try:
            test = (self.host.listening_prepare if cmd.prepare else self.host.listening_act)(
                cmd.body
            )
        except HostError as e:
            raise self._failed(e) from e
        if cmd.prepare and self.mode in PLAYBACK_INTENT:
            self._h_pause(cmd)
        return test

    def _h_take_control(self, cmd):
        try:
            self.host.claim(takeover=True)
        except HostError as e:
            raise self._failed(e) from e
        return {"ok": True}

    def _h_mark_unavailable(self, cmd):
        # A prefetch failure names the queue entry it was for: if the queue was
        # replaced meanwhile (same track id, new entry), it is not this entry's. Nor does it say
        # anything of an entry that has become the active one or that the host has fetched.
        entry_id = getattr(cmd, "entry_id", None)
        held = self._out_next["entry"] if self._out_next and not self._out_dirty else None
        changed = False
        for t in self.queue:
            if entry_id is not None and (
                t.get("entry_id") != entry_id or t is held or t is self._active_entry()
            ):
                continue
            if t["id"] == cmd.track_id and not t.get("unavailable"):
                t["unavailable"] = True
                changed = True
        if changed:
            self._queue_version += 1
        return {"ok": True}

    # -- event handlers --

    def _h_track_ready(self, cmd):
        if cmd.epoch != self._epoch:
            return  # superseded by a newer user intent
        # Re-target by track id at the current active index — queue removals
        # below the active track shift indices without superseding the load.
        if (
            self.mode != PlayerState.LOADING
            or not (0 <= self.active_index < len(self.queue))
            or self.queue[self.active_index]["id"] != cmd.track_id
        ):
            return
        if cmd.ok:
            self._load_into_host(self.queue[self.active_index])
        else:
            self._fail_current(f"download failed: {cmd.err}")

    def _h_host_status(self, cmd):
        # `_follow`, after every command, does the work
        gone = [k for k, f in self._faults.items() if f["code"] == HostUnreachable.code]
        if gone:
            self._clear_faults("the host answers again", *gone)

    def _h_host_down(self, cmd):
        """The banner says so; the play intent stays. The host may well play on without us, and
        its first state after the outage tells what became of it (`_follow`)."""
        self._set_fault("link", cmd.failure)

    def _h_sync_next(self, cmd):
        pass  # the sync after every command does the work

    _HANDLERS: ClassVar[dict] = {
        PlayNew: _h_play_new,
        Resume: _h_resume,
        Pause: _h_pause,
        Stop: _h_stop,
        Next: _h_next,
        Prev: _h_prev,
        QueueAdd: _h_queue_add,
        QueueAddBulk: _h_queue_add_bulk,
        QueuePlay: _h_queue_play,
        QueueClear: _h_queue_clear,
        QueueUndoClear: _h_queue_undo_clear,
        QueueRemove: _h_queue_remove,
        SetRepeat: _h_set_repeat,
        SetShuffle: _h_set_shuffle,
        SetVolumeMatch: _h_set_volume_match,
        SwitchOutput: _h_switch_output,
        Seek: _h_seek,
        SetVolume: _h_set_volume,
        SetDsp: _h_set_dsp,
        Listening: _h_listening,
        TakeControl: _h_take_control,
        MarkUnavailable: _h_mark_unavailable,
        _TrackReady: _h_track_ready,
        _HostStatus: _h_host_status,
        _HostDown: _h_host_down,
        _SyncNext: _h_sync_next,
    }


# --- Module singletons (wired by start(), which the app's start calls) ---

# Set once by start() before any request is served; typed as set, not Optional, for the readers.
core: PlayerCore = None  # pyright: ignore[reportAssignmentType]
downloads: DownloadManager = None  # pyright: ignore[reportAssignmentType]
stream_store = None  # StreamStore, or UnavailableStore if it could not start
stream_server: "streamhttp.StreamServer | None" = None

ui_state: dict = {}  # what the status thread last made, for /api/player/status

_status_nudge = threading.Event()
_prefetch_nudge = threading.Event()


def nudge_status():
    _status_nudge.set()


def nudge_prefetch():
    _prefetch_nudge.set()


def run(cmd: _Cmd, timeout: float = 30.0):
    return core.run(cmd, timeout)


def start_stream() -> bool:
    """Build the stream store, purge its cache and start the file listener. Called before
    start(): the listener should be up when the core first loads a track. The purge guards
    against half files left over from a crash.

    Never raises: a store or listener that cannot start (port taken, cache folder unusable) is
    logged and shown by /api/status (`stream.ok` false), and the page keeps running; playback
    then fails per track with the reason. Returns True when the way to the host is fully up."""
    global stream_store, stream_server
    try:
        stream_store = streamstore.StreamStore()
        purged = stream_store.clear()
    except Exception as e:
        log.error("Stream store unavailable: %s", e)
        stream_store = streamstore.UnavailableStore(str(e))
        stream_server = None
        return False
    stream_server = streamhttp.StreamServer(stream_store)
    try:
        stream_server.start()
    except Exception as e:
        log.error(
            "File listener failed to start on %s:%s: %s", stream_server.bind, stream_server.port, e
        )
        stream_server = None
        return False
    log.info("Stream store at %s ready, cache purged (%d files)", stream_store.cache_dir, purged)
    return True


def stop_stream() -> None:
    global stream_server
    srv, stream_server = stream_server, None
    if srv is not None:
        srv.stop()


def stream_health() -> dict:
    """Listener running, cache folder writable, ffmpeg found."""
    store, srv = stream_store, stream_server
    out = {
        "listener": bool(srv and srv.running),
        "cache_writable": False,
        "ffmpeg": False,
    }
    if store is not None:
        out.update(store.health())
    out["ok"] = all(out.values())
    return out


def start(
    initial_queue: list[dict],
    active_index: int,
    repeat_mode: str,
    volume_match_enabled: bool,
    volume_match_baseline: int,
):
    """Create and start the core and its threads. Called once, after settings and queue are
    restored from the database."""
    global core, downloads
    downloads = DownloadManager(store=stream_store or streamstore.UnavailableStore("not started"))
    core = PlayerCore(downloads=downloads)
    core.queue = list(initial_queue)
    core._next_entry_id = seed_entry_ids(core.queue)
    core.active_index = active_index
    core.repeat_mode = repeat_mode
    core.shuffle_enabled = seed_shuffle(core.queue)
    core.volume_match_enabled = volume_match_enabled
    core.volume_match_baseline = volume_match_baseline
    core.restore_items()
    core._publish()
    core.start()
    threading.Thread(target=_watch_loop, daemon=True, name="host-watch").start()
    threading.Thread(target=_status_loop, daemon=True, name="status").start()
    threading.Thread(target=_prefetch_loop, daemon=True, name="prefetch").start()


def _watch_loop():
    """Reads the host's event stream for as long as the player runs, and tells the core. A broken
    stream is opened again at once; only when that fails too is the host called down."""
    host = core.host
    if not host.configured:
        core.submit(_HostDown(failure=HostNotSet()))
        return
    failures = 0
    while not lifecycle.draining.is_set():
        error: Exception = HostUnreachable("the event stream ended")
        try:
            for _ in host.events():
                host.connected = True
                failures = 0
                core.submit(_HostStatus())
        except HostError as e:
            error = e
        except Exception as e:
            log.error("Host watcher: %s", e, exc_info=True)
            error = HostUnreachable(type(e).__name__)
        host.connected = False
        if failures:
            core.submit(_HostDown(failure=error))
        time.sleep(RECONNECT_DELAYS_S[min(failures, len(RECONNECT_DELAYS_S) - 1)])
        failures += 1


# The host's states in the pages' terms: "0" stopped, "1" paused, "2" playing.
_UI_STATE = {"stopped": "0", "paused": "1", "loading": "2", "playing": "2", "waiting": "2"}


def _status_loop():
    """Makes `ui_state` after every change (and once a second). Its own thread: the format of a
    track may cost a call to the streaming service, which must never hold up the core."""
    global ui_state
    while not lifecycle.draining.is_set():
        _status_nudge.wait(timeout=1.0)
        _status_nudge.clear()
        try:
            ui_state = make_ui_state(core.snapshot, core.host)
        except Exception as e:
            log.error("Status error: %s", e, exc_info=True)


def make_ui_state(snap: dict, host) -> dict:
    st = host.latest or {}
    holder = st.get("session") or {}
    session = "ours" if host.holds_session else "other" if holder.get("session_id") else "none"
    # Does the host play what this page shows? After a restart of the player: when the session is
    # still ours, for the host then plays our list to the end.
    item_id = snap["host_item_id"]
    ours = st.get("current_item_id") == item_id if item_id else session == "ours"

    mode = snap["mode"]
    if mode == PlayerState.PAUSED:
        shown = "1"
    elif mode == PlayerState.LOADING:
        shown = "2"  # show as playing while the track loads
    elif mode == PlayerState.STOPPED or not ours:
        shown = "0"
    else:
        shown = _UI_STATE.get(st.get("state", ""), "0")  # PLAYING or IDLE: the host knows

    position = float(st.get("position_s") or 0.0) if ours else 0.0
    if mode == PlayerState.LOADING and snap["loading_stage"] == "fetch":
        position = 0.0  # the host is still on the track before
    elif mode == PlayerState.PAUSED:
        position = snap["paused_position"]

    idx = snap["active_index"]
    track = snap["queue"][idx] if 0 <= idx < len(snap["queue"]) else None
    info = current_stream_info(track, shown) if track and shown != "0" else None
    return {
        "state": shown,
        # nothing is heard of this track yet: being fetched here, or loaded by the host
        "loading": mode == PlayerState.LOADING
        or (shown == "2" and ours and st.get("state") == "loading"),
        "volume": host.level(),
        "track_index": idx,
        "position": position,
        "length": float((st.get("duration_s") if ours else None) or 0.0),
        "current_track": track,
        "stream_info": info,
        "repeat_mode": snap["repeat_mode"],
        "shuffle_enabled": snap["shuffle_enabled"],
        "active_output": snap["active_output"],
        "volume_match": snap["volume_match"],
        "volume_match_baseline": snap["volume_match_baseline"],
        "dsp": host.output().get("dsp"),
        "plays_on": host.plays_on(),
        "host_session": session,
        "host_client": holder.get("client_name") if session == "other" else None,
    }


def _prefetch_loop():
    """Runs a prefetch pass on every nudge (and every few seconds)."""
    while not lifecycle.draining.is_set():
        _prefetch_nudge.wait(timeout=3)
        _prefetch_nudge.clear()
        try:
            _prefetch_pass()
        except Exception as e:
            log.error("Prefetch loop error: %s", e, exc_info=True)


PLAYBACK_INTENT = (PlayerState.LOADING, PlayerState.PLAYING, PlayerState.PAUSED)


def _prefetch_pass():
    """Downloads tracks inside the play window, evicts the rest. Reads core
    snapshots; never mutates core state (failures go back as commands)."""
    snap = core.snapshot
    q = snap["queue"]
    idx = snap["active_index"]
    if idx < 0 or not q:
        return
    window = play_window(idx, snap.get("next_index"), len(q))

    keep = {q[i]["id"] for i in window}
    for tid in downloads.cached_ids():
        if tid not in keep:
            # Re-check against the freshest snapshot right before the
            # delete: the core may have moved the window since ours.
            s2 = core.snapshot
            q2 = s2["queue"]
            w2 = play_window(s2["active_index"], s2.get("next_index"), len(q2))
            if tid not in {q2[i]["id"] for i in w2}:
                downloads.evict(tid)

    # A download resolves a manifest, and a playbackinfo request is a playback declaration
    # (it kicks the account's other devices off). Only fetch while there is a playback intent:
    # a restored queue (after a restart) sits IDLE with its active index kept for the next
    # explicit Play, which nudges this pass again once the core is LOADING, unless the host
    # still plays (`_take_up_play`).
    if snap["mode"] not in PLAYBACK_INTENT:
        return

    for i in window:
        s2 = core.snapshot
        if s2["active_index"] != idx or s2["queue_version"] != snap["queue_version"]:
            return  # world moved: the nudge that moved it re-runs us
        if s2["mode"] not in PLAYBACK_INTENT or s2.get("epoch") != snap.get("epoch"):
            # Stop (or any newer user action) during the pass: no further fetch may declare
            # playback for an intent that is gone. A newer intent nudges a fresh pass.
            return
        t = q[i]
        if t.get("unavailable") or downloads.is_downloaded(t["id"]):
            continue
        try:
            downloads.ensure(t)
            if i != idx:
                core.submit(_SyncNext())  # the entry after the current one may now be queued
        except streamstore.CacheCleared as e:
            # The queue was replaced under this build: not a failure of the
            # track. The nudge that replaced it re-runs us.
            log.info("Prefetch %s cancelled: %s", t["id"], e)
            return
        except tidal_errors.NotLoggedIn:
            # This says nothing about the track. The next pass tries again.
            log.debug("Prefetch %s waits for the TIDAL login", t["id"])
        except Exception as e:
            log.error("Prefetch %s failed: %s", t["id"], e)
            if i != s2["active_index"]:
                # active-track failures are handled by _TrackReady; this one
                # names its queue entry so a replaced queue is not marked
                core.submit(MarkUnavailable(track_id=t["id"], entry_id=t.get("entry_id")))


def validate_queue_availability():
    """Startup thread: check each queued track still exists on Tidal; mark the
    dead ones. Goes through the gateway (semaphore + backoff), so the restored
    queue no longer bursts the API at boot. RateLimited/AuthRequired mean
    "unknown", never "unavailable"."""
    snap = core.snapshot
    to_check = [t for t in snap["queue"] if not t.get("unavailable") and t.get("source") != "local"]
    count = 0
    for t in to_check:
        try:
            if tidal_service.track_available(t["id"]):
                continue
        except (tidal_errors.RateLimited, tidal_errors.AuthRequired) as e:
            log.warning("Stopping queue validation at track %s: %s", t["id"], e)
            break
        except Exception as e:
            log.warning("Validating track %s failed (%s) — marking unavailable", t["id"], e)
        core.submit(MarkUnavailable(track_id=t["id"]))
        count += 1
    if count:
        log.info("Marked %d queue tracks as unavailable", count)
    else:
        log.info("All %d queue tracks available", len(snap["queue"]))
