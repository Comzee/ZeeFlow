# SPDX-License-Identifier: MIT
"""core/progress.js: the bar does not jump to the start when a status does not know the position.
Runs under node, skipped without it."""

import json
import shutil
import subprocess
from pathlib import Path

import pytest

CORE = Path(__file__).resolve().parent.parent / "src" / "zeeflow_player" / "static" / "core"


@pytest.mark.skipif(shutil.which("node") is None, reason="needs node")
def test_the_bar_stays_while_the_position_is_not_known(tmp_path):
    a, b = {"entry_id": 1, "duration": 180}, {"entry_id": 2, "duration": 60}
    steps = [
        ("2", a, 40.0, 181, [40.0, 181]),
        ("2", a, 0.0, 0, [40.0, 181]),  # loaded again: not known
        ("2", a, None, None, [40.0, 181]),
        ("2", a, 41.0, 181, [41.0, 181]),
        ("2", a, 0.0, 181, [0.0, 181]),  # a seek to the start is known
        ("2", b, 0.0, 0, [0, 60]),  # the next track, its length from the library
        ("2", b, 3.0, 0, [3.0, 60]),
        ("0", b, 0.0, 0, [0, 0]),
    ]
    statuses = [
        {"state": s, "current_track": t, "position": p, "length": n} for s, t, p, n, _ in steps
    ]
    script = tmp_path / "run.mjs"
    script.write_text(
        f"import {{ createProgress }} from {json.dumps((CORE / 'progress.js').as_uri())};\n"
        f"const p = createProgress();\nconsole.log(JSON.stringify({json.dumps(statuses)}"
        ".map(s => { const r = p(s); return [r.position, r.length]; })));\n"
    )
    res = subprocess.run(["node", str(script)], capture_output=True, text=True, check=True)
    assert json.loads(res.stdout) == [want for *_, want in steps]
