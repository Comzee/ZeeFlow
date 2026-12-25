# SPDX-License-Identifier: MIT
"""core/dsp-panel.js: only what the user changed is sent, a refused option cannot be picked and says
why, and a cost nobody measured is not shown as a number. Runs under node, skipped without it."""

import json
import re
import shutil
import subprocess
from pathlib import Path

import pytest

CORE = Path(__file__).resolve().parent.parent / "src" / "zeeflow_player" / "static" / "core"

pytestmark = pytest.mark.skipif(shutil.which("node") is None, reason="needs node")


def option(name: str, **more) -> dict:
    base = {"id": name, "name": name.title(), "summary": "s", "cost": "low", "cpu_share": None}
    return {**base, "recommended": False, "refused": None, **more}


KIND = {
    "kind": "shaper",
    "chosen": "flat",
    "options": [option("flat"), option("<b>", refused="needs 352.8 kHz")],
}


def run_node(tmp_path, body: str):
    script = tmp_path / "run.mjs"
    script.write_text(
        f"import * as d from {json.dumps((CORE / 'dsp-panel.js').as_uri())};\n"
        f"const k = {json.dumps(KIND)};\nconsole.log(JSON.stringify({body}));\n"
    )
    res = subprocess.run(["node", str(script)], capture_output=True, text=True, check=True)
    return json.loads(res.stdout)


def test_only_changed_kinds_are_sent(tmp_path):
    assert run_node(
        tmp_path,
        "[d.changes([k], {}), d.changes([k], {shaper: 'flat'}), d.changes([k], {shaper: 'x'})]",
    ) == [{}, {}, {"shaper": "x"}]


def test_loudness_is_heard_at_once_and_the_rest_from_the_next_track(tmp_path):
    cases = [  # changes, something plays, the target can be reached
        ({"loudness": "here"}, True, True, "now"),
        ({"shaper": "x"}, True, True, "next"),
        ({"shaper": "x", "loudness": "here"}, True, True, "both"),
        ({"loudness": "here"}, True, False, "next"),
        ({"shaper": "x"}, False, True, "now"),
        ({}, True, True, "next"),
    ]
    heard = run_node(tmp_path, f"{json.dumps(cases)}.map(c => d.heard(c[0], c[1], c[2]))")
    assert heard == [c[3] for c in cases]


def test_cost_says_where_the_figure_is_from(tmp_path):
    cases = [(None, None), (0.004, "author"), (0.4, "author"), (0.4, "host")]
    options = [{"cost": "low", "cpu_share": c, "cpu_share_from": w} for c, w in cases]
    assert run_node(tmp_path, f"{json.dumps(options)}.map(d.costText)") == [
        "Low cost, processor use not measured",
        "Low cost, under 1 % of one core*",
        "Low cost, about 40 % of one core*",
        "Low cost, 40 % of one core",
    ]


def test_rates_are_short_and_silent_when_unknown(tmp_path):
    rates = [[], [768000], [705600, 768000], [44100, 48000, 88200, 768000], [768000, 1536000]]
    assert run_node(tmp_path, f"{json.dumps(rates)}.map(d.ratesText)") == [
        "",
        "Sends 768 kHz",
        "Sends 705.6 or 768 kHz",
        "Sends 44.1 to 768 kHz",
        "Sends 768 kHz or 1.536 MHz",
    ]


def test_a_refused_option_is_disabled_with_its_reason(tmp_path):
    html = run_node(tmp_path, "d.kindHtml(k, 'flat', false)")
    assert html.count(" disabled") == 1
    assert "Not possible here: needs 352.8 kHz" in html
    assert "<b>" not in html


def test_a_heading_wherever_the_group_changes(tmp_path):
    options = [option("a", group="Long"), option("b", group="Long"), option("c", group="Gentle")]
    kind = {"kind": "filter_1x", "chosen": "a", "options": options}
    html = run_node(tmp_path, f"d.kindHtml({json.dumps(kind)}, 'a', false)")
    assert html.count("<h3>") == 2
    assert html.index("<h3>Long") < html.index('value="b"') < html.index("<h3>Gentle")
    assert "<h3>" not in run_node(tmp_path, "d.kindHtml(k, 'flat', false)")  # a host without groups


def test_a_long_list_folds_its_groups_and_opens_the_chosen_one(tmp_path):
    options = [option(f"{g}{i}", group=g) for g in ("Long", "Gentle", "Other") for i in range(6)]
    kind = {"kind": "filter_1x", "chosen": "Gentle2", "options": options}
    html = run_node(tmp_path, f"d.kindHtml({json.dumps(kind)}, 'Gentle2', false)")
    assert html.count('class="dsp-group"') == 3
    assert 'data-group="Gentle" open' in html
    assert html.count(" open>") == 1
    for o in options:
        del o["group"]
    assert "dsp-group" not in run_node(tmp_path, f"d.kindHtml({json.dumps(kind)}, 'x', false)")


def test_shaper_and_modulator_follow_the_format(tmp_path):
    rates = {"pcm": [705600, 1536000], "one-bit": [2822400, 3072000], "unknown": []}
    options = [option(name, rates_hz=r) for name, r in rates.items()]
    f = json.dumps({"kind": "format", "chosen": "pcm", "options": options})
    picks = "[{}, {format: 'one-bit'}, {format: 'unknown'}]"
    body = f"[d.idleKind([k], {{}}), ...{picks}.map(p => d.idleKind([{f}], p))]"
    assert run_node(tmp_path, body) == [None, "modulator", "shaper", "modulator"]


def test_nothing_is_idle_when_the_music_decides(tmp_path):
    options = [option("follow", rates_hz=[705600, 768000]), option("dsd256", rates_hz=[11289600])]
    f = json.dumps({"kind": "format", "chosen": "follow", "options": options})
    body = f"[{{}}, {{format: 'dsd256'}}].map(p => d.idleKind([{f}], p))"
    assert run_node(tmp_path, body) == [None, "shaper"]


def test_every_kind_of_the_control_api_has_a_heading(tmp_path):
    spec = (CORE.parents[4] / "control-api.openapi.yaml").read_text(encoding="utf-8")
    enum = re.search(r"DspKind:\n\s+enum: \[(.+)\]", spec)
    assert enum
    kinds = enum[1].split(", ")
    assert "rate" in kinds
    for kind in kinds:
        data = {"kind": kind, "chosen": "a", "options": [option("a")]}
        html = run_node(tmp_path, f"d.kindHtml({json.dumps(data)}, 'a', false)")
        title = re.search(r'<span class="dsp-kind">([^<]*)<', html)
        assert title
        assert title[1] != kind
