# SPDX-License-Identifier: MIT
"""core/preload.js: what the pages offer for an output whose target plays from its own memory, and
what they say about music that goes on after a stop. Runs under node, skipped without it."""

import json
import shutil
import subprocess
from pathlib import Path

import pytest

CORE = Path(__file__).resolve().parent.parent / "src" / "zeeflow_player" / "static" / "core"

pytestmark = pytest.mark.skipif(shutil.which("node") is None, reason="needs node")

MEMORY = {"name": "desk", "label": "Desk", "preload": True}
PLAIN = {"name": "desk", "label": "Desk"}


def run_node(tmp_path, body: str):
    script = tmp_path / "run.mjs"
    script.write_text(
        f"import {{ reach, memoryNote, faultNote, playRefused }} from {json.dumps((CORE / 'preload.js').as_uri())};\n"
        f"console.log(JSON.stringify({body}));\n"
    )
    res = subprocess.run(["node", str(script)], capture_output=True, text=True, check=True)
    return json.loads(res.stdout)


@pytest.mark.parametrize(
    ("state", "loading", "output", "allowed"),
    [
        ("2", False, MEMORY, []),
        ("2", True, MEMORY, ["seek", "dspNow"]),
        ("1", True, MEMORY, ["pause", "seek", "dspNow"]),  # there the button is play
        ("0", False, MEMORY, ["pause", "seek", "volume", "dspNow"]),
        ("2", False, PLAIN, ["pause", "seek", "volume", "dspNow"]),
        ("2", False, None, ["pause", "seek", "volume", "dspNow"]),
    ],
)
def test_what_reaches_the_target(tmp_path, state, loading, output, allowed):
    status = {"state": state, "loading": loading}
    got = run_node(tmp_path, f"reach({json.dumps(status)}, {json.dumps(output)} ?? undefined)")
    assert [k for k, v in got.items() if v] == allowed


@pytest.mark.parametrize(
    ("status", "output", "words"),
    [
        (
            {"state": "0", "plays_on": {"desk": 84}},
            MEMORY,
            "DESK plays on from its memory for about 90 s",
        ),
        (
            {"state": "2", "plays_on": {"desk": 600}, "active_output": "tv"},
            PLAIN,
            "for about 10 min",
        ),
        (
            {"state": "2", "plays_on": {"desk": 600}},
            MEMORY,
            "DESK plays from its memory, about 10 min more. Its volume is set at the amplifier.",
        ),
        ({"state": "2"}, MEMORY, "Desk plays from its memory. Its volume is set at the amplifier."),
        # a new play is tried while the old music goes on
        ({"state": "2", "loading": True, "plays_on": {"desk": 20}}, MEMORY, "DESK plays on from"),
        ({"state": "2", "loading": True, "plays_on": {}}, MEMORY, "is loading the music"),
        ({"state": "0", "plays_on": {}}, MEMORY, ""),
        ({"state": "2"}, PLAIN, ""),  # a server without the fields
    ],
)
def test_the_user_is_told_what_plays_on(tmp_path, status, output, words):
    status = {"active_output": "desk", **status}
    note = run_node(
        tmp_path,
        f"memoryNote({json.dumps(status)}, {json.dumps(output)}, (n) => n.toUpperCase())",
    )
    assert words in note if words else note == ""


@pytest.mark.parametrize(
    ("fault", "plays_on", "shown"),
    [
        ({"output": "desk", "code": "out_of_reach"}, {}, "why"),  # the only warning there is
        ({"output": "desk", "code": "out_of_reach"}, {"desk": 20}, ""),  # memoryNote says it
        ({"output": "tv", "code": "out_of_reach"}, {"desk": 20}, "TV: why"),  # after a switch
        ({"output": "desk", "code": "output_lost"}, {"desk": 20}, "why"),
        ({"output": None, "code": "out_of_reach"}, {}, "why"),
    ],
)
def test_one_banner_for_music_that_plays_on(tmp_path, fault, plays_on, shown):
    fault = {**fault, "reason": "why"}
    status = {"state": "0", "active_output": "desk", "host_fault": fault, "plays_on": plays_on}
    got = run_node(
        tmp_path,
        f"[faultNote, playRefused].map((f) => f({json.dumps(status)}, (n) => n.toUpperCase()))",
    )
    assert got == [shown, "" if shown else "why"]  # what no banner says, a message says once
