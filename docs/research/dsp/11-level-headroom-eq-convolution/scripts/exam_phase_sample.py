#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Second look at phase_peak_growth.py: a different, random sample of tracks, folder-clustered intervals, and more crossovers. Same excerpt and peak method (loudest 12 s, 8x periodic interpolation of the
whole excerpt in one block, so the library scan's chunk-edge fault cannot occur here; the scan file only supplies the list).
  set A (many tracks): minimum-phase 20.0 -> 22.05 kHz low-pass; LR4 crossover at 80 Hz, summed
  set B (fewer): LR4 sums at 40, 120, 300, 2000 Hz; LR8
         sum at 80 Hz; the larger of the two separate bands of the 80 Hz LR4 (what separate DAC channels carry)
Growth = peak after - ideal peak before, dB, worst channel. Usage: exam_phase_sample.py <scan.tsv> <A|B> <n> <budget_s>"""
import os, sys, time
import numpy as np
sys.dont_write_bytecode = True
HERE = os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0, HERE)
from phase_peak_growth import FS, L, N, f, db, kaiser_fir, zero_and_min, excerpt  # noqa: E402

K2 = int(24000 / FS * N)  # bins kept, images included


def peak(X, H):
    """X: spectrum 0..FS/2 of the excerpt; H: response on bins 0..N/2 (no images) or 0..K2 (with images)."""
    Y = np.zeros(N * L // 2 + 1, dtype=complex)
    if len(H) <= N // 2 + 1:
        Y[: len(H)] = X[: len(H)] * H; Y[N // 2] *= 0.5
    else:
        Y[: N // 2 + 1] = X * H[: N // 2 + 1]
        k = np.arange(N // 2 + 1, len(H)); Y[k] = np.conj(X[N - k]) * H[k]
    return float(np.max(np.abs(np.fft.irfft(Y, N * L)))) * L


def lr(order, fc, part="sum"):
    s = 1j * f / fc; m = order // 2
    p = [np.exp(1j * np.pi * (2 * k + m - 1) / (2 * m)) for k in range(1, m + 1)]  # Butterworth poles of order m
    D = np.prod([s - q for q in p], axis=0) ** 2
    lo, hi = 1 / D, s ** order / D
    return lo if part == "lo" else hi if part == "hi" else lo + hi


if __name__ == "__main__":
    rows = []
    with open(sys.argv[1]) as fh:
        next(fh)
        for l in fh:
            v = l.rstrip("\n").split("\t")
            if v[1] == "44100" and v[2] == "16" and v[3] == "2" and v[10] not in ("nan", "skip") and float(v[4]) < 900:
                rows.append(v[0])
    rng = np.random.default_rng(77); rng.shuffle(rows)
    n, budget = int(sys.argv[3]), float(sys.argv[4])
    if sys.argv[2] == "A":
        m, p = zero_and_min(kaiser_fir(20000., 22050., 0.1102 * 171.3, 172.05 / 14.36))
        H = {"min phase 20.0-22.05k": m * np.exp(1j * p), "LR4 80 Hz, summed": lr(4, 80)}
    else:
        H = {"LR4 40 Hz, summed": lr(4, 40),
             "LR4 120 Hz, summed": lr(4, 120), "LR4 300 Hz, summed": lr(4, 300), "LR4 2 kHz, summed": lr(4, 2000),
             "LR8 80 Hz, summed": lr(8, 80), "LR4 80 Hz, larger band": (lr(4, 80, "lo"), lr(4, 80, "hi"))}
        for k in ("LR4 40 Hz, summed", "LR8 80 Hz, summed"):
            print(f"check {k}: max ||H|-1| = {np.max(np.abs(np.abs(H[k]) - 1)):.1e}")
    one = np.ones(N // 2 + 1); t0 = time.time(); G = {k: [] for k in H}; alb = []; ref = []
    for path in rows[:n]:
        if time.time() - t0 > budget:
            break
        x = excerpt(path)
        if x is None or np.max(np.abs(x)) < 0.25:
            continue
        r = 0.0; m = dict.fromkeys(H, 0.0)
        for c in range(2):
            z = np.zeros(N); z[N // 4: N // 4 + x.shape[1]] = x[c]; X = np.fft.rfft(z); r = max(r, peak(X, one))
            for k, h in H.items():
                for hh in (h if isinstance(h, tuple) else (h,)):
                    m[k] = max(m[k], peak(X, hh))
        alb.append(os.path.dirname(path)); ref.append(db(r))
        for k in H:
            G[k].append(db(m[k] / r))
    alb = np.array(alb); u, inv = np.unique(alb, return_inverse=True); idx = [np.flatnonzero(inv == i) for i in range(len(u))]
    rng = np.random.default_rng(5); bs = [np.concatenate([idx[i] for i in rng.integers(0, len(u), len(u))]) for _ in range(2000)]
    print(f"{len(ref)} random 44.1k/16 tracks from {len(u)} folders, {time.time()-t0:.0f} s; excerpt true peak median {np.median(ref):+.2f}, max {max(ref):+.2f} dBFS")
    for k, v in G.items():
        v = np.array(v); q = [50, 90, 99]; a = np.percentile(v, q)
        ci = np.percentile([np.percentile(v[b], q) for b in bs], [2.5, 97.5], axis=0)
        print(f"  {k:24s} " + "  ".join(f"p{q[i]} {a[i]:+.2f} [{ci[0][i]:+.2f}, {ci[1][i]:+.2f}]" for i in range(3)) +
              f"  min {v.min():+.2f} max {v.max():+.2f}; over +1 dB {100*np.mean(v>1):.0f} %, over +2 dB {100*np.mean(v>2):.1f} %, |.| > 0.1 dB {100*np.mean(np.abs(v)>0.1):.0f} %")
