# SPDX-License-Identifier: MIT
"""db.py on a real SQLite file: the queue, the settings, the TIDAL login row, and what happens when
the database is away. The same tests run on PostgreSQL when TEST_DATABASE_URL names a database that
may be emptied."""

import json
import logging
import os
import threading
from datetime import UTC, datetime, timedelta

import pytest
from sqlalchemy import inspect, text

from zeeflow_player import auth_tidal, db
from zeeflow_player.models import metadata

URL = os.environ.get("TEST_DATABASE_URL", "")


@pytest.fixture(params=["sqlite", "postgresql"])
def store(request, tmp_path):
    if request.param == "postgresql":
        if not URL:
            pytest.skip("needs TEST_DATABASE_URL")
        db.configure(URL)
        metadata.drop_all(db.database().engine)
    else:
        db.configure(f"sqlite:///{(tmp_path / 'player.db').as_posix()}")
    db.init()
    yield db
    db.close()


def track(i, **over):
    meta = {
        "id": 1000 + i,
        "title": f"Track {i}",
        "artist": "Ärtist ☃",
        "duration": 200 + i,
        "entry_id": f"e{i}",
    }
    meta.update(over)
    return meta


# --- the file and its tables ---


def test_the_file_is_made_with_its_folder_and_is_private(tmp_path):
    path = tmp_path / "new" / "player.db"
    db.configure(f"sqlite:///{path.as_posix()}")
    try:
        db.init()
        db.init()  # a second start changes nothing
        assert set(inspect(db.database().engine).get_table_names()) == {
            "queue_tracks",
            "settings",
            "tidal_session",
        }
        db.database().check()
        if os.name == "posix":
            assert path.stat().st_mode & 0o777 == 0o600
    finally:
        db.close()


@pytest.mark.parametrize(
    "raw", ["postgresql://app:pw@db.example:5432/app", "postgres://app:pw@127.0.0.1:5432/app"]
)
def test_postgres_urls_use_psycopg(raw):
    assert db.engine_url(raw).drivername == "postgresql+psycopg"


@pytest.mark.parametrize("raw", ["mysql://a@b/c", "sqlite://"])
def test_an_unusable_url_is_a_clear_error(raw):
    with pytest.raises(ValueError, match="DATABASE_URL"):
        db.Database(raw)


# --- queue ---


def test_queue_round_trip_keeps_order_and_metadata(store):
    queue = [track(i) for i in range(5)]
    assert store.load_queue() == []
    assert store.save_queue(queue) is True
    assert store.load_queue() == queue


def test_save_queue_replaces_the_whole_queue(store):
    store.save_queue([track(i) for i in range(5)])
    store.save_queue([track(9), track(3)])
    assert [t["id"] for t in store.load_queue()] == [1009, 1003]
    store.save_queue([])
    assert store.load_queue() == []


def test_queue_metadata_is_json_text_(store):
    store.save_queue([track(1)])
    with store.database().engine.connect() as c:
        row = c.execute(text("SELECT position, track_id, metadata FROM queue_tracks")).one()
    assert row[0] == 0
    assert row[1] == 1001
    assert json.loads(row[2]) == track(1)


def test_a_failing_save_queue_leaves_the_old_queue(store, caplog):
    store.save_queue([track(1), track(2)])
    with caplog.at_level(logging.WARNING, logger="db"):
        assert store.save_queue([track(3), track(4, id=None, title="LEAKY-TITLE")]) is False
    assert [t["id"] for t in store.load_queue()] == [1001, 1002]  # one transaction: all or nothing
    assert "not persisted" in caplog.text
    assert "IntegrityError" in caplog.text or "NotNullViolation[23502]" in caplog.text
    assert "LEAKY-TITLE" not in caplog.text


def test_large_queue_round_trips(store):
    queue = [track(i) for i in range(2000)]
    assert store.save_queue(queue)
    assert store.load_queue() == queue


# --- settings ---


def test_settings_round_trip(store):
    assert store.get_setting("quality") is None
    assert store.get_setting("quality", "LOSSLESS") == "LOSSLESS"
    assert store.set_setting("quality", "HI_RES") is True
    assert store.get_setting("quality") == "HI_RES"
    store.set_setting("quality", "LOW")  # overwrite
    assert store.get_setting("quality", "x") == "LOW"
    with store.database().engine.connect() as c:
        assert c.execute(text("SELECT count(*) FROM settings")).scalar_one() == 1


def test_concurrent_writers_and_readers_do_not_share_connections(store):
    errors = []

    def work(n):
        try:
            for i in range(20):
                store.set_setting(f"k{n}", str(i))
                store.get_setting(f"k{n}")
            store.save_queue([track(n)])
            store.load_queue()
        except Exception as e:
            errors.append(repr(e))

    threads = [threading.Thread(target=work, args=(n,)) for n in range(12)]
    for t in threads:
        t.start()
    for t in threads:
        t.join()
    assert errors == []
    assert all(store.get_setting(f"k{n}") == "19" for n in range(12))


# --- the Tidal session row ---

EXPIRY = datetime(2026, 5, 1, 12, 0, tzinfo=UTC)


def test_session_row_round_trip(store):
    assert store.load_tidal_session() is None
    store.save_tidal_session("Bearer", "acc", "ref", EXPIRY, True)
    row = store.load_tidal_session()
    assert (row["token_type"], row["access_token"], row["refresh_token"]) == (
        "Bearer",
        "acc",
        "ref",
    )
    assert row["is_pkce"] is True
    assert row["expiry_time"] == EXPIRY
    assert row["updated_at"] is not None


def test_session_save_is_an_upsert_of_one_row(store):
    store.save_tidal_session("Bearer", "acc-1", "ref-1", EXPIRY, True)
    first = store.load_tidal_session()["updated_at"]
    store.save_tidal_session("Bearer", "acc-2", "ref-2", None, True)
    row = store.load_tidal_session()
    assert row["access_token"] == "acc-2"
    assert row["expiry_time"] is None
    assert row["updated_at"] >= first
    with store.database().engine.connect() as c:
        assert c.execute(text("SELECT count(*) FROM tidal_session")).scalar_one() == 1


def test_session_table_refuses_a_second_row(store):
    store.save_tidal_session("Bearer", "acc", "ref", EXPIRY, True)
    with pytest.raises(Exception) as e, store.database().engine.begin() as c:
        c.execute(
            text(
                "INSERT INTO tidal_session (id, token_type, access_token, refresh_token, "
                "is_pkce) VALUES (2, 'Bearer', 'a', 'r', true)"
            )
        )
    assert "tidal_session_single_row" in str(e.value)


@pytest.mark.parametrize(
    "bad",
    [
        {"token_type": None},
        {"token_type": ""},
        {"access_token": None},
        {"access_token": "  "},
        {"refresh_token": None},
        {"refresh_token": 5},
        {"expiry_time": "2026-01-01"},
        {"is_pkce": None},
        {"is_pkce": 1},
    ],
)
def test_an_invalid_session_is_rejected_before_any_sql(bad, monkeypatch, caplog):
    """A row PostgreSQL rejects is quoted in the server's log, so the values never get that far."""

    def no_sql():
        raise AssertionError("SQL attempted for an invalid session")

    monkeypatch.setattr(db, "database", no_sql)
    values = {
        "token_type": "Bearer",
        "access_token": "SECRET-ACCESS",
        "refresh_token": "SECRET-REFRESH",
        "expiry_time": EXPIRY,
        "is_pkce": True,
        **bad,
    }
    with pytest.raises(db.StoreError) as e:
        db.save_tidal_session(**values)
    assert "SECRET" not in str(e.value)
    assert "invalid TIDAL login" in str(e.value)
    assert "SECRET" not in caplog.text


def test_a_failing_session_write_never_carries_a_token(store, caplog):
    """A failure in the database still names only its class and SQLSTATE."""
    with store.database().engine.begin() as c:
        c.execute(text("DROP TABLE tidal_session"))
    with pytest.raises(store.StoreError) as e:
        store.save_tidal_session("Bearer", "SECRET-ACCESS", "SECRET-REFRESH", EXPIRY, True)
    assert "SECRET" not in str(e.value) + caplog.text
    assert e.value.__cause__ is None
    assert e.value.__suppress_context__
    metadata.create_all(store.database().engine)


class MiniSession:
    """tidalapi.Session stand-in for auth_tidal's save/load against the real row."""

    instances = []

    def __init__(self):
        self.is_pkce = False
        self.token_type = "Bearer"
        self.access_token = "acc-real"
        self.refresh_token = "ref-real"
        self.expiry_time = datetime(2026, 5, 1, 12, 0, 0) + timedelta(hours=4)
        self.user = type("U", (), {"first_name": "Ada", "last_name": "L"})()
        MiniSession.instances.append(self)

    def load_oauth_session(
        self, token_type, access_token, refresh_token, expiry_time=None, is_pkce=False
    ):
        self.token_type, self.access_token, self.refresh_token = (
            token_type,
            access_token,
            refresh_token,
        )
        self.expiry_time, self.is_pkce = expiry_time, is_pkce
        return True


def test_save_then_load_session_through_auth_tidal(store, monkeypatch):
    monkeypatch.setattr(auth_tidal.tidalapi, "Session", MiniSession)
    saved = MiniSession()
    saved.is_pkce = True
    auth_tidal.save_session(saved)
    loaded = auth_tidal.load_session()
    assert loaded is not saved
    assert loaded.is_pkce is True
    assert (loaded.access_token, loaded.refresh_token) == ("acc-real", "ref-real")
    assert loaded.expiry_time == saved.expiry_time
    assert loaded.expiry_time.tzinfo is None


def test_a_non_pkce_row_is_refused(store, monkeypatch):
    monkeypatch.setattr(auth_tidal.tidalapi, "Session", MiniSession)
    MiniSession.instances = []
    store.save_tidal_session("Bearer", "a", "r", EXPIRY, False)
    assert auth_tidal.load_session() is None
    assert MiniSession.instances == []


# --- the database away ---


def test_writes_carry_on_and_reads_raise_when_the_database_is_away(caplog):
    db.close()
    pytest.importorskip("psycopg")
    db.configure("postgresql://nobody:SECRETPW@127.0.0.1:1/none")  # nothing listens on port 1
    try:
        with caplog.at_level(logging.WARNING, logger="db"):
            assert db.save_queue([track(1, title="LEAKY-TITLE")]) is False
            assert db.set_setting("quality", "LEAKYVALUE") is False
        assert "not persisted" in caplog.text
        for leaked in ("LEAKY-TITLE", "LEAKYVALUE", "SECRETPW"):
            assert leaked not in caplog.text
        with pytest.raises(db.StoreError) as e:
            db.get_setting("quality")
        assert "SECRETPW" not in str(e.value)
        with pytest.raises(db.StoreError):
            db.load_queue()
        with pytest.raises(db.StoreError) as e:
            db.save_tidal_session("Bearer", "SECRET-ACCESS", "SECRET-REFRESH", EXPIRY, True)
        assert "SECRET" not in str(e.value)
    finally:
        db.close()
