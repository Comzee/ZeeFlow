# SPDX-License-Identifier: MIT
"""The tests' own folders and settings, set before the package reads them at import."""

from __future__ import annotations

import os
import shutil
import tempfile

import pytest

_dir = tempfile.mkdtemp(prefix="zeeflow-player-tests-")
for _name in list(os.environ):
    if _name.startswith(("STREAM_", "HOST_", "PLAYER_")) or _name in (
        "UI_BIND",
        "PORT",
        "PUBLIC_ORIGIN",
        "ALLOWED_HOSTS",
        "MUSIC_ROOT",
        "DATABASE_URL",
        "LOG_LEVEL",
    ):
        del os.environ[_name]
os.environ["DATA_DIR"] = _dir


def pytest_sessionfinish(session: pytest.Session) -> None:
    shutil.rmtree(_dir, ignore_errors=True)


@pytest.fixture
def store(tmp_path):
    """The db module on a fresh SQLite file."""
    from zeeflow_player import db

    db.configure(f"sqlite:///{(tmp_path / 'player.db').as_posix()}")
    db.init()
    yield db
    db.close()
