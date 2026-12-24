# SPDX-License-Identifier: MIT
"""Pure-logic tests: window math, ReplayGain clamping, local-path security."""

import pytest

from zeeflow_player.player import MAX_CACHED, matched_trim, window_range
from zeeflow_player.state import valid_local_relpath

# --- window_range ---


def test_window_at_start():
    assert window_range(0, 10) == (0, MAX_CACHED)


def test_window_mid_queue():
    start, end = window_range(5, 10)
    assert start == 5
    assert end == 5 + MAX_CACHED


def test_window_clamps_at_queue_end():
    assert window_range(9, 10) == (9, 10)


def test_window_empty_queue():
    _start, end = window_range(0, 0)
    assert end <= 0


# --- matched_trim ---


@pytest.mark.parametrize(
    ("rg", "baseline", "expected"),
    [
        (None, 0, 0),  # no replay gain: the baseline
        (-6.4, 0, -6.4),
        (3.0, 0, 0),  # never louder than the volume the user set
        (-70.0, 0, -60),
        (-6.0, -10, -16),  # baseline added
        ("garbage", -5, -5),
        (float("nan"), -5, -5),
        (None, -80, -60),
    ],
)
def test_matched_trim(rg, baseline, expected):
    assert matched_trim({"replay_gain": rg}, baseline) == expected


def test_matched_trim_no_meta():
    assert matched_trim(None, -7) == -7


# --- valid_local_relpath ---


@pytest.mark.parametrize(
    "bad",
    [
        "",  # empty
        "../../etc/passwd",  # classic traversal
        "a/../../../etc/passwd",  # nested traversal
        "x\n.flac",  # newline injection
        "x\r.flac",
        "x\x00.flac",  # NUL
    ],
)
def test_rejects_unsafe_paths(bad):
    assert valid_local_relpath(bad) is False


def test_rejects_absolute_path_escape():
    # realpath(join(root, "/etc/passwd")) == "/etc/passwd" -> outside root
    assert valid_local_relpath("/etc/passwd") is False


@pytest.mark.parametrize(
    "good",
    [
        "Artist/Album/01 Song.flac",
        "a.mp3",
        "weird name (remaster) [2020]/track.flac",
    ],
)
def test_accepts_normal_relative_paths(good):
    assert valid_local_relpath(good) is True
