# SPDX-License-Identifier: MIT
"""The TIDAL login, with your own account.

    zeeflow-player tidal login     open the printed address, log in there, paste the address back
    zeeflow-player tidal check     refresh the login, save it, make one call

It uses tidalapi (https://github.com/EbbLabs/python-tidal, LGPL-3.0-or-later) with that library's
own defaults: no client id, secret or key is in this project. tidalapi knows two ways to log in;
only its PKCE way is used, because the other one gets lossy audio for many tracks. A saved login
that is not a PKCE one is refused.

The login lives in the one-row table `tidal_session` (db.py). Its tokens are as good as a
password: they never reach a log line or an error message. This module is the one place that
builds a tidalapi.Session; every call to TIDAL after that goes through tidal/gateway.py.
"""

import logging
import sys
from datetime import UTC, datetime

import tidalapi

from zeeflow_player import db

log = logging.getLogger(__name__)

RELOGIN_HINT = "zeeflow-player tidal login"


def user_name(session, field: str = "first_name") -> str:
    """The account's first (or last) name for a log line; tidalapi types `user` loosely."""
    return str(getattr(getattr(session, "user", None), field, None) or "?")


def _utc(moment: datetime | None) -> datetime | None:
    """tidalapi (0.8.11) sets expiry_time with datetime.utcnow(): a naive datetime that is UTC.
    Store it as an aware instant; an explicit offset is kept as given."""
    if moment is None:
        return None
    return moment.replace(tzinfo=UTC) if moment.tzinfo is None else moment.astimezone(UTC)


def _naive_utc(moment: datetime | None) -> datetime | None:
    """The stored instant back to the naive UTC datetime tidalapi compares against utcnow()."""
    return moment.astimezone(UTC).replace(tzinfo=None) if moment else None


def save_session(session):
    """Write the session row (one atomic upsert). Refuses a non-PKCE session. Raises
    db.StoreError (class and SQLSTATE only, no token) when the database fails."""
    if getattr(session, "is_pkce", False) is not True:
        raise ValueError("refusing to save a non-PKCE Tidal session")
    db.save_tidal_session(
        token_type=session.token_type,
        access_token=session.access_token,
        refresh_token=session.refresh_token,
        expiry_time=_utc(session.expiry_time),
        is_pkce=True,
    )
    log.info("Session saved")


def load_session():
    """Return a logged-in PKCE tidalapi.Session, or None (no row, a non-PKCE row, or a
    session Tidal rejects)."""
    data = db.load_tidal_session()
    if data is None:
        log.warning("No TIDAL login saved: run `%s`", RELOGIN_HINT)
        return None
    if data["is_pkce"] is not True:
        log.warning(
            "The Tidal session row is not a PKCE session: device-code sessions "
            "are not supported any more: run `%s`",
            RELOGIN_HINT,
        )
        return None
    session = tidalapi.Session()
    success = session.load_oauth_session(
        token_type=data["token_type"],
        access_token=data["access_token"],
        refresh_token=data["refresh_token"],
        expiry_time=_naive_utc(data["expiry_time"]),
        is_pkce=True,
    )
    if success:
        log.info("Restored session for: %s %s", user_name(session), user_name(session, "last_name"))
        return session
    log.warning("Saved Tidal session rejected: run `%s`", RELOGIN_HINT)
    return None


def login():
    """Interactive PKCE login. Returns the saved session; raises SystemExit(1)
    with a message that carries neither the redirect URL nor tidalapi's text."""
    session = tidalapi.Session()
    print(
        "\nOpen this URL in a browser, log in to Tidal, then copy the address of the "
        "page you land on (a Tidal page that looks like an error; that is expected):\n"
    )
    print(f"  {session.pkce_login_url()}\n")
    print("Paste that address here and press Enter:")
    redirect = sys.stdin.readline().strip()
    try:
        token = session.pkce_get_auth_token(redirect)
        session.process_auth_token(token, is_pkce_token=True)
        save_session(session)
    except Exception as e:
        # Never echo the exception text: it can carry the redirect URL (the one-time code).
        print(
            f"Login failed ({type(e).__name__}): check the pasted address and run it again.",
            file=sys.stderr,
        )
        raise SystemExit(1) from None
    print(f"Logged in as: {user_name(session)}")
    return session


def check():
    """Load the saved session, force a refresh, save, then make one authenticated
    API call with the new token. Returns 0 only when the refresh produced a new
    access token and that call worked."""
    try:
        session = load_session()
    except Exception as e:
        # Never print the exception text: it is the provider's raw error.
        print(
            f"Session restore failed ({type(e).__name__}): run `{RELOGIN_HINT}`.", file=sys.stderr
        )
        return 1
    if session is None:
        print(f"No usable PKCE session: run `{RELOGIN_HINT}`.", file=sys.stderr)
        return 1
    old = session.access_token
    try:
        if not session.refresh_token or not session.token_refresh(session.refresh_token):
            print(f"Refresh token rejected: run `{RELOGIN_HINT}`.", file=sys.stderr)
            return 1
        if session.access_token == old:
            print("Refresh returned the same access token.", file=sys.stderr)
            return 1
        save_session(session)
        # An authenticated call with the NEW token (user/subscription, not a playback request).
        if not session.check_login():
            print("The refreshed access token was rejected by the API.", file=sys.stderr)
            return 1
        first_name = user_name(session)
    except Exception as e:
        print(f"Check failed ({type(e).__name__}).", file=sys.stderr)
        return 1
    expires = session.expiry_time.isoformat() if session.expiry_time else "unknown"
    print(f"OK: {first_name}, new access token expires {expires}")
    return 0


def main(argv=None):
    argv = sys.argv[1:] if argv is None else argv
    cmd = argv[0] if argv else "login"
    if cmd not in ("login", "check"):
        print("usage: zeeflow-player tidal [login|check]", file=sys.stderr)
        return 2
    try:
        db.init()  # the table must exist (the app may not have started yet)
    except Exception as e:
        # Never print the exception text: it can carry the connection URI.
        print(f"Database not usable ({db.describe(e)}): check DATABASE_URL.", file=sys.stderr)
        return 1
    try:
        if cmd == "login":
            login()
            return 0
        return check()
    finally:
        db.close()


if __name__ == "__main__":
    logging.basicConfig(level=logging.INFO, format="%(message)s")
    sys.exit(main())
