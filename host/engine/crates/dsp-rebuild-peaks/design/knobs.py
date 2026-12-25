# SPDX-License-Identifier: MIT
"""One setting of the solver at a time: knobs.py [SEED] [OVER]. Hard-clipped music, the second and a half where most is cut, cut samples known; error on
them in dB, and processor time as a share of a core. The first row is what is used (the fine model alone). About 4 minutes.
Programs: target/release/examples/study, or the folder in EXAMPLES."""
import os
import subprocess
import sys
import tempfile

import numpy as np

import kinds as K
import score as S
from compare import BIN

KINDS = ["chords", "piano", "jazz", "rock", "drums", "electronic", "speech", "bass"]
TRIED = ["", "mean=0", "frame=1024 hop=256", "frame=2048 hop=512", "frame=8192 hop=2048", "hop=2048", "hop=512", "rounds=1", "rounds=3", "rounds=6", "shrink=1", "shrink=0.5",
         "init=0", "init=0.35", "init=1", "rise=1.5", "rise=3", "env=0", "env=0.5", "env=0.95", "smooth=0", "smooth=3", "work=1e6", "work=2e6", "work=8e6", "sweeps=3"]

if __name__ == "__main__":
    seed, over = int((sys.argv + ["", ""])[1] or 3), float((sys.argv + ["", "", ""])[2] or 6)
    pieces = []
    for kind in KINDS:
        t, y = K.damage(K.make(kind, seed), "hard+16", over)
        cut = np.abs(t) >= 0.97
        at = int(np.argmax(np.convolve(cut, np.ones(66150), "valid")))
        pieces.append([v[at:at + 66150] for v in (t, y, cut)])
    print(f"{'':22s}" + " ".join(f"{k:>10s}" for k in KINDS) + "       mean   core")
    print(f"{'the file':22s}" + " ".join(f"{S.cut_error(y, t, c):10.1f}" for t, y, c in pieces))
    with tempfile.TemporaryDirectory(dir=os.environ.get("TMPDIR", "/tmp")) as d:
        for knobs in TRIED:
            e, cpu = [], 0.0
            for t, y, c in pieces:
                y.astype("<f8").tofile(d + "/y")
                c.astype("<f8").tofile(d + "/m")
                r = subprocess.run([os.path.join(BIN, "study"), d + "/y", d + "/m", d + "/z", "init=0.7", *knobs.split()], check=True, capture_output=True, text=True)
                cpu += float(r.stderr.split()[-1]) / 1.5 / len(pieces)
                e.append(S.cut_error(np.fromfile(d + "/z"), t, c))
            print(f"{knobs or 'as it is':22s}" + " ".join(f"{v:10.1f}" for v in e) + f"   {np.mean(e):8.1f}  {100 * cpu:4.0f} %", flush=True)
