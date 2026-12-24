# SPDX-License-Identifier: MIT
"""The database tables: the queue, the settings and the TIDAL login. `db.init()` creates the ones
that are missing; a change to an existing table needs a step of its own there."""

from sqlalchemy import (
    BigInteger,
    Boolean,
    CheckConstraint,
    Column,
    DateTime,
    MetaData,
    SmallInteger,
    Table,
    Text,
    func,
)

metadata = MetaData()

queue_tracks = Table(
    "queue_tracks",
    metadata,
    Column("position", BigInteger, primary_key=True, autoincrement=False),
    Column("track_id", BigInteger, nullable=False),
    # the whole queue entry as JSON text
    Column("metadata", Text, nullable=False),
)

settings = Table(
    "settings",
    metadata,
    Column("key", Text, primary_key=True),
    Column("value", Text, nullable=False),
)

tidal_session = Table(
    "tidal_session",
    metadata,
    Column("id", SmallInteger, primary_key=True, autoincrement=False, server_default="1"),
    Column("token_type", Text, nullable=False),
    Column("access_token", Text, nullable=False),
    Column("refresh_token", Text, nullable=False),
    Column("expiry_time", DateTime(timezone=True), nullable=True),
    Column("is_pkce", Boolean, nullable=False),
    Column("updated_at", DateTime(timezone=True), nullable=False, server_default=func.now()),
    CheckConstraint("id = 1", name="tidal_session_single_row"),
)
