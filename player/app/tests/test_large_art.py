# SPDX-License-Identifier: MIT
"""The large album art never shows another album's cover: core/large-art.js, and the phone's viewer
(mobile/gestures.js) on a page of stand-ins. Runs under node, skipped without it."""

import json
import shutil
import subprocess
from pathlib import Path

import pytest

STATIC = Path(__file__).resolve().parent.parent / "src" / "zeeflow_player" / "static"

needs_node = pytest.mark.skipif(shutil.which("node") is None, reason="needs node")


def run_node(tmp_path, module: str, body: str):
    script = tmp_path / "run.mjs"
    script.write_text(
        f"import * as m from {json.dumps((STATIC / module).as_uri())};\n"
        f"import {{ PH }} from {json.dumps((STATIC / 'core/format.js').as_uri())};\n"
        "const out = [], loads = {};\n"
        "const settle = () => new Promise((done) => setTimeout(done));\n"
        "const load = (url) => new Promise((ok, no) => { loads[url] = { ok, no }; });\n"
        "const name = (src) => src === PH ? 'blank' : src;\n"
        f"{body}\nconsole.log(JSON.stringify(out));\n"
    )
    res = subprocess.run(["node", str(script)], capture_output=True, text=True, check=True)
    return json.loads(res.stdout)


@needs_node
@pytest.mark.parametrize(
    ("steps", "want"),
    [
        ("art.open('A', 'a'); loads.A.ok();", ["a", "A"]),
        ("art.open('A', ''); loads.A.no(new Error());", ["blank"]),
        ("art.open('A', 'A');", ["A"]),
        # A arrives late, after B was opened, or after the close
        ("art.open('A', 'a'); art.open('B', 'b'); loads.B.ok(); loads.A.ok();", ["a", "b", "B"]),
        ("art.open('A', 'a'); art.close(); loads.A.ok();", ["a", "blank"]),
    ],
)
def test_the_large_cover_shows_once_it_is_there(tmp_path, steps, want):
    body = f"const art = m.createLargeArt((src) => out.push(name(src)), load);\n{steps}\nawait settle();"
    assert run_node(tmp_path, "core/large-art.js", body) == want


@needs_node
def test_the_phones_viewer_drops_the_old_cover_when_the_album_changes(tmp_path):
    out = run_node(
        tmp_path,
        "mobile/gestures.js",
        """
globalThis.Image = class { decode() { return load(this.src); } };
const element = () => ({
    style: { setProperty() {}, removeProperty() {} }, dataset: {}, hidden: true,
    classList: { add() {}, remove() {}, contains: () => false }, addEventListener() {},
});
const img = element();
const viewer = m.initArtViewer({ viewer: element(), stage: element(), img });
const see = async () => { await settle(); out.push(name(img.src)); };
viewer.open('A'); loads.A?.ok(); await see();
viewer.sync('A'); await see();
viewer.sync('B'); await see();
loads.B?.ok(); await see();
""",
    )
    assert out == ["A", "A", "blank", "B"]
