# SPDX-License-Identifier: MIT
"""The settings, all from environment variables, read once at import. Every one has a default, so
the player starts with none set; to hear music it needs HOST_URL.

  UI_BIND, PORT           where the web page listens (127.0.0.1, 8877)
  PLAYER_PASSWORD         asks for this password; also accepted as `Authorization: Bearer`. Empty:
                          no login of its own (then keep it on 127.0.0.1 or behind a proxy)
  PUBLIC_ORIGIN           the address in the browser when a reverse proxy is in front, for example
                          https://music.example.org
  ALLOWED_HOSTS           more names the page may be opened under, comma list, or `*`
  MUSIC_ROOT              the music folder (~/Music)
  DATABASE_URL            sqlite:///<file> (default: player.db in DATA_DIR) or postgresql://...
  DATA_DIR                where the database and the cache go when they have no setting of their own
  HOST_URL                the host's control address, http://192.168.1.30:18800
  HOST_TOKEN              the token the host gave this player
  PLAYER_NAME             how this player introduces itself to the host
  STREAM_BIND             the file listener's address (127.0.0.1 when the host is this machine or
                          not set, else 0.0.0.0, where only STREAM_ALLOWED_CLIENTS gets an answer)
  STREAM_PORT             the file listener's port (8878)
  STREAM_ALLOWED_CLIENTS  who may fetch: comma list of addresses or names, or `*` (the host)
  STREAM_BASE_URL         the address the host fetches from (this machine's address on the way to
                          the host). Set it in a container: the player cannot see it from inside.
                          Our host takes http:// with an IP address, no name
  STREAM_CACHE_DIR        room for two tracks (a folder in DATA_DIR)
  LOG_LEVEL               debug, info, warning or error (info)
"""

from __future__ import annotations

import os
import socket
import sys
from pathlib import Path
from urllib.parse import urlsplit

LOOPBACK = ("127.0.0.1", "::1", "localhost")


def _get(name: str) -> str | None:
    value = os.environ.get(name, "").strip()
    return value or None


def _port(name: str, default: int) -> int:
    raw = _get(name) or str(default)
    if not raw.isdigit() or not 0 < int(raw) < 65536:
        raise ValueError(f"{name} is not a port: {raw!r}")
    return int(raw)


def _list(name: str) -> list[str]:
    return [v.strip() for v in (_get(name) or "").split(",") if v.strip()]


def default_data_dir(platform: str = sys.platform) -> Path:
    """The usual place for a program's own files on this system."""
    home = Path.home()
    if platform == "win32":
        return Path(_get("LOCALAPPDATA") or home / "AppData" / "Local") / "zeeflow-player"
    if platform == "darwin":
        return home / "Library" / "Application Support" / "zeeflow-player"
    return Path(_get("XDG_DATA_HOME") or home / ".local" / "share") / "zeeflow-player"


def host_address(url: str | None) -> tuple[str, int] | None:
    """(name or address, port) of HOST_URL; None when it is not set."""
    if not url:
        return None
    parts = urlsplit(url)
    if parts.scheme not in ("http", "https") or not parts.hostname:
        raise ValueError(f"HOST_URL is not http://<address>:<port>: {url!r}")
    return parts.hostname, parts.port or (443 if parts.scheme == "https" else 80)


UI_BIND = _get("UI_BIND") or "127.0.0.1"
PORT = _port("PORT", 8877)
PLAYER_PASSWORD = _get("PLAYER_PASSWORD")
PUBLIC_ORIGIN = (_get("PUBLIC_ORIGIN") or "").rstrip("/") or None
ALLOWED_HOSTS = _list("ALLOWED_HOSTS")
LOG_LEVEL = (_get("LOG_LEVEL") or "info").lower()

DATA_DIR = Path(_get("DATA_DIR") or default_data_dir()).expanduser()
MUSIC_ROOT = os.path.realpath(os.path.expanduser(_get("MUSIC_ROOT") or "~/Music"))
DATABASE_URL = _get("DATABASE_URL") or f"sqlite:///{(DATA_DIR / 'player.db').as_posix()}"

HOST_URL = (_get("HOST_URL") or "").rstrip("/") or None
HOST_TOKEN = _get("HOST_TOKEN")
HOST_ADDRESS = host_address(HOST_URL)
PLAYER_NAME = (_get("PLAYER_NAME") or "ZeeFlow player")[:64]

_host_is_here = HOST_ADDRESS is None or HOST_ADDRESS[0] in LOOPBACK
STREAM_CACHE_DIR = _get("STREAM_CACHE_DIR") or str(DATA_DIR / "stream-cache")
STREAM_BIND = _get("STREAM_BIND") or ("127.0.0.1" if _host_is_here else "0.0.0.0")
STREAM_PORT = _port("STREAM_PORT", 8878)
STREAM_ALLOWED_CLIENTS = _list("STREAM_ALLOWED_CLIENTS") or [
    HOST_ADDRESS[0] if HOST_ADDRESS else "127.0.0.1"
]
_STREAM_BASE_URL = (_get("STREAM_BASE_URL") or "").rstrip("/") or None


def stream_base_url() -> str:
    """What the host is told to fetch from. Without the setting: this machine's address on the way
    to the host, asked again for every track because it can change (DHCP). Nothing is sent: a
    connected UDP socket only picks the route. Raises OSError when there is no route."""
    if _STREAM_BASE_URL:
        return _STREAM_BASE_URL
    if HOST_ADDRESS is None or _host_is_here:
        return f"http://127.0.0.1:{STREAM_PORT}"
    family, _, _, _, address = socket.getaddrinfo(*HOST_ADDRESS, type=socket.SOCK_DGRAM)[0]
    with socket.socket(family, socket.SOCK_DGRAM) as s:
        s.connect(address)
        mine = s.getsockname()[0]
    return f"http://[{mine}]:{STREAM_PORT}" if ":" in mine else f"http://{mine}:{STREAM_PORT}"
