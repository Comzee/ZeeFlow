# SPDX-License-Identifier: MIT
"""exp10_pattern_shaping.py - can the placement error of a multi-level -> 1-bit word mapping be noise-shaped?
(computed here; test of idea 1 in own-modulator-path.md)

Stage 1: K+1-level TPDF-dithered loop at fs/K (as exp8). Stage 2: for each word with k ones, choose among all
C(K,k) patterns the one that minimises the sum over the word of e^2, where the bits are produced by an error-feedback
loop at fs with FIR NTF (1 - z^-1)^m acting on the placement error:
    v[n] = w[n] + sum_i c_i e[n-i],  e[n] = b[n] - v[n],  NTF_p(z) = 1 - sum_i c_i z^-i = (1 - z^-1)^m
w = the word's level held over its K slots. Because every word keeps exactly k ones, the word-rate content is
exactly stage 1's; only the in-word placement differs. Compared with exp8's fixed and DWA placements.

Method B (moment shaping): the in-band effect of a word's placement is set, to first order, by its first moment
mu_j = sum_s (s - (K-1)/2)(b_s - w); choose each word's pattern so that the sequence mu_j is noise-shaped at the
word rate by error feedback with NTF (1 - z^-1)^q (eps_j = mu_j + sum c_i eps_{j-i}, minimise |eps_j|; ties broken
by the smallest second-moment error, also fed back).

Method C (slot-usage mismatch shaping, after Schreier and Zhang, Electronics Letters 31(20), 1995): treat the K
time slots as K "unit elements"; the usage vector of the slots is noise-shaped at the word rate by vector error
feedback x_j = (k/K) 1 - sum_i c_i e_{j-i}, ones placed in the k slots with the largest x_j, e_j = y_j - x_j,
NTF (1 - z^-1)^r. Shaping every slot's usage shapes every moment at once.
"""
import itertools
import numpy as np
from sdmlib import *

B = 20000.0
K = 8
pats = {k: np.array([[1.0 if i in c else -1.0 for i in range(K)] for c in itertools.combinations(range(K), k)])
        for k in range(K + 1)}


def shaped(levels, m, K=K):
    c = -np.poly(np.ones(m))[1:]              # (1-z^-1)^m = 1 - sum c_i z^-i
    hist = np.zeros(m)                        # e[n-1], e[n-2], ...
    k_of = np.rint((levels + 1.0) * K / 2.0).astype(int)
    out = np.empty(len(levels) * K)
    for j, (lev, k) in enumerate(zip(levels, k_of)):
        P = pats[k]                           # candidates x K
        H = np.repeat(hist[None, :], len(P), 0)
        cost = np.zeros(len(P))
        for s in range(K):
            v = lev + H @ c
            e = P[:, s] - v
            cost += e * e
            H = np.concatenate([e[:, None], H[:, :-1]], 1)
        best = int(np.argmin(cost))
        out[j * K:(j + 1) * K] = P[best]
        # recompute the chosen path's history
        for s in range(K):
            v = lev + hist @ c
            e = P[best, s] - v
            hist = np.concatenate([[e], hist[:-1]])
        if abs(hist[0]) > 1e3:
            return None
    return out


def moment_shaped(levels, q, q2=0, K=K):
    c = -np.poly(np.ones(q))[1:]
    c2 = -np.poly(np.ones(q2))[1:] if q2 else np.zeros(0)
    pos = np.arange(K) - (K - 1) / 2.0
    k_of = np.rint((levels + 1.0) * K / 2.0).astype(int)
    eps = np.zeros(q); eps2 = np.zeros(max(q2, 1))
    out = np.empty(len(levels) * K)
    for j, (lev, k) in enumerate(zip(levels, k_of)):
        P = pats[k]
        mu = (P - lev) @ pos
        m2 = (P - lev) @ (pos ** 2 - np.mean(pos ** 2))
        e1 = mu + eps @ c
        e2 = m2 + (eps2[:q2] @ c2 if q2 else 0.0)
        score = np.abs(e1) + (1e-3 * np.abs(e2) if q2 else 1e-6 * np.abs(m2))
        b = int(np.argmin(score))
        out[j * K:(j + 1) * K] = P[b]
        eps = np.concatenate([[e1[b]], eps[:-1]])
        if q2:
            eps2 = np.concatenate([[e2[b]], eps2[:-1]])
        if abs(eps[0]) > 1e3:
            return None
    return out


def usage_shaped(levels, r, K=K):
    c = -np.poly(np.ones(r))[1:]
    k_of = np.rint((levels + 1.0) * K / 2.0).astype(int)
    E = np.zeros((r, K))
    out = np.empty(len(levels) * K)
    rng = np.random.default_rng(1)
    for j, k in enumerate(k_of):
        x = k / K - c @ E
        y = np.zeros(K)
        if k:
            idx = np.argsort(-(x + 1e-9 * rng.standard_normal(K)))[:k]
            y[idx] = 1.0
        e = y - x
        E = np.vstack([e[None, :], E[:-1]])
        out[j * K:(j + 1) * K] = 2 * y - 1
        if np.abs(e).max() > 1e3:
            return None
    return out


for rate in ("DSD256", "DSD1024"):
    fs = DSD[rate]; fw = fs / K
    N = (1 << 20) if rate == "DSD256" else (1 << 22); Nw = N // K   # >= 64 bins below 1 kHz
    f0 = round(1000.0 * N / fs) * fs / N
    u = 0.5 * np.sin(2 * np.pi * f0 * np.arange(Nw) / fw)
    z, p, fc = butter_for_hinf(7, 2.5, fw, opt_zero_freqs(7, B))
    yl, bad, st = run_sdm(to_sos(z, p), u, nlev=K + 1, vlim=100.0, dith=0.25 * 2.0 / K, tpdf=True)
    print(f"== {rate}, K={K}: words alone SNR {measure(yl, fw, f0)['snr']:.1f} dB", flush=True)
    for m in (1, 2, 3):
        b = shaped(yl, m)
        if b is None:
            print(f"  placement shaping (1-z^-1)^{m}: unstable"); continue
        mm = measure(b, fs, f0)
        print(f"  placement shaping (1-z^-1)^{m}: SNR {mm['snr']:.1f} dB THD {mm['thd_db']:.1f} dB, "
              f"transition density {np.mean(b[1:] != b[:-1]):.3f}", flush=True)
    for r in (1, 2, 3, 4):
        b = usage_shaped(yl, r)
        if b is None:
            print(f"  slot-usage shaping r={r}: unstable"); continue
        mm = measure(b, fs, f0)
        print(f"  slot-usage shaping r={r}: SNR {mm['snr']:.1f} dB THD {mm['thd_db']:.1f} dB, "
              f"transition density {np.mean(b[1:] != b[:-1]):.3f}", flush=True)
    for q, q2 in ((1, 0), (2, 0), (2, 1), (3, 1), (2, 2), (3, 2)):
        b = moment_shaped(yl, q, q2)
        if b is None:
            print(f"  moment shaping q={q} q2={q2}: unstable"); continue
        mm = measure(b, fs, f0)
        print(f"  moment shaping q={q} q2={q2}: SNR {mm['snr']:.1f} dB THD {mm['thd_db']:.1f} dB, "
              f"transition density {np.mean(b[1:] != b[:-1]):.3f}", flush=True)


# ---- optional: noise modulation of the moment-shaped stream (run with argument "nm")
import sys
if len(sys.argv) > 1 and sys.argv[1] == "nm":
    fs = DSD["DSD1024"]; fw = fs / K
    N = 1 << 22; Nw = N // K
    f0 = round(1000.0 * N / fs) * fs / N
    z, p, fc = butter_for_hinf(7, 2.5, fw, opt_zero_freqs(7, B))
    print("== noise modulation, DSD1024, K=8, moment shaping q=3 q2=2 (in-band noise re full-scale PCM sine)")
    for lev_db in (-120, -60, -20, -6, 0, 3):
        A = 0.5 * 10 ** (lev_db / 20)
        u = A * np.sin(2 * np.pi * f0 * np.arange(Nw) / fw)
        yl, bad, st = run_sdm(to_sos(z, p), u, nlev=K + 1, vlim=100.0, dith=0.25 * 2.0 / K, tpdf=True)
        if bad >= 0:
            print(f"  {lev_db:+4d} dB: stage 1 unstable"); continue
        b = moment_shaped(yl, 3, 2)
        if b is None:
            print(f"  {lev_db:+4d} dB: placement unstable"); continue
        m_w = measure(yl, fw, f0); m_b = measure(b, fs, f0)
        ref = 10 * np.log10(0.125)
        print(f"  {lev_db:+4d} dB: words noise {m_w['noise_db']-ref:7.1f}  1-bit noise {m_b['noise_db']-ref:7.1f}  "
              f"1-bit THD {m_b['thd_db']:7.1f}", flush=True)
