#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""What a minimum-L1 interpolator can and cannot do.
 1. Upper bounds on K(beta) for beta < 1/2, where the closed form of exam_peak_closed_form.py is not tight: the dual
    linear program on a finite support, min 2 sum |a_k| with 2 sum a_k cos(w (k + 1/2)) = 1 +- eta on the band
    (the interpolator at the half sample is symmetric). Also: where between two samples the primal LP peaks.
 2. The filter problem with image rejection: symmetric FIR on a grid of R = 4 points per 44.1k sample, pass 0-20 kHz
    within +-dp, |H| <= ds from f_stop up; minimise the largest per-phase L1 norm (= worst output for |x| <= 1).
    Compared with a Kaiser design of the same length, and with the untruncated trapezoid h = sinc sinc.
Usage: exam_min_l1_interpolator.py"""
import os, sys, time
import numpy as np
from scipy.optimize import linprog, brentq
sys.dont_write_bytecode = True
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from isp_optimal_bound_lp import lp_peak  # noqa: E402

db = lambda v: 20 * np.log10(v)


def dual(beta, M, eta=1e-6):
    w = np.linspace(0, beta * np.pi, 8 * M); k = np.arange(M)
    C = 2 * np.cos(np.outer(w, k + 0.5)); I = np.ones(len(w))
    A = np.vstack([np.hstack([C, -C]), np.hstack([-C, C])])
    r = linprog(2 * np.ones(2 * M), A_ub=A, b_ub=np.concatenate([(1 + eta) * I, -(1 - eta) * I]), bounds=(0, None), method="highs")
    return r.fun if r.success else float("nan")


def l1(h, R):
    h = np.concatenate([h, np.zeros((-len(h)) % R)]).reshape(-1, R)
    return np.abs(h).sum(axis=0)


def design(N, R, fp, fs_, dp, ds, FS=44100.0):
    """N odd. Unknowns: h = u - v (u, v >= 0, the N//2 + 1 distinct taps) and t."""
    m = N // 2; F = FS * R; i = np.arange(m + 1)
    g = lambda a, b, n: np.linspace(a, b, n) / F
    npt = 6 * N
    f1 = g(0, fp, max(8, int(npt * 2 * fp / F / 2 * 2))); f2 = g(fs_, F / 2, int(npt * (1 - 2 * fs_ / F)))
    c = lambda f: np.where(i == 0, 1.0, 2.0) * np.cos(2 * np.pi * np.outer(f, i)) / R
    C1, C2 = c(f1), c(f2); n = m + 1
    P = np.zeros((R, n))
    for j in range(-m, m + 1):
        P[j % R, abs(j)] += 1
    Z = lambda C: np.hstack([C, -C, np.zeros((len(C), 1))])
    A = np.vstack([Z(C1), -Z(C1), Z(C2), -Z(C2), np.hstack([P, P, -np.ones((R, 1))])])
    b = np.concatenate([np.full(len(f1), 1 + dp), np.full(len(f1), dp - 1), np.full(len(f2), ds), np.full(len(f2), ds), np.zeros(R)])
    cost = np.zeros(2 * n + 1); cost[-1] = 1
    r = linprog(cost, A_ub=A, b_ub=b, bounds=(0, None), method="highs-ipm", options={"time_limit": 200})
    if r.x is None or not r.success:
        return None
    x = r.x[:n] - r.x[n:2 * n]
    return np.concatenate([x[:0:-1], x])


def kaiser(N, R, fp, fs_, FS=44100.0):
    A = 7.95 + 14.36 * (N - 1) * (fs_ - fp) / (FS * R); b = 0.1102 * (A - 8.7)
    i = np.arange(N) - N // 2
    h = np.sinc((fp + fs_) / (FS * R) * i) * np.kaiser(N, b)
    return h / h.sum() * R, A


def meas(h, R, fp, fs_, FS=44100.0):
    H = np.abs(np.fft.rfft(h, 1 << 17)) / R; f = np.fft.rfftfreq(1 << 17, 1 / (FS * R))
    return db(np.max(np.abs(H[f <= fp] - 1))), db(np.max(H[f >= fs_]))


if __name__ == "__main__":
    print("1. beta < 1/2: primal LP (lower) and dual on the line (upper, band continuous, eta 1e-6)")
    for name, N, H in (("20k@88.2k", 441, 100), ("20k@96k", 480, 100), ("20k@176.4k", 441, 50), ("20k@192k", 480, 50),
                       ("20k@44.1k", 441, 200), ("13.23k@44.1k", 400, 120)):
        b = 2 * H / N; lo = lp_peak(N, H, 0.5)[0]
        s = [lp_peak(N, H, t)[0] for t in (0.3, 0.4, 0.45, 0.475)]
        d = [dual(b, M) for M in (60, 120, 240)]
        print(f"  {name:12s} beta={b:.4f}: LP {db(lo):+.4f} dB; dual " + ", ".join(f"{db(v):+.4f}" for v in d) +
              f" dB; LP at t0 = .3 .4 .45 .475: " + " ".join(f"{db(v):+.3f}" for v in s), flush=True)
    print("2. trapezoid h = sinc(2 fc t) sinc(D t) (straight-line transition fp -> fs_, untruncated), worst phase of 64")
    n = np.arange(-200000, 200001)
    for fs_ in (24100., 23000., 22050., 21000.):
        fp = 20000.; fc = (fp + fs_) / 2 / 44100; D = (fs_ - fp) / 44100
        v = max(np.sum(np.abs(2 * fc * np.sinc(2 * fc * (n - p / 64)) * np.sinc(D * (n - p / 64)))) for p in range(0, 33, 2))
        print(f"  20.0 -> {fs_/1000:.2f} kHz: {v:.4f} ({db(v):+.2f} dB)", flush=True)
    print("3. linear program against Kaiser, R = 4, pass +-1e-4, stop 1e-4 (-80 dB) and 1e-5 (-100 dB)")
    for fs_, Ns, ds in ((24100., (185, 233, 377), 1e-4), (24100., (285, 377), 1e-5), (22050., (433, 553), 1e-4)):
        for N in Ns:
            t0 = time.time(); h = design(N, 4, 20000., fs_, ds, ds)
            k, A = kaiser(N, 4, 20000., fs_)
            kr = meas(k, 4, 20000., fs_)
            s = f"  stop {fs_/1000:.2f}k, {N} taps ({(N-1)/4/2:.0f} samples a side): Kaiser {db(l1(k,4).max()):+.2f} dB (pass {kr[0]:.0f}, stop {kr[1]:.0f} dB)"
            if h is None:
                s += f"; LP at {db(ds):.0f} dB: infeasible or timed out"
            else:
                r = meas(h, 4, 20000., fs_); s += f"; LP {db(l1(h,4).max()):+.2f} dB (pass {r[0]:.0f}, stop {r[1]:.0f} dB)"
            print(s + f" [{time.time()-t0:.0f} s]", flush=True)
