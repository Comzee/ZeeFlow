# SPDX-License-Identifier: MIT
"""auth_tidal: PKCE-only login, the session row and `check`. The row store is
a dict here; the real row is in tests/test_db.py."""

import io
import time
from datetime import UTC, datetime, timedelta

import pytest

from zeeflow_player import auth_tidal, db

REDIRECT = "https://tidal.com/android/login/auth?code=SECRETCODE123&state=x"


class FakeUser:
    first_name = "Ada"
    last_name = "Lovelace"


class FakeSession:
    """Stands in for tidalapi.Session; records calls."""

    instances = []
    load_ok = True
    refresh_changes_token = True
    refresh_result = True
    check_ok = True
    load_raises = False

    def __init__(self):
        self.calls = []
        self.token_type = "Bearer"
        self.access_token = "acc-1"
        self.refresh_token = "ref-1"
        self.expiry_time = datetime(2026, 1, 1, 12, 0, 0)
        self.is_pkce = False
        self.user = FakeUser()
        FakeSession.instances.append(self)

    def load_oauth_session(
        self, token_type, access_token, refresh_token, expiry_time=None, is_pkce=False
    ):
        self.calls.append(("load_oauth_session", is_pkce))
        if FakeSession.load_raises:
            raise Exception("RAWPROVIDERERROR token expired")
        self.token_type, self.access_token, self.refresh_token = (
            token_type,
            access_token,
            refresh_token,
        )
        self.expiry_time, self.is_pkce = expiry_time, is_pkce
        return FakeSession.load_ok

    def pkce_login_url(self):
        self.calls.append(("pkce_login_url",))
        return "https://login.tidal.com/authorize?x=1"

    def pkce_get_auth_token(self, url):
        self.calls.append(("pkce_get_auth_token",))
        if "code=" not in url:
            raise Exception("The provided redirect url looks wrong: " + url)
        return {
            "access_token": "acc-new",
            "refresh_token": "ref-new",
            "token_type": "Bearer",
            "expires_in": 14400,
        }

    def process_auth_token(self, tok, is_pkce_token=True):
        self.calls.append(("process_auth_token", is_pkce_token))
        self.access_token, self.refresh_token = tok["access_token"], tok["refresh_token"]
        self.expiry_time = datetime.now(UTC).replace(tzinfo=None) + timedelta(
            seconds=tok["expires_in"]
        )
        self.is_pkce = is_pkce_token
        return True

    def login_oauth(self):  # must never be called
        self.calls.append(("login_oauth",))
        raise AssertionError("device-code login used")

    def check_login(self):
        self.calls.append(("check_login", self.access_token))
        return FakeSession.check_ok

    def token_refresh(self, refresh_token):
        self.calls.append(("token_refresh", refresh_token))
        if FakeSession.refresh_changes_token:
            self.access_token = "acc-2"
        self.expiry_time = datetime(2030, 1, 1, 0, 0, 0)
        return FakeSession.refresh_result


STORE: dict = {}


def fake_save(token_type, access_token, refresh_token, expiry_time, is_pkce):
    STORE.update(
        token_type=token_type,
        access_token=access_token,
        refresh_token=refresh_token,
        expiry_time=expiry_time,
        is_pkce=is_pkce,
    )


@pytest.fixture(autouse=True)
def fake_tidalapi(tmp_path, monkeypatch):
    FakeSession.instances = []
    FakeSession.load_ok = True
    FakeSession.refresh_changes_token = True
    FakeSession.refresh_result = True
    FakeSession.check_ok = True
    FakeSession.load_raises = False
    monkeypatch.setattr(auth_tidal.tidalapi, "Session", FakeSession)
    STORE.clear()
    monkeypatch.setattr(db, "init", lambda: None)
    monkeypatch.setattr(db, "close", lambda: None)
    monkeypatch.setattr(db, "save_tidal_session", fake_save)
    monkeypatch.setattr(db, "load_tidal_session", lambda: dict(STORE) or None)


def pkce_session():
    s = FakeSession()
    s.is_pkce = True
    return s


def test_save_writes_the_row_with_the_flag_and_an_aware_expiry():
    auth_tidal.save_session(pkce_session())
    assert STORE["is_pkce"] is True
    assert STORE["access_token"] == "acc-1"
    assert STORE["refresh_token"] == "ref-1"
    assert STORE["token_type"] == "Bearer"
    expiry = STORE["expiry_time"]
    assert expiry.tzinfo is not None
    # tidalapi's naive expiry is UTC (utcnow()): the same wall clock, stamped UTC
    assert expiry == datetime(2026, 1, 1, 12, 0, tzinfo=UTC)
    assert expiry.utcoffset() == timedelta(0)


def test_save_keeps_a_missing_expiry_as_none():
    s = pkce_session()
    s.expiry_time = None
    auth_tidal.save_session(s)
    assert STORE["expiry_time"] is None


def test_save_does_not_log_the_tokens(caplog):
    caplog.set_level("DEBUG")
    auth_tidal.save_session(pkce_session())
    assert "acc-1" not in caplog.text
    assert "ref-1" not in caplog.text


def test_save_wraps_nothing_a_store_error_passes_through(monkeypatch):
    def boom(**kw):
        raise db.StoreError("TIDAL login not saved (OperationalError)")

    monkeypatch.setattr(db, "save_tidal_session", boom)
    with pytest.raises(db.StoreError) as e:
        auth_tidal.save_session(pkce_session())
    assert "acc-1" not in str(e.value)
    assert "ref-1" not in str(e.value)


def test_save_refuses_non_pkce_session():
    s = FakeSession()  # is_pkce False
    with pytest.raises(ValueError):
        auth_tidal.save_session(s)
    assert STORE == {}


def test_load_passes_is_pkce():
    auth_tidal.save_session(pkce_session())
    s = auth_tidal.load_session()
    assert s is FakeSession.instances[-1]
    assert ("load_oauth_session", True) in s.calls
    assert s.is_pkce is True


def test_load_returns_none_for_a_row_without_the_flag_and_makes_no_session_call():
    STORE.update(
        token_type="Bearer", access_token="a", refresh_token="r", expiry_time=None, is_pkce=False
    )
    assert auth_tidal.load_session() is None
    assert FakeSession.instances == []


@pytest.mark.skipif(not hasattr(time, "tzset"), reason="Windows")
def test_load_gives_tidalapi_the_naive_utc_expiry(monkeypatch):
    # a non-UTC host must not shift it
    monkeypatch.setenv("TZ", "America/Chicago")
    time.tzset()
    try:
        auth_tidal.save_session(pkce_session())
        s = auth_tidal.load_session()
    finally:
        monkeypatch.delenv("TZ")
        time.tzset()
    assert s.expiry_time == datetime(2026, 1, 1, 12, 0, 0)
    assert s.expiry_time.tzinfo is None


def test_load_returns_none_when_there_is_no_row():
    assert auth_tidal.load_session() is None
    assert FakeSession.instances == []


def test_load_returns_none_when_tidal_rejects():
    auth_tidal.save_session(pkce_session())
    FakeSession.load_ok = False
    assert auth_tidal.load_session() is None


def test_login_flow_order_saves_and_never_uses_login_oauth(monkeypatch, capsys):
    monkeypatch.setattr("sys.stdin", io.StringIO(REDIRECT + "\n"))
    assert auth_tidal.main(["login"]) == 0
    s = FakeSession.instances[-1]
    assert [c[0] for c in s.calls] == [
        "pkce_login_url",
        "pkce_get_auth_token",
        "process_auth_token",
    ]
    assert ("process_auth_token", True) in s.calls
    assert STORE["is_pkce"] is True
    out = capsys.readouterr().out
    assert "Ada" in out
    assert "SECRETCODE123" not in out


def test_no_argument_means_login(monkeypatch):
    monkeypatch.setattr("sys.stdin", io.StringIO(REDIRECT + "\n"))
    assert auth_tidal.main([]) == 0
    assert FakeSession.instances[-1].calls[0][0] == "pkce_login_url"


def test_login_error_does_not_echo_redirect_url(monkeypatch, capsys):
    bad = "https://example.com/oops?code=LEAKYCODE999"

    class Bad(FakeSession):
        def pkce_get_auth_token(self, url):
            raise Exception("The provided redirect url looks wrong: " + url)

    monkeypatch.setattr(auth_tidal.tidalapi, "Session", Bad)
    monkeypatch.setattr("sys.stdin", io.StringIO(bad + "\n"))
    with pytest.raises(SystemExit) as e:
        auth_tidal.main(["login"])
    assert e.value.code == 1
    cap = capsys.readouterr()
    assert "LEAKYCODE999" not in cap.out + cap.err
    assert "example.com" not in cap.out + cap.err
    assert STORE == {}


def test_check_succeeds_and_persists_new_token(capsys):
    auth_tidal.save_session(pkce_session())
    assert auth_tidal.main(["check"]) == 0
    assert STORE["access_token"] == "acc-2"
    out = capsys.readouterr().out
    assert "Ada" in out
    assert "2030-01-01" in out
    assert "acc-2" not in out
    assert not any(c[0] == "login_oauth" for s in FakeSession.instances for c in s.calls)


def test_check_fails_when_refresh_returns_same_token():
    auth_tidal.save_session(pkce_session())
    FakeSession.refresh_changes_token = False
    assert auth_tidal.main(["check"]) == 1
    assert STORE["access_token"] == "acc-1"


def test_check_fails_when_refresh_rejected_or_no_session():
    assert auth_tidal.main(["check"]) == 1  # no row
    auth_tidal.save_session(pkce_session())
    FakeSession.refresh_result = False
    assert auth_tidal.main(["check"]) == 1


def test_check_calls_api_with_new_token_and_fails_when_it_is_rejected(capsys):
    auth_tidal.save_session(pkce_session())
    FakeSession.check_ok = False
    assert auth_tidal.main(["check"]) == 1
    s = FakeSession.instances[-1]
    assert ("check_login", "acc-2") in s.calls  # called after the refresh, with the new token
    assert "OK:" not in capsys.readouterr().out


def test_check_sanitizes_a_session_restore_error(capsys):
    auth_tidal.save_session(pkce_session())
    FakeSession.load_raises = True
    assert auth_tidal.main(["check"]) == 1
    cap = capsys.readouterr()
    assert "RAWPROVIDERERROR" not in cap.out + cap.err
    assert "zeeflow-player tidal login" in cap.err


def test_an_unknown_argument_is_a_usage_error():
    assert auth_tidal.main(["bogus"]) == 2


def test_cli_reports_an_unusable_database_without_its_text(monkeypatch, capsys):
    def down():
        raise RuntimeError("could not connect to postgresql://user:SECRETPW@host/db")

    monkeypatch.setattr(db, "init", down)
    assert auth_tidal.main(["check"]) == 1
    cap = capsys.readouterr()
    assert "SECRETPW" not in cap.out + cap.err
    assert "DATABASE_URL" in cap.err
