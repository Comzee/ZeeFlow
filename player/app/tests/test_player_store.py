# SPDX-License-Identifier: MIT
"""core/player-store.js: the event stream comes back after an error answer, and the play button after
a refused press. Runs under node, skipped without it."""

import json
import shutil
import subprocess
from pathlib import Path

import pytest

CORE = Path(__file__).resolve().parent.parent / "src" / "zeeflow_player" / "static" / "core"

pytestmark = pytest.mark.skipif(shutil.which("node") is None, reason="needs node")

SCRIPT = """
const timers = new Map(); let ids = 0;
globalThis.setTimeout = (fn, ms) => { timers.set(++ids, { fn, ms }); return ids; };
globalThis.clearTimeout = (id) => { timers.delete(id); };
const elapse = (ms) => { for (const [id, t] of [...timers]) if (t.ms === ms) { timers.delete(id); t.fn(); } };
const streams = [];
globalThis.EventSource = class {
    static CLOSED = 2;
    constructor() { this.readyState = 0; streams.push(this); }
    close() { this.readyState = 2; }
    refused() { this.readyState = 2; this.onerror(); }
};
let onVisibility;
globalThis.document = { hidden: false, addEventListener: (_, fn) => { onVisibility = fn; } };
const visible = (yes) => { document.hidden = !yes; onVisibility(); };
let answer = { ok: true, status: 200, json: async () => ({}) };
globalThis.fetch = async () => answer;
const refuse = () => { answer = { ok: false, status: 503, json: async () => ({ detail: 'no' }) }; };
const { store } = await import(%s);
const out = [];
const pushed = (state) => store._applyStatus({ state, queue_version: store.queueVersion });
"""


def run_node(tmp_path, body: str):
    script = tmp_path / "t.mjs"
    module = json.dumps((CORE / "player-store.js").as_uri())
    script.write_text(SCRIPT % module + body + "\nconsole.log(JSON.stringify(out));\n")
    res = subprocess.run(["node", str(script)], capture_output=True, text=True, check=True)
    return json.loads(res.stdout)


def test_a_refused_event_stream_is_opened_again(tmp_path):
    body = "store.start(); streams[0].refused(); out.push(streams.length); elapse(5000); out.push(streams.length);"
    assert run_node(tmp_path, body) == [1, 2]


def test_a_lost_connection_is_left_to_the_browser(tmp_path):
    body = "store.start(); streams[0].onerror(); elapse(5000); out.push(streams.length);"
    assert run_node(tmp_path, body) == [1]


def test_a_stream_refused_after_the_page_was_hidden_is_opened_again_too(tmp_path):
    body = (
        "store.start(); streams[0].refused(); visible(false); visible(true);"
        "streams[1].refused(); elapse(5000); out.push(streams.length);"
    )
    assert run_node(tmp_path, body) == [3]


@pytest.mark.parametrize("before", ["1", "2"])
def test_a_refused_press_puts_the_button_back(tmp_path, before):
    body = f"pushed('{before}'); refuse(); store.on('status', (s) => out.push(s.state)); await store.togglePlay();"
    assert run_node(tmp_path, body) == ["1" if before == "2" else "2", before]


def test_a_taken_press_and_a_newer_status_stay(tmp_path):
    body = (
        "pushed('1'); await store.togglePlay(); out.push(store.status.state); refuse();"
        "for (const newer of ['0', '1']) {"
        "  pushed('2'); const press = store.togglePlay(); pushed(newer); await press; out.push(store.status.state);"
        "}"
    )
    assert run_node(tmp_path, body) == ["2", "0", "1"]


def test_two_quick_refused_presses_put_the_button_back(tmp_path):
    body = (
        "pushed('1'); refuse(); await Promise.all([store.togglePlay(), store.togglePlay()]);"
        "out.push(store.status.state);"
    )
    assert run_node(tmp_path, body) == ["1"]
