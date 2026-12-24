# SPDX-License-Identifier: MIT
"""Stand-ins for the player core: downloads and database. The host's is fake_host.py."""


class FakeDownloads:
    """DownloadManager stand-in. By default ensure_async succeeds immediately
    (callback fires synchronously, which lands the _TrackReady event in the
    core mailbox right after the current command). Set hold=True to capture
    callbacks and release them manually to script races."""

    def __init__(self, hold=False):
        self.hold = hold
        self.pending = []  # (track_id, callback)
        self.cached = set()
        self.evicted = []
        self.cleared = 0
        self.discarded = []
        self.protected = set()

    def protect(self, track_ids):
        self.protected = set(track_ids)

    def is_downloaded(self, track_id):
        return track_id in self.cached

    def downloaded_ids(self):
        return set(self.cached)

    cached_ids = downloaded_ids

    def size(self, track_id):
        return 1000 + track_id if track_id in self.cached else None

    def ensure(self, meta):
        self.cached.add(meta["id"])

    def ensure_async(self, meta, callback):
        if self.hold:
            self.pending.append((meta["id"], callback))
        else:
            self.cached.add(meta["id"])
            callback(True, None)

    def release(self, ok=True, err=None):
        """Fire the oldest held callback."""
        track_id, cb = self.pending.pop(0)
        if ok:
            self.cached.add(track_id)
        cb(ok, err)
        return track_id

    def evict(self, track_id):
        self.evicted.append(track_id)
        self.cached.discard(track_id)

    def forget(self, track_id):
        self.discarded.append(track_id)
        self.cached.discard(track_id)

    def clear_all(self):
        self.cleared += 1
        self.cached.clear()


class FakePersist:
    """db-module stand-in."""

    def __init__(self):
        self.settings = {}
        self.saved_queues = []

    def set_setting(self, key, value):
        self.settings[key] = value
        return True

    def get_setting(self, key, default=None):
        return self.settings.get(key, default)

    def save_queue(self, queue):
        self.saved_queues.append(list(queue))


def wait_idle(core, timeout=5.0):
    """Wait until the core has processed everything currently in its mailbox.
    A MarkUnavailable for a nonexistent id is a harmless no-op that flushes
    the FIFO — when it completes, everything submitted before it has run."""
    from zeeflow_player import player

    core.run(player.MarkUnavailable(track_id=-999), timeout=timeout)


def follow(core):
    """What the watcher thread does after a change at the host: read the state, tell the core."""
    from zeeflow_player import player

    core.host.refresh()
    core.run(player._HostStatus())
    wait_idle(core)  # a load it caused may have ended in a _TrackReady
    return core.snapshot
