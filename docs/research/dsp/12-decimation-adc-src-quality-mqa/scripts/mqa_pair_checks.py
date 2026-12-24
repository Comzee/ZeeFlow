#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Checks of mqa_pair_measure.py on more files: is the folded part real, is it repeatable, does it follow the render-filter index?
Usage: python3 mqa_pair_checks.py DIR MASTER.s32 FILE.s32 [R]     (raw 32-bit stereo; R = master rate / 44.1 kHz, default 8)
Model per frequency bin, as in mqa_pair_measure.py: Y(f) = H0 X(f) + H1 conj X(fs-f) + H2 X(fs+f) + H3 conj X(2fs-f) + noise.
Checks, each at 5 to 21.5 kHz:
  A  |H1/H0| from all frames, from the first and from the second half of the frames (never sharing data);
  B  null: the same fit with the folded regressors taken from frames 200 further on (same spectra, wrong music): what the method reports when
     nothing is folded;
  C  prediction: H fitted on the first half predicts the second half; the drop in error when the folded term is added, and the share of the
     file's power at f that the master explains at all (its complement is dither, buried data and anything not linear);
  D  phase of H1/H0 (0 or 180 degrees = symmetric kernel about the output sampling instant).
For R = 1 (a file made from a 44.1 kHz master) only H0, its phase and the residual exist.
Computed here."""
import sys
import numpy as np

D = sys.argv[1].rstrip("/") + "/"
R = int(sys.argv[4]) if len(sys.argv) > 4 else 8
N = 1024; fs = 44100.0; H = N // 2
K = 4 if R >= 4 else (2 if R == 2 else 1)
X = np.memmap(D + sys.argv[2], dtype="<i4", mode="r").reshape(-1, 2)
Y = np.memmap(D + sys.argv[3], dtype="<i4", mode="r").reshape(-1, 2)
win = np.hanning(N + 1)[:N] ** 2
winx = np.interp(np.arange(N * R) / R, np.arange(N + 1), np.append(win, 0.0))


def delay():
    """lag d in master samples: y[n] ~ x[R n + d], from three places in the file"""
    out = []
    for n0 in (200000, 400000, 600000):
        L = 2 ** 16
        if (n0 + L + 8192) * R > len(X) or n0 + L > len(Y): continue
        x = X[(n0 - 8192) * R:(n0 + L + 8192) * R, 0].astype(float)
        c = np.cumsum(np.insert(x, 0, 0.0)); b = (c[R:] - c[:-R]) / R
        ys = np.diff(Y[n0:n0 + L, 0].astype(float)); best = (0, 0)
        for ph in range(R):
            bb = np.diff(b[ph::R]); n = 2 ** 18
            cc = np.fft.irfft(np.fft.rfft(bb, n) * np.conj(np.fft.rfft(ys, n)), n)[:16384]
            i = int(np.argmax(np.abs(cc)))
            if abs(cc[i]) > abs(best[0]): best = (cc[i], (i - 8192) * R + ph + (R - 1) // 2)
        out.append(best[1])
    return out


def frames(d, step, shift=0):
    n = min(len(Y), (len(X) - abs(d)) // R) - (shift * H)
    st = np.arange(8192, n - N - 8192, H)[::step]
    b = np.arange(1, H)
    for ch in (0, 1):
        for s0 in range(0, len(st), 64):
            t = st[s0:s0 + 64]
            FY = np.fft.rfft(np.stack([Y[s:s + N, ch] for s in t]) / 2.0 ** 31 * win, axis=1)[:, :H] / win.sum()
            g = lambda q: np.fft.rfft(np.stack([X[(s + q) * R + d:(s + q + N) * R + d, ch] for s in t]) / 2.0 ** 31 * winx, axis=1) / winx.sum()
            FX = g(0); FF = g(shift * H) if shift else FX
            Q = np.zeros((len(t), H, K), complex); Q[:, 1:, 0] = FX[:, b]
            if K > 1: Q[:, 1:, 1] = np.conj(FF[:, N - b])
            if K > 2: Q[:, 1:, 2] = FF[:, N + b]; Q[:, 1:, 3] = np.conj(FF[:, 2 * N - b])
            yield (s0 * 2 >= len(st)), Q, FY


def acc(d, step=1, shift=0):
    A = [[np.zeros((H, K, K), complex), np.zeros((H, K), complex), np.zeros(H), 0] for _ in range(2)]
    for half, Q, FY in frames(d, step, shift):
        a = A[int(half)]
        a[0] += np.einsum("fbi,fbj->bij", Q.conj(), Q); a[1] += np.einsum("fbi,fb->bi", Q.conj(), FY); a[2] += (abs(FY) ** 2).sum(0); a[3] += len(Q)
    return A


def solve(G, P, k=K):
    h = np.zeros((H, K), complex)
    for i in range(1, H): h[i, :k] = np.linalg.solve(G[i][:k, :k] + 1e-30 * np.eye(k), P[i][:k])
    return h


def err(a, h):
    """error power of prediction h on the accumulated half a"""
    G, P, y, n = a
    return np.maximum(y - 2 * np.real(np.einsum("bi,bi->b", h.conj(), P)) + np.real(np.einsum("bi,bij,bj->b", h.conj(), G, h)), 1e-30) / n


f = np.arange(H) * fs / N
ds = delay(); print(f"{sys.argv[3]} against {sys.argv[2]}: {len(Y)/fs:.1f} s, lag found at three places: {ds} master samples")
d = int(np.median(ds)); lf = (f > 300) & (f < 8000)
sc = [(err(a := [p + q for p, q in zip(*acc(d + e, 16))], solve(a[0], a[1]))[lf].sum(), d + e) for e in range(-5, 6)]
d = min(sc)[1]; print(f"  lag used {d}; residual in 0.3-8 kHz at lag -1, 0, +1 (dB re best): " + ", ".join(f"{10*np.log10(dict((b, a) for a, b in sc).get(d+e, np.nan)/min(sc)[0]):.1f}" for e in (-1, 0, 1)))
A = acc(d); T = [p + q for p, q in zip(*A)]
h, h1, h2 = solve(T[0], T[1]), solve(A[0][0], A[0][1]), solve(A[1][0], A[1][1])
ref = np.sqrt(np.mean(abs(h[(f > 800) & (f < 3000), 0]) ** 2)); print(f"  frames {T[3]}, gain at 0.8-3 kHz {20*np.log10(ref):+.3f} dB")
if K > 1:
    B = acc(d, 1, 200); TB = [p + q for p, q in zip(*B)]; hn = solve(TB[0], TB[1])
    h1b = solve(A[0][0], A[0][1], 1)
enbw = (win ** 2).sum() / win.sum() ** 2
psd = lambda q: 10 * np.log10(np.mean(q) / enbw / (fs / 2) + 1e-30)
db = lambda q: 20 * np.log10(abs(q) + 1e-12)
if K > 1:
    print("   kHz | H0 dB  | folded/wanted dB: all, 1st half, 2nd half | null | phase of H1/H0 | error drop from the folded term, dB | explained by the master | PSD of the rest dBFS/Hz")
else: print("   kHz | H0 dB  | H0 phase re linear, deg | explained by the master | PSD of the rest dBFS/Hz")
E = err(T, h)
lin = np.polyfit(f[(f > 500) & (f < 4000)], np.unwrap(np.angle(h[:, 0]))[(f > 500) & (f < 4000)], 1)
for fk in (1, 3, 5, 7, 10, 12, 14, 15, 16, 18, 19, 20, 21, 21.5, 21.9):
    m = abs(f - fk * 1e3) <= 130
    r = lambda q: np.sum(q[m, 1] * np.conj(q[m, 0])) / np.sum(abs(q[m, 0]) ** 2)
    ex = 1 - E[m].sum() / (T[2][m].sum() / T[3])
    if K > 1:
        p0 = err(A[1], h1b)[m].sum(); p1 = err(A[1], h1)[m].sum()
        print(f"  {fk:5.1f} | {db(np.sqrt(np.mean(abs(h[m,0])**2)))-20*np.log10(ref):6.2f} | {db(r(h)):6.1f} {db(r(h1)):6.1f} {db(r(h2)):6.1f} | {db(r(hn)):6.1f} | {np.degrees(np.angle(r(h))):7.1f} | {10*np.log10(p0/p1):5.2f} | {100*ex:8.4f} % | {psd(E[m]):7.1f}")
    else:
        ph = np.degrees(np.angle(np.sum(h[m, 0] * np.exp(-1j * (lin[0] * f[m] + lin[1])))))
        print(f"  {fk:5.1f} | {db(np.sqrt(np.mean(abs(h[m,0])**2)))-20*np.log10(ref):6.2f} | {ph:7.2f} | {100*ex:8.4f} % | {psd(E[m]):7.1f}")
