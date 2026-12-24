# SPDX-License-Identifier: MIT
"""Fits the chooser's constants (src/cost.rs) to timings from

    cargo run --release -p dsp-convolver --example bench -- fit >> design/cost_timings.txt      (three passes)

and reports what choosing by the fitted model costs against always knowing the best."""
import collections
import sys
import numpy as np
from scipy.optimize import nnls

rows = []
for line in open(sys.argv[1]):
    f = line.split()
    rows.append((int(f[0]), int(f[1]), int(f[2]), f[3], int(f[4]), int(f[5]), int(f[6]), float(f[7])))
fastest = {}
for r in rows:                                               # several passes: keep the calmest
    fastest[r[:-1]] = min(r[-1], fastest.get(r[:-1], 1e99))
rows = sorted(k + (v,) for k, v in fastest.items())
NAMES = ["ROW", "MAC_NEAR", "MAC_FAR-NEAR", "TILE_NEAR", "TILE_FAR-NEAR", "FFT", "FFT_FAR", "BIN", "BIN_FAR-BIN", "COPY"]


def features(r, near):
    up, down, taps, kind, hop, span, parts, _ = r
    far = lambda b: max(0.0, 1 - near / b)
    w = -(-taps // up)
    f = np.zeros(len(NAMES))
    if kind == "fft":
        f[5], f[6] = hop * np.log2(hop), hop * np.log2(hop) * far(24 * hop)
    elif kind == "rows":
        f[0], f[1], f[2] = 1, w, w * far(8 * taps)
    elif kind == "tiles":
        f[3], f[4] = w, w * far(8 * taps)
    else:
        fi = hop + span
        fo = fi // down * up
        out = hop // down * up
        bins = fo // 2 * down * parts
        fft = lambda n: n * np.log2(n)
        f[5] = (fft(fi) + fft(fo)) / out
        f[6] = (fft(fi) * far(24 * fi) + fft(fo) * far(24 * fo)) / out
        f[7], f[8] = bins / out, bins * far(16 * bins) / out
        f[9] = (fi + fo) / out
    return f


best = None
t = np.array([r[-1] for r in rows])
bare = np.array([r[3] == "fft" for r in rows])
for near in np.geomspace(6e4, 8e6, 40):
    A = np.array([features(r, near) for r in rows])
    # least squares of the relative error: the transforms from their own timings, then the rest
    x = np.zeros(len(NAMES))
    x[5:7], _ = nnls(A[bare][:, 5:7] / t[bare, None], np.ones(bare.sum()))
    rest = [0, 1, 2, 3, 4, 7, 8, 9]
    x[rest], _ = nnls(A[~bare][:, rest] / t[~bare, None], 1 - A[~bare][:, 5:7] @ x[5:7] / t[~bare])
    err = np.log2(np.maximum(A @ x, 1e-9) / t)
    score = np.sqrt(np.mean(err ** 2))
    if best is None or score < best[0]:
        best = (score, near, x, A @ x)
score, near, x, guess = best
print(f"{len(rows)} timings; rms error of the model: a factor of {2 ** score:.2f}; NEAR = {near:.3g} bytes")
for n, v in zip(NAMES, x):
    print(f"  {n:14s} {v:.4f} ns")

groups = collections.defaultdict(list)
for r, g in zip(rows, guess):
    if r[3] != "fft":
        groups[r[:3]].append((r[-1], g, r[3:7]))
loss = []
for key, g in groups.items():
    close = 1.1 * min(q[1] for q in g)                        # the rule of `choose`: near-ties go to the shortest block
    fastest, chosen = min(g)[0], min((q for q in g if q[1] <= close), key=lambda q: (q[2][1], q[1]))
    loss.append(chosen[0] / fastest)
    if loss[-1] > 1.15:
        print(f"  {key}: chose {chosen[2]} at {chosen[0]:.1f} ns, best was {min(g)[2]} at {fastest:.1f} ns")
print(f"{len(groups)} filters: the model's choice takes {np.mean(loss):.3f} times the best time on average, {max(loss):.2f} at worst")
