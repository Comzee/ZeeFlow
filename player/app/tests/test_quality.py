# SPDX-License-Identifier: MIT
"""core/quality.js: a read that began before a toggle never shows the choice before it. Runs under
node, skipped without it."""

import json
import shutil
import subprocess
from pathlib import Path

import pytest

CORE = Path(__file__).resolve().parent.parent / "src" / "zeeflow_player" / "static" / "core"

SETUP = """
const shown = [], reads = [], writes = [];
const later = (list, extra) => new Promise((ok, no) => list.push({ ok: (q) => ok({ quality: q }), no, ...extra }));
const quality = createQuality({
    get: () => later(reads), set: (asked) => later(writes, { asked }), show: (q) => shown.push(q),
});
const settle = () => new Promise((done) => setTimeout(done));
"""


@pytest.mark.skipif(shutil.which("node") is None, reason="needs node")
@pytest.mark.parametrize(
    ("steps", "want"),
    [
        # the toggle is answered before the read that began earlier, or after it
        ("writes[0].ok('hi_res'); await settle(); reads[0].ok('lossless');", ["hi_res"]),
        ("reads[0].ok('lossless'); await settle(); writes[0].ok('hi_res');", ["hi_res"]),
        # a refused toggle: read again
        (
            "writes[0].no(new Error()); await settle(); reads[0].ok('hi_res'); reads[1].ok('lossless');",
            ["lossless"],
        ),
    ],
)
def test_an_older_read_does_not_undo_a_toggle(tmp_path, steps, want):
    script = tmp_path / "run.mjs"
    script.write_text(
        f"import {{ createQuality }} from {json.dumps((CORE / 'quality.js').as_uri())};\n{SETUP}"
        f"quality.load(); quality.toggle();\n{steps}\nawait settle();\n"
        "console.log(JSON.stringify(shown));\n"
    )
    res = subprocess.run(["node", str(script)], capture_output=True, text=True, check=True)
    assert json.loads(res.stdout) == want
