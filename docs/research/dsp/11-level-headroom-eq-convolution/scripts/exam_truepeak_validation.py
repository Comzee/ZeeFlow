#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Independent check of library_truepeak_scan.py on signals whose true peak is known without any interpolation.
 A  aligned cosines: x(t) = w(t) * sum a_k cos(2 pi f_k (t - t0)), a_k > 0, w a slow raised cosine with w(t0) = 1.
    |x| <= sum a_k everywhere and x(t0) = sum a_k, so the true peak is sum a_k = 1 exactly, wherever t0 falls between
    samples. Random sets of 1-40 partials up to f_max, t0 random, and t0 forced onto block and chunk edges.
 B  the classic tones fs/4, fs/6, fs/8 at their worst phase (sample peak 0 dBFS): +3.0103, +1.2494, +0.6877 dB.
 C  the matched +-1 sequence x[n] = sign sinc(n - 1/2) for -M < n <= M, zero elsewhere: ideal (sinc-series) value at
    t = 1/2 is (2/pi) sum 1/(k + 1/2) exactly, the largest any +-1 sequence of that length can give there.
 D  the linear program's extremal signal for 20 kHz at 44.1k (isp_optimal_bound_lp.py): +7.866 dB.
Bound: with an ideal interpolator a grid of L points per sample reads at worst cos(pi beta / (2 L)) of the peak
(theory doc 2.1). L = 8: -0.169 dB at beta = 1 before the parabola. Also prints the BS.1770 4x reading on the same signals.
Usage: exam_truepeak_validation.py"""
import os, sys
import numpy as np
sys.dont_write_bytecode = True
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from library_truepeak_scan import Track, B, L  # noqa: E402
from isp_optimal_bound_lp import lp_peak  # noqa: E402

FS = 44100
db = lambda v: 20 * np.log10(v)


def scan(x, chunk=1 << 20):
    t = Track(FS, 1); x = x[None, :]
    for i in range(0, x.shape[1], chunk):
        t.block(x[:, i:i + chunk])
    t.block(np.zeros((1, 0)), final=True)
    return db(t.tpg), db(t.tpi), db(t.tp4), db(t.sp)


def aligned(rng, n, t0, fmax, K, half=0.25):
    f = rng.uniform(100, fmax, K); a = rng.uniform(0.05, 1, K); a /= a.sum()
    i = np.arange(n); tau = (i - t0) / FS
    w = np.where(np.abs(tau) < half, np.cos(np.pi * tau / (2 * half)) ** 2, 0.0)
    x = np.zeros(n)
    s = np.abs(tau) < half
    for fk, ak in zip(f, a):
        x[s] += ak * np.cos(2 * np.pi * fk * tau[s])
    return x * w


if __name__ == "__main__":
    rng = np.random.default_rng(1234)
    print(f"grid-only worst case, 20log10 cos(pi beta/(2L)), L={L}: beta=1 {db(np.cos(np.pi/16)):+.4f} dB, "
          f"beta=0.907 {db(np.cos(np.pi*0.907/16)):+.4f} dB")
    print("A. aligned cosines, true peak exactly 0 dBFS: scanner error (dB)")
    n = (1 << 20) + 200000
    for fmax in (5000.0, 16000.0, 20000.0, 21900.0):
        g = []; r = []; m = []; s = []
        for j in range(60):
            if j < 40:
                t0 = rng.uniform(30000, n - 30000)
            else:  # on and just around the 65,536-sample core edges and the 2^20 chunk edge
                edge = [B, 5 * B, 15 * B, 1 << 20][j % 4]
                t0 = edge + rng.uniform(-3, 3)
            K = int(rng.integers(1, 41)) if j % 3 else 1
            a, b, c, d = scan(aligned(rng, n, t0, fmax, K))
            g.append(a); r.append(b); m.append(c); s.append(d)
        g, r, m, s = map(np.array, (g, r, m, s))
        print(f"  f_max {fmax:7.0f} Hz, 60 signals: 8x grid min {g.min():+.4f} max {g.max():+.4f} | refined min {r.min():+.4f} "
              f"max {r.max():+.4f} median {np.median(r):+.4f} | BS.1770 4x min {m.min():+.3f} max {m.max():+.3f} | "
              f"sample peak min {s.min():+.2f}", flush=True)
    print("B. classic tones, sample peak 0 dBFS (10 s, 50 ms raised-cosine fades)")
    for q, th in ((4, 3.0103), (6, 1.2494), (8, 0.6877)):
        i = np.arange(441000); x = np.sin(2 * np.pi * (i + 0.5) / q) if q == 4 else np.cos(2 * np.pi * (i + 0.5) / q)
        x /= np.abs(x).max(); k = 2205; w = np.sin(np.pi * (np.arange(k) + 0.5) / (2 * k)) ** 2
        x[:k] *= w; x[-k:] *= w[::-1]
        a, b, c, _ = scan(x)
        print(f"  fs/{q}: exact {th:+.4f}; grid {a:+.4f}, refined {b:+.4f}; BS.1770 4x {c:+.3f}")
    print("C. matched +-1 sequence of 2M samples in silence, exact value of the sinc series at the half sample")
    for M in (4, 32, 256, 2048):
        ex = 2 / np.pi * np.sum(1 / (np.arange(M) + 0.5))
        for pos, name in ((300000, "inside a block"), (B, "on a block edge"), (1 << 20, "on a chunk edge")):
            x = np.zeros((1 << 20) + 100000); nn = np.arange(-M + 1, M + 1)
            x[pos + nn] = np.sign(np.sinc(nn - 0.5))
            a, b, c, _ = scan(x)
            print(f"  M={M:4d} {name:16s}: exact {db(ex):+.4f}; grid {a-db(ex):+.4f}, refined {b-db(ex):+.4f}; "
                  f"BS.1770 4x {c-db(ex):+.2f} (errors, dB)")
    v, c = lp_peak(441, 200, 0.5); k = np.arange(1, 201); i = np.arange(441)
    f = c[0] + np.cos(2 * np.pi * np.outer(i, k) / 441) @ c[1:201] + np.sin(2 * np.pi * np.outer(i, k) / 441) @ c[201:]
    x = np.tile(f, 400); n0 = 441 * 200; tt = (np.arange(len(x)) - n0 - 0.5) / FS
    x = x * np.where(np.abs(tt) < 1.9, np.cos(np.pi * tt / 3.8) ** 2, 0)
    a, b, c4, s = scan(x)
    print(f"D. LP extremal signal (sample peak {s:+.3f}): exact {db(v):+.4f}; grid {a:+.4f}, refined {b:+.4f}; BS.1770 4x {c4:+.3f}")
