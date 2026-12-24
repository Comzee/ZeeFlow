# SPDX-License-Identifier: MIT
"""config.py: the defaults, and what the settings change."""

import importlib
from pathlib import Path

import pytest

from zeeflow_player import config

NAMES = (
    "UI_BIND",
    "PORT",
    "PLAYER_PASSWORD",
    "PUBLIC_ORIGIN",
    "ALLOWED_HOSTS",
    "MUSIC_ROOT",
    "DATABASE_URL",
    "HOST_URL",
    "HOST_TOKEN",
    "STREAM_BIND",
    "STREAM_PORT",
    "STREAM_ALLOWED_CLIENTS",
    "STREAM_BASE_URL",
    "STREAM_CACHE_DIR",
)


@pytest.fixture
def load(monkeypatch):
    def reload(**env):
        for name in NAMES:
            monkeypatch.delenv(name, raising=False)
        for k, v in env.items():
            monkeypatch.setenv(k, v)
        return importlib.reload(config)

    yield reload
    for name in NAMES:
        monkeypatch.delenv(name, raising=False)
    importlib.reload(config)


def test_with_nothing_set_everything_stays_on_this_machine(load):
    c = load()
    assert (c.UI_BIND, c.PORT) == ("127.0.0.1", 8877)
    assert (c.STREAM_BIND, c.STREAM_PORT) == ("127.0.0.1", 8878)
    assert c.STREAM_ALLOWED_CLIENTS == ["127.0.0.1"]
    assert c.stream_base_url() == "http://127.0.0.1:8878"
    assert c.HOST_URL is None
    assert c.PLAYER_PASSWORD is None
    assert f"sqlite:///{(c.DATA_DIR / 'player.db').as_posix()}" == c.DATABASE_URL
    assert Path(c.STREAM_CACHE_DIR).parent == c.DATA_DIR
    assert c.MUSIC_ROOT.endswith("Music")


def test_a_host_on_another_machine_opens_the_file_listener_for_it_alone(load):
    c = load(HOST_URL="http://192.168.1.30:18800/")
    assert c.HOST_URL == "http://192.168.1.30:18800"
    assert c.HOST_ADDRESS == ("192.168.1.30", 18800)
    assert c.STREAM_BIND == "0.0.0.0"
    assert c.STREAM_ALLOWED_CLIENTS == ["192.168.1.30"]
    assert c.UI_BIND == "127.0.0.1"


def test_a_host_on_this_machine_keeps_it_on_loopback(load):
    c = load(HOST_URL="http://localhost:18800")
    assert (c.STREAM_BIND, c.stream_base_url()) == ("127.0.0.1", "http://127.0.0.1:8878")


def test_overrides(load, tmp_path):
    c = load(
        HOST_URL="https://music-host.lan",
        MUSIC_ROOT=str(tmp_path),
        STREAM_PORT="9000",
        STREAM_ALLOWED_CLIENTS=" 10.0.0.5 , music-host.lan ",
        STREAM_BASE_URL="http://192.168.1.20:9000/",
        PUBLIC_ORIGIN="https://music.example.org/",
        ALLOWED_HOSTS="a.example.org, b.example.org",
    )
    assert c.HOST_ADDRESS == ("music-host.lan", 443)
    assert Path(c.MUSIC_ROOT) == tmp_path.resolve()
    assert c.STREAM_PORT == 9000
    assert c.STREAM_ALLOWED_CLIENTS == ["10.0.0.5", "music-host.lan"]
    assert c.stream_base_url() == "http://192.168.1.20:9000"
    assert c.PUBLIC_ORIGIN == "https://music.example.org"
    assert c.ALLOWED_HOSTS == ["a.example.org", "b.example.org"]


@pytest.mark.parametrize("bad", ["0", "abc", "70000", "-1"])
def test_a_bad_port_is_named(load, bad):
    with pytest.raises(ValueError, match="STREAM_PORT"):
        load(STREAM_PORT=bad)


@pytest.mark.parametrize("bad", ["192.168.1.30:18800", "ftp://x", "http://"])
def test_a_bad_host_url_is_named(bad):
    with pytest.raises(ValueError, match="HOST_URL"):
        config.host_address(bad)


def test_the_data_folder_is_the_usual_one_of_each_system(monkeypatch):
    monkeypatch.setattr(Path, "home", lambda: Path("/home/me"))
    monkeypatch.delenv("XDG_DATA_HOME", raising=False)
    monkeypatch.delenv("LOCALAPPDATA", raising=False)
    assert config.default_data_dir("linux") == Path("/home/me/.local/share/zeeflow-player")
    assert config.default_data_dir("darwin") == Path(
        "/home/me/Library/Application Support/zeeflow-player"
    )
    assert config.default_data_dir("win32") == Path("/home/me/AppData/Local/zeeflow-player")
