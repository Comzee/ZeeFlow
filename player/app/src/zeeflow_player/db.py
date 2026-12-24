# SPDX-License-Identifier: MIT
"""What survives a restart: the queue, the settings and the TIDAL login (tables in models.py).

DATABASE_URL picks the store: `sqlite:///<file>` (the default, nothing to install) or
`postgresql://...` (install the extra `postgres`).

Threading: the player core, the prefetch thread and the request threads all call in. Every call
takes a connection from the engine's pool for its own short transaction and gives it back.

When the database is away, the writes the player core makes from its own thread (`save_queue`,
`set_setting`) log a warning and return False instead of raising, so playback carries on with its
state in memory (the whole queue is written again on the next queue change). The reads, and the
TIDAL login writes, raise: a default or a lost refresh token must never be mistaken for the truth.

Error text never reaches a log line: the engine hides statement parameters, and a database's own
message can carry values, so only the exception class and SQLSTATE are logged or raised again (the
login row holds the access and refresh tokens). The database file is as secret as a password.
"""

from __future__ import annotations

import contextlib
import json
import logging
import os
import threading
from datetime import UTC, datetime
from pathlib import Path
from typing import Any

from sqlalchemy import URL, create_engine, delete, event, func, make_url, select, text
from sqlalchemy.engine import Engine
from sqlalchemy.exc import SQLAlchemyError

from zeeflow_player import config
from zeeflow_player.models import metadata, queue_tracks, settings, tidal_session

log = logging.getLogger("db")

# PostgreSQL: connect within 5 s; notice a dead server by keepalives; bound every statement.
POSTGRES_OPTIONS = {
    "connect_timeout": 5,
    "keepalives": 1,
    "keepalives_idle": 10,
    "keepalives_interval": 5,
    "keepalives_count": 3,
    "options": "-c statement_timeout=10000",
}
SQLITE_BUSY_TIMEOUT_S = 10


class StoreError(Exception):
    """A database call failed. The message carries the exception class and SQLSTATE only."""


def engine_url(raw: str) -> URL:
    """DATABASE_URL as a SQLAlchemy URL, with psycopg 3 for PostgreSQL."""
    url = make_url(raw)
    if url.drivername in ("postgres", "postgresql"):
        url = url.set(drivername="postgresql+psycopg")
    if url.get_backend_name() not in ("sqlite", "postgresql"):
        raise ValueError(f"DATABASE_URL: {url.get_backend_name()} is not supported")
    return url


def insert(table):
    """INSERT with ON CONFLICT, which both databases have, each in its own dialect."""
    if database().engine.dialect.name == "sqlite":
        from sqlalchemy.dialects.sqlite import insert as dialect_insert
    else:
        from sqlalchemy.dialects.postgresql import insert as dialect_insert
    return dialect_insert(table)


def describe(error: BaseException) -> str:
    """`ClassName[SQLSTATE]` of a database error, never its text."""
    orig = getattr(error, "orig", None) or error
    state = getattr(orig, "sqlstate", None)
    return f"{type(orig).__name__}[{state}]" if state else type(orig).__name__


def _sqlite_connect(connection, _record) -> None:
    # WAL: readers never wait for the writer. The file must be on a local disk, not a share.
    connection.execute("PRAGMA journal_mode=WAL")
    connection.execute("PRAGMA synchronous=NORMAL")


class Database:
    def __init__(self, raw_url: str) -> None:
        url = engine_url(raw_url)
        self.sqlite_file: Path | None = None
        if url.get_backend_name() == "sqlite":
            if not url.database or url.database == ":memory:":
                raise ValueError("DATABASE_URL: SQLite needs a file, sqlite:///<path>")
            self.sqlite_file = Path(url.database).expanduser()
            self.engine: Engine = create_engine(
                url.set(database=str(self.sqlite_file)),
                hide_parameters=True,
                connect_args={"timeout": SQLITE_BUSY_TIMEOUT_S},
            )
            event.listen(self.engine, "connect", _sqlite_connect)
        else:
            self.engine = create_engine(
                url,
                pool_pre_ping=True,
                pool_size=5,
                max_overflow=10,
                pool_timeout=10,
                hide_parameters=True,
                connect_args=POSTGRES_OPTIONS,
            )

    def check(self) -> None:
        """One round trip. Raises when the database is unreachable."""
        with self.engine.connect() as connection:
            connection.execute(text("SELECT 1"))

    def create(self) -> None:
        """Make the file (readable by its owner only: it holds the login) and missing tables."""
        if self.sqlite_file is not None:
            self.sqlite_file.parent.mkdir(parents=True, exist_ok=True)
            with contextlib.suppress(FileExistsError):
                os.close(os.open(self.sqlite_file, os.O_CREAT | os.O_EXCL, 0o600))
        metadata.create_all(self.engine)

    def close(self) -> None:
        self.engine.dispose()


_lock = threading.Lock()
_database: Database | None = None


def database() -> Database:
    """The process's Database, created on first use from DATABASE_URL."""
    global _database
    if _database is None:
        with _lock:
            if _database is None:
                _database = Database(config.DATABASE_URL)
    return _database


def configure(url: str) -> Database:
    """Point the module at `url` (tests); closes the previous Database."""
    global _database
    with _lock:
        if _database is not None:
            _database.close()
        _database = Database(url)
        return _database


def init() -> None:
    """Create what is missing (the start of the player and of the login command)."""
    database().create()


def close() -> None:
    """Dispose the pool (shutdown, tests)."""
    global _database
    with _lock:
        if _database is not None:
            _database.close()
            _database = None


def _best_effort(what: str, write) -> bool:
    """Run `write` (a callable taking the Engine); on a database error log it and return False.
    One retry when the pooled connection turned out to be dead (a failover): reconnecting is
    quick, a second timeout is not worth blocking the caller for."""
    for attempt in (1, 2):
        try:
            write(database().engine)
            return True
        except SQLAlchemyError as e:
            if attempt == 1 and getattr(e, "connection_invalidated", False):
                continue
            log.warning("%s not persisted (%s); carrying on", what, describe(e))
            return False
    return False  # pragma: no cover


# --- Queue ---


def save_queue(queue: list[dict]) -> bool:
    """Replace the entire queue, in one transaction. False when the database could not take it."""
    rows = [
        {"position": i, "track_id": track["id"], "metadata": json.dumps(track)}
        for i, track in enumerate(queue)
    ]

    def write(engine: Engine) -> None:
        with engine.begin() as c:
            c.execute(delete(queue_tracks))
            if rows:
                c.execute(queue_tracks.insert(), rows)

    return _best_effort("queue", write)


def load_queue() -> list[dict]:
    """Load queue ordered by position."""
    try:
        with database().engine.connect() as c:
            rows = c.execute(
                select(queue_tracks.c.metadata).order_by(queue_tracks.c.position)
            ).all()
    except SQLAlchemyError as e:
        raise StoreError(f"queue load failed ({describe(e)})") from None
    return [json.loads(row[0]) for row in rows]


# --- Settings ---


def set_setting(key: str, value: str) -> bool:
    """Upsert one setting. False when the database could not take it."""
    statement = insert(settings).values(key=key, value=value)
    statement = statement.on_conflict_do_update(
        index_elements=[settings.c.key], set_={"value": statement.excluded.value}
    )

    def write(engine: Engine) -> None:
        with engine.begin() as c:
            c.execute(statement)

    return _best_effort(f"setting {key}", write)


def get_setting(key: str, default: str | None = None) -> str | None:
    try:
        with database().engine.connect() as c:
            row = c.execute(select(settings.c.value).where(settings.c.key == key)).first()
    except SQLAlchemyError as e:
        raise StoreError(f"setting load failed ({describe(e)})") from None
    return row[0] if row else default


# --- TIDAL login (one row) ---


def _session_values(token_type, access_token, refresh_token, expiry_time, is_pkce) -> dict:
    """The row's values, validated BEFORE any SQL is sent (a rejected row's values would reach the
    server's log and error message). Raises StoreError naming the field, never its value."""
    for field, value in (
        ("token_type", token_type),
        ("access_token", access_token),
        ("refresh_token", refresh_token),
    ):
        if not isinstance(value, str) or not value.strip():
            raise StoreError(f"invalid TIDAL login: {field} must be a non-empty string")
    if expiry_time is not None and not isinstance(expiry_time, datetime):
        raise StoreError("invalid TIDAL login: expiry_time must be a datetime or None")
    if not isinstance(is_pkce, bool):
        raise StoreError("invalid TIDAL login: is_pkce must be a boolean")
    return {
        "id": 1,
        "token_type": token_type,
        "access_token": access_token,
        "refresh_token": refresh_token,
        # an aware time as UTC: SQLite drops the zone (a naive one is UTC already)
        "expiry_time": expiry_time.astimezone(UTC)
        if expiry_time is not None and expiry_time.tzinfo
        else expiry_time,
        "is_pkce": is_pkce,
    }


def save_tidal_session(
    token_type: str,
    access_token: str,
    refresh_token: str,
    expiry_time: datetime | None,
    is_pkce: bool,
) -> None:
    """Upsert the single session row (atomic: concurrent refreshes cannot interleave a row).
    Raises StoreError, whose message never carries a token."""
    values = _session_values(token_type, access_token, refresh_token, expiry_time, is_pkce)
    statement = insert(tidal_session).values(**values, updated_at=func.now())
    statement = statement.on_conflict_do_update(
        index_elements=[tidal_session.c.id],
        set_={k: statement.excluded[k] for k in (*values, "updated_at") if k != "id"},
    )
    try:
        with database().engine.begin() as c:
            c.execute(statement)
    except SQLAlchemyError as e:
        raise StoreError(f"TIDAL login not saved ({describe(e)})") from None


def load_tidal_session() -> dict[str, Any] | None:
    """The session row as a dict (token_type, access_token, refresh_token, expiry_time as an
    aware datetime or None, is_pkce, updated_at), or None when there is none."""
    try:
        with database().engine.connect() as c:
            row = c.execute(select(tidal_session).where(tidal_session.c.id == 1)).mappings().first()
    except SQLAlchemyError as e:
        raise StoreError(f"TIDAL login not loaded ({describe(e)})") from None
    if row is None:
        return None
    data = dict(row)
    for key in ("expiry_time", "updated_at"):  # SQLite keeps no time zone: what we store is UTC
        if data[key] is not None and data[key].tzinfo is None:
            data[key] = data[key].replace(tzinfo=UTC)
    return data
