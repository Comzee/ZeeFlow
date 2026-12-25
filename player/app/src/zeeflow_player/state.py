# SPDX-License-Identifier: MIT
"""What the other modules share: constants, the TIDAL session handle, the host client, the
request bodies of the routes, and a small cache with an age limit. All playback state lives in
player.py. This module imports none of the routes, so there are no circular imports.
"""

import enum
import logging
import os
import time
import uuid
from typing import Literal

import tidalapi
from pydantic import BaseModel, ConfigDict, Field, field_validator, model_validator

from zeeflow_player import config, db
from zeeflow_player.host import HostClient

log = logging.getLogger(__name__)

# --- Constants ---

# The music folder. The stream store checks a path against it once more before it reads a file.
MUSIC_ROOT = config.MUSIC_ROOT

QUALITY_MAP = {
    "lossless": tidalapi.Quality.high_lossless,
    "hi_res": tidalapi.Quality.hi_res_lossless,
}
QUALITY_NAMES = {v: k for k, v in QUALITY_MAP.items()}


# --- Player state machine (owned by player.PlayerCore; enum lives here so
# --- player.py can import it without a circular import) ---


class PlayerState(enum.Enum):
    IDLE = "idle"  # nothing loaded
    LOADING = "loading"  # downloading the track, or the host is loading it
    PLAYING = "playing"  # the host says it plays
    PAUSED = "paused"  # user paused
    STOPPED = "stopped"  # user stopped, no auto-advance


# --- TIDAL session (set at the start and by the login retry; None while there is none) ---

tidal_session: tidalapi.Session | None = None
# True once a TIDAL login was found in the database, whether it works or not.
tidal_login = False


# --- The host (one per player; it may have several outputs) ---


# The session id is kept in the database: a restarted player is then still in control.
host = HostClient(
    config.HOST_URL,
    config.HOST_TOKEN,
    config.PLAYER_NAME,
    on_session=lambda sid: db.set_setting("host_session", sid or ""),
)


# --- API response cache (TTL-based; used by library/discover routes) ---
_api_cache = {}
_api_cache_ts = {}


def cache_get(key: str, ttl: float = 300):
    """Return cached value if within TTL, else None."""
    if key in _api_cache and time.time() - _api_cache_ts.get(key, 0) < ttl:
        return _api_cache[key]
    return None


def cache_set(key: str, value):
    """Store a value in cache."""
    _api_cache[key] = value
    _api_cache_ts[key] = time.time()


def cache_pop(key: str):
    """Invalidate a cache entry (no-op if absent)."""
    _api_cache.pop(key, None)
    _api_cache_ts.pop(key, None)


# --- Pydantic models ---


class PlayRequest(BaseModel):
    track_id: int | None = None


class StopRequest(BaseModel):
    expect_output: str | None = None  # stop only if this output is the active one (else 409)


class VolumeRequest(BaseModel):
    value: float = Field(allow_inf_nan=False, ge=-120.0, le=0.0)
    expect_output: str | None = None  # set only if this output is the active one (else 409)
    # the level the slider showed when the user began: the host refuses a raise from another one
    from_value: float | None = Field(default=None, allow_inf_nan=False, ge=-120.0, le=0.0)
    allow_large_step: bool = False  # the user was asked about a big raise


class HostSessionRequest(BaseModel):
    """POST /api/host/session: only ever sent after asking the user."""

    takeover: Literal[True]


class DspRequest(BaseModel):
    output: str
    choose: dict[str, str] = Field(min_length=1)  # kind: option id, only what changes
    when: Literal["next_track", "now"] = "next_track"


class ListeningPassage(BaseModel):
    from_s: float = Field(ge=0)
    to_s: float = Field(gt=0)


class ListeningChange(BaseModel):
    model_config = ConfigDict(extra="forbid")

    choose: dict[str, str] = Field(default_factory=dict)  # kind: option id
    leave_out: list[str] = Field(default_factory=list, max_length=32)
    limiter: str | None = None
    volume_db: float = Field(default=0, ge=-20, le=0)


class ListeningRequest(BaseModel):
    """What B differs in from what plays now. No passage: the host looks for one."""

    model_config = ConfigDict(extra="forbid")

    b: ListeningChange
    passage: ListeningPassage | None = None
    length_s: float = Field(default=6, ge=2, le=30)
    check: Literal["level", "low-pass", "noise"] | None = None
    loud_db_spl: float = Field(default=95, ge=60, le=120)


class ListeningAct(BaseModel):
    model_config = ConfigDict(extra="forbid")

    do: Literal["begin", "listen", "answer", "skip_check", "give_up", "close"]
    task: Literal["abx", "preference"] | None = None
    rounds: int | None = None
    button: Literal["a", "b", "x", "y", "one", "two"] | None = None


class SeekRequest(BaseModel):
    position: float


class QualityRequest(BaseModel):
    quality: str  # "lossless" or "hi_res"


class TrackMeta(BaseModel):
    """Minimal contract for client-supplied queue entries. Extra fields
    (source, file_path, type, ...) pass through to the queue dict untouched —
    only `id` is genuinely required for playback to work."""

    model_config = ConfigDict(extra="allow")
    id: int
    name: str = ""
    artist: str = ""
    album: str = ""
    duration: int | float = 0
    unavailable: bool = False


class BulkAddRequest(BaseModel):
    tracks: list[TrackMeta]
    play: bool = False  # if True, start playing from track 1
    # A continuation batch of a big collection: the `bulk` its first batch answered.
    continues: str | None = Field(default=None, max_length=64)


class QueuePlayRequest(BaseModel):
    entry_id: int | None = None  # stable queue-entry id — preferred
    index: int | None = None  # positional fallback (racy; legacy)


class QueueRemoveRequest(BaseModel):
    entry_id: int


PLAYLIST_NAME_MAX = 100


class SaveToPlaylistRequest(BaseModel):
    """POST /api/queue/save-to-playlist: exactly one target, a new playlist's `name` or one of
    the user's own playlists by `playlist_id`; both or neither is a 422. The server reads its
    own queue: no track list comes from the client."""

    model_config = ConfigDict(extra="forbid")

    name: str | None = Field(default=None, max_length=PLAYLIST_NAME_MAX * 4)
    # a UUID: it goes into a Tidal URL path, so nothing else gets that far
    playlist_id: uuid.UUID | None = None

    @field_validator("name")
    @classmethod
    def _trimmed_name(cls, value: str | None) -> str | None:
        if value is None:
            return None
        value = value.strip()
        if not value:
            raise ValueError("name is empty")
        if len(value) > PLAYLIST_NAME_MAX:
            raise ValueError(f"name is longer than {PLAYLIST_NAME_MAX} characters")
        return value

    @model_validator(mode="after")
    def _one_target(self):
        if (self.name is None) == (self.playlist_id is None):
            raise ValueError("give exactly one of name or playlist_id")
        return self


class RepeatRequest(BaseModel):
    mode: str  # "off", "all", "one"


class ShuffleRequest(BaseModel):
    enabled: bool


class OutputRequest(BaseModel):
    output: str  # an output_id of the host


class VolumeMatchRequest(BaseModel):
    enabled: bool
    baseline: int | None = None  # None on enable: 0 dB, each track at its ReplayGain


# --- Local path validation ---


def inside_music_root(path: str) -> bool:
    """`path` (already resolved, symlinks included) is the music folder or below it. Compared
    part by part, so a folder beside it called <root>_backup does not pass."""
    try:
        common = os.path.commonpath([path, MUSIC_ROOT])
    except ValueError:  # another drive on Windows
        return False
    return os.path.normcase(common) == os.path.normcase(MUSIC_ROOT)


def valid_local_relpath(rel: str) -> bool:
    """True only if `rel` stays inside MUSIC_ROOT and has no control characters.

    The check in routes_local covers browsing. The play path takes what the page posted in a
    bulk add, so file_path is checked again here before the file is opened (otherwise
    `../../etc/passwd` would be read).
    """
    if not rel or any(c in rel for c in "\n\r\x00"):
        return False
    return inside_music_root(os.path.realpath(os.path.join(MUSIC_ROOT, rel)))
