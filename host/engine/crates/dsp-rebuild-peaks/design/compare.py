# SPDX-License-Identifier: MIT
"""`rebuild-peaks` against `declip` on damaged music and on sounds nobody clipped.

usage: compare.py music KIND[,KIND..] DAMAGE[,DAMAGE..] [OVER,..] [SEED] [RATE] [SECONDS]
       compare.py tones DAMAGE [SEED]           1, 2, 3, 5 and 8 steady tones: the case for declip
       compare.py clean [SEED] [RATE]           nobody clipped these: how many samples were changed
prints for each: share of samples the damage changed, error on them (dB, relative to the true signal there) in the file, after `declip`, after
`rebuild-peaks`; the same three for the noise-to-mask ratio of score.py (dB, whole signal; above -10 worth hearing, 0 clearly audible) and for the
share of the time in which the level moves by over 1 dB somewhere along the ear (%). Last lines: means, and the file where rebuild-peaks does worst
against declip. 12 kinds with one damage at 1, 3 and 6 dB take about 2 minutes.
Programs: target/release/examples/{source_care,rebuild}, or the folder in EXAMPLES.
"""
import os
import subprocess
import sys
import tempfile

import numpy as np

import kinds as K
import score as S

BIN = os.environ.get("EXAMPLES", os.path.join(os.path.dirname(os.path.abspath(__file__)), *[".."] * 3, "target", "release", "examples"))
OLD = os.environ.get("SOURCE_CARE", os.path.join(BIN, "source_care"))


def through(which, y, fs):
    with tempfile.TemporaryDirectory(dir=os.environ.get("TMPDIR", "/tmp")) as d:
        np.asarray(y, "<f8").tofile(d + "/i")
        cmd = [OLD, "declip", str(fs), "1"] if which == "old" else [os.path.join(BIN, "rebuild"), str(fs)]
        r = subprocess.run([*cmd, d + "/i", d + "/o"], check=True, capture_output=True, text=True)
        return np.fromfile(d + "/o"), r.stdout.strip()


def row(name, t, y, fs, quiet=False):
    """Compares; returns the figures."""
    cut = np.abs(t - y) > 0.01 * np.max(np.abs(y))
    a, (b, said) = through("old", y, fs)[0], through("new", y, fs)
    e = [S.cut_error(v, t, cut) if cut.any() else 0 for v in (y, a, b)]
    m = [S.nmr(v, t, fs)[2] for v in (y, a, b)]
    h = [S.changed(v, t, fs)[0] for v in (y, a, b)]
    if not quiet:
        print(f"{name:26s} {100 * cut.mean():5.2f} %  {e[0]:6.1f} {e[1]:6.1f} {e[2]:6.1f}   {m[0]:6.1f} {m[1]:6.1f} {m[2]:6.1f}   {h[0]:5.1f} {h[1]:5.1f} {h[2]:5.1f}   cpu {float(said.split()[0]) / (len(y) / fs) * 100:4.0f} %  peak {np.max(np.abs(b)) / np.max(np.abs(y)):.2f}", flush=True)
    return e + m + h


if __name__ == "__main__":
    a = sys.argv[1:] + [""] * 7
    if a[0] == "clean":
        fs = int(a[2] or 44100)
        for name, y in K.clean(fs, 6.0) if not a[1] else ((f"{k}, seed {a[1]}", np.round(0.999 * K.make(k, int(a[1]), fs) * 32767) / 32768) for k in K.KINDS):
            z = [through(w, y, fs)[0] for w in ("old", "new")]
            c = [int(np.sum(v.view(np.int64) != np.asarray(y).view(np.int64))) for v in z]
            print(f"{name:36s} samples changed: declip {c[0]:7d} (peak x{np.max(np.abs(z[0])) / np.max(np.abs(y)):.2f})   rebuild-peaks {c[1]:7d} (peak x{np.max(np.abs(z[1])) / np.max(np.abs(y)):.2f})", flush=True)
        sys.exit()
    if a[0] == "tones":
        fs, rng = 44100, np.random.default_rng(int(a[2] or 1))
        for n in (1, 2, 3, 5, 8):
            x = sum(rng.uniform(0.4, 1) * np.sin(2 * np.pi * (f * np.arange(6 * fs) / fs + rng.uniform())) for f in np.exp(rng.uniform(np.log(80), np.log(3000), n)))
            for over in (1, 3, 6):
                t, y = K.damage(x, a[1], over, fs)
                row(f"{n} tones {a[1]} +{over}", t, y, fs)
        sys.exit()
    fs, sec = int(a[5] or 44100), float(a[6] or 6)
    print(f"{'':26s} damaged   error there: file declip   new   noise-to-mask: file declip new   time changed: file declip new")
    names, all_ = [], []
    for how in a[2].split(","):
        for k in (K.KINDS if a[1] == "all" else a[1].split(",")):
            for over in (a[3] or "1,3,6").split(","):
                t, y = K.damage(K.make(k, int(a[4] or 1), fs, sec), how, float(over), fs)
                names.append(f"{k} {how} +{over}")
                all_.append(row(names[-1], t, y, fs))
    z = np.array(all_)
    m = z.mean(0)
    print(f"{'mean':36s}" + "   ".join(" ".join(f"{v:6.1f}" for v in m[i:i + 3]) for i in (0, 3, 6)))
    for what, i in (("error", 0), ("noise-to-mask", 3)):
        d = z[:, i + 2] - z[:, i + 1]
        print(f"worst against declip, {what}: {names[int(np.argmax(d))]}, {d.max():+.1f} dB; worse by over 0.5 dB in {int(np.sum(d > 0.5))} of {len(d)}")
