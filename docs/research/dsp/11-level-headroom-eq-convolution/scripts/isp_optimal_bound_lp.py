#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Exact worst-case inter-sample peak for band-limited signals whose samples are bounded by 1.

Problem: K(beta) = sup |f(t)| over real f band-limited to beta*fs/2 with |f(n/fs)| <= 1 for all n.
Discretised as a periodic problem: real trigonometric polynomial with harmonics 0..H on a period of N samples
(beta = 2H/N), maximise f(t0) subject to |f(n)| <= 1, n = 0..N-1, by linear programming (HiGHS).
The LP value is K for the periodic class; it is a lower bound on K(beta) for the line and converges as N grows.
Compared with the Wunder-Boche bound 1/cos(pi*beta/2) (Ehlich-Zeller for polynomials, sharp only if n | m).
Sizes kept small (N <= 882) to spare memory.
Usage: python3 isp_optimal_bound_lp.py
"""
import sys
import numpy as np
from scipy.optimize import linprog


def lp_peak(N, H, t0):
    n = np.arange(N)
    k = np.arange(1, H + 1)

    def rows(t):
        t = np.atleast_1d(t)[:, None]
        return np.hstack([np.ones((t.shape[0], 1)), np.cos(2 * np.pi * k * t / N), np.sin(2 * np.pi * k * t / N)])
    A = rows(n)
    c = -rows(t0)[0]
    res = linprog(c, A_ub=np.vstack([A, -A]), b_ub=np.ones(2 * N), bounds=[(None, None)] * (2 * H + 1),
                  method="highs")
    return -res.fun, res.x


def pr(*a):
    print(*a)
    sys.stdout.flush()


if __name__ == "__main__":
    pr("N | H | beta=2H/N | B at fs=44.1k | t0 | K_LP | dB | Wunder-Boche 1/cos(pi beta/2) dB")
    cases = [(200, 50), (400, 100), (200, 60), (400, 120), (300, 108), (600, 216), (441, 160), (882, 320),
             (441, 180), (882, 360), (441, 190), (882, 380), (441, 200), (882, 400), (441, 210), (441, 215)]
    for N, H in cases:
        beta = 2 * H / N
        best, bt = 0, None
        for t0 in (0.5, 0.25):
            v, _ = lp_peak(N, H, t0)
            if v > best:
                best, bt = v, t0
        pr(f"{N} | {H} | {beta:.4f} | {beta*22050:7.0f} Hz | {bt} | {best:.4f} | {20*np.log10(best):+.2f} dB"
           f" | {-20*np.log10(np.cos(np.pi*beta/2)):+.2f} dB")
