# SPDX-License-Identifier: MIT
"""The volume in the pages: a mute's level never crosses outputs (core/volume.js), every write names
its output and the level the user saw, and raises go one at a time (core/volume-writer.js). The JavaScript runs under node; without node these tests are skipped."""

import json
import shutil
import subprocess
from pathlib import Path

import pytest

CORE = Path(__file__).resolve().parent.parent / "src" / "zeeflow_player" / "static" / "core"


def run_node(tmp_path, body: str):
    script = tmp_path / "run.mjs"
    script.write_text(
        f"import {{ createVolumeMemory }} from {json.dumps((CORE / 'volume.js').as_uri())};\n"
        f"import * as api from {json.dumps((CORE / 'api.js').as_uri())};\n"
        f"import {{ createVolumeWriter }} from {json.dumps((CORE / 'volume-writer.js').as_uri())};\n"
        "const out = [];\n" + body + "\nconsole.log(JSON.stringify(out));\n"
    )
    res = subprocess.run(["node", str(script)], capture_output=True, text=True, check=True)
    return json.loads(res.stdout)


needs_node = pytest.mark.skipif(shutil.which("node") is None, reason="needs node")


@needs_node
def test_a_mute_right_after_a_switch_writes_nothing(tmp_path):
    """The slider still shows the speakers' -16 dB after a switch to the desk; a mute then must
    not keep -16 as the desk's level (and an unmute must not write it there)."""
    out = run_node(
        tmp_path,
        """
const v = createVolumeMemory();
v.reading('speakers');                 // the speakers' status: -16 on the slider
v.switched();                          // the switch to the desk, the slider still at -16
out.push(v.toggle('desk', -16));        // mute: nothing (null)
out.push(v.toggle('desk', -60));        // nor an unmute
v.reading('desk');                      // the desk's own reading: -30
out.push(v.toggle('desk', -30));        // mute now: -60
out.push(v.toggle('desk', -60));        // unmute: the desk's own -30
""",
    )
    assert out == [None, None, -60, -30]


@needs_node
def test_a_mute_before_any_reading_writes_nothing(tmp_path):
    out = run_node(tmp_path, "const v = createVolumeMemory(); out.push(v.toggle(null, -60));")
    assert out == [None]


@needs_node
def test_the_restore_level_is_kept_per_output(tmp_path):
    """Mute the speakers at -16, mute the desk at -30, unmute the speakers: -16."""
    out = run_node(
        tmp_path,
        """
const v = createVolumeMemory();
v.reading('speakers'); out.push(v.toggle('speakers', -16));
v.switched(); v.reading('desk'); out.push(v.toggle('desk', -30));
v.switched(); v.reading('speakers'); out.push(v.toggle('speakers', -60));
v.switched(); v.reading('desk'); out.push(v.toggle('desk', -60));
v.userSet('headphones'); out.push(v.toggle('headphones', -60));  // never muted here: the quiet default
""",
    )
    assert out == [-60, -60, -16, -30, -40]


@needs_node
def test_set_volume_names_the_output(tmp_path):
    out = run_node(
        tmp_path,
        """
globalThis.fetch = async (path, init) => {
    out.push([path, JSON.parse(init.body)]);
    return { ok: true, status: 200, json: async () => ({}) };
};
await api.setVolume(-20, 'desk');
await api.setVolume(-20, 'desk', -24, true);
""",
    )
    assert out == [
        ["/api/player/volume", {"value": -20, "expect_output": "desk"}],
        [
            "/api/player/volume",
            {"value": -20, "expect_output": "desk", "from_value": -24, "allow_large_step": True},
        ],
    ]


WRITER = """
const tick = (ms = 5) => new Promise(r => setTimeout(r, ms));
let answers = [], yes = true, level = -50;
const w = createVolumeWriter({
    delay: 0, settle: 0,
    send: (value, output, from, large) => new Promise((ok, no) => {
        out.push(['send', value, output, from, large]);
        answers.push({ ok, no: (code) => no(Object.assign(new Error(code), { code })) });
    }),
    reread: async () => ({ active_output: 'a', volume: level }),
    putBack: (now) => { out.push(['back', now.volume]); w.reading(now.active_output, now.volume); },
    ask: async (from, to) => { out.push(['ask', from, to]); return yes; },
    report: (e) => out.push(['report', e.code]),
});
"""


@needs_node
def test_raises_wait_for_the_answer_and_quieter_goes_at_once(tmp_path):
    out = run_node(
        tmp_path,
        WRITER
        + """
out.push(w.move(-20));                  // no reading yet: nothing is sent
w.reading('a', -30);
w.move(-28); await tick();
w.move(-26); await tick();              // waits
out.push(w.reading('a', -30));          // an old status does not move the slider back
answers[0].ok(); await tick();          // now -26 goes, from -28
w.move(-60); await tick();              // quieter than all: at once
answers[2].ok(); await tick();
answers[1].no('level_moved'); await tick();   // the older raise lost: nobody is bothered
""",
    )
    assert out == [
        False,
        ["send", -28, "a", -30, False],
        False,
        ["send", -26, "a", -28, False],
        ["send", -60, "a", -28, False],
    ]


@needs_node
def test_refused_levels_ask_or_go_back(tmp_path):
    out = run_node(
        tmp_path,
        WRITER
        + """
w.reading('a', -50);
w.move(-20); await tick(); answers[0].no('step_too_large'); await tick();
answers[1].ok(); await tick();
yes = false;
w.move(-5); await tick(); answers[2].no('step_too_large'); await tick();
w.move(-49); await tick(); answers[3].no('level_moved'); await tick();
""",
    )
    assert out == [
        ["send", -20, "a", -50, False],
        ["ask", -50, -20],
        ["send", -20, "a", -50, True],
        ["send", -5, "a", -20, False],
        ["ask", -20, -5],
        ["back", -50],
        ["send", -49, "a", -50, False],
        ["report", "level_moved"],
        ["back", -50],
    ]


@needs_node
def test_a_switch_of_output_drops_an_unsent_level(tmp_path):
    out = run_node(
        tmp_path,
        WRITER
        + "w.reading('a', -30); w.move(-28); w.reading('b', -40); await tick();"
        + "out.push(w.move(-41)); await tick();",
    )
    assert out == [True, ["send", -41, "b", -40, False]]


@needs_node
def test_a_held_host_is_taken_over_only_after_a_yes(tmp_path):
    out = run_node(
        tmp_path,
        """
let held = true, yes = false;
globalThis.fetch = async (path, init) => {
    out.push(path);
    if (path === '/api/host/session') held = false;
    const ok = !held;
    const body = ok ? {} : { detail: 'held', code: 'session_held' };
    return { ok, status: ok ? 200 : 409, json: async () => body };
};
api.setErrorHandler(() => out.push('shown'));
api.setTakeoverQuestion(async () => { out.push('ask'); return yes; });
await api.pause().catch(e => out.push(e.declined));
yes = true;
await api.pause();
""",
    )
    pause = "/api/player/pause"
    assert out == [pause, "ask", True, pause, "ask", "/api/host/session", pause]
