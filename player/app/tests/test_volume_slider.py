# SPDX-License-Identifier: MIT
"""The volume slider during a switch of output (static/core/volume-slider.js): it never offers the previous output's
level for the new output. Runs under node, skipped without it."""

import json
import shutil
import subprocess
from pathlib import Path

import pytest

CORE = Path(__file__).resolve().parents[1] / "src/zeeflow_player/static/core"

pytestmark = pytest.mark.skipif(shutil.which("node") is None, reason="needs node")

SETUP = """
const slider = { min: '-60', max: '0', value: 0, disabled: false, title: '', addEventListener() {} };
const shown = [], told = [];
const volume = initVolumeSlider({ slider, show: (db) => shown.push(db), toast: (text) => told.push(text) });
const at = (output, db) => volume.status({ state: '0', active_output: output, volume: db, plays_on: {} });
const now = () => [slider.disabled, slider.disabled ? null : slider.value, shown.at(-1)];
const seen = [];
at('speakers', -10); seen.push(now());
"""


def run_node(tmp_path, body: str):
    script = tmp_path / "t.mjs"
    script.write_text(
        "globalThis.document ??= { addEventListener() {}, getElementById: () => null, querySelector: () => null };\n"
        f"const {{ initVolumeSlider }} = await import({json.dumps((CORE / 'volume-slider.js').as_uri())});\n"
        f"{SETUP}{body}\nconsole.log(JSON.stringify(seen)); process.exit(0);\n"
    )
    res = subprocess.run(["node", str(script)], capture_output=True, text=True, timeout=30)
    assert res.returncode == 0, res.stderr
    return json.loads(res.stdout)


LOCKED = [True, None, None]


def test_locked_from_the_switch_until_the_new_level_is_known(tmp_path):
    got = run_node(
        tmp_path,
        """
volume.switched('headphones'); seen.push(now());
at('speakers', -10); seen.push(now());                      // a status that still names the one before
volume.limits({ min_db: -60, max_db: -20 }); seen.push(now());
volume.toggleMute(); seen.push(now());
at('headphones', -35); seen.push(now());
""",
    )
    assert got == [[False, -10, -10], LOCKED, LOCKED, LOCKED, LOCKED, [False, -35, -35]]


def test_a_refused_switch_shows_the_old_level_again(tmp_path):
    got = run_node(
        tmp_path,
        "volume.switched('headphones'); seen.push(now()); volume.restore(); seen.push(now());",
    )
    assert got == [[False, -10, -10], LOCKED, [False, -10, -10]]


def test_every_status_counts_again_once_the_switch_is_answered(tmp_path):
    got = run_node(
        tmp_path,
        "volume.switched('headphones'); volume.settled(); at('desk', -25); seen.push(now());",
    )
    assert got[-1] == [False, -25, -25]
