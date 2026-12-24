#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""farrow_design.py: piecewise-polynomial (Farrow) interpolators designed in the frequency domain, against
Lagrange kernels of the same size, as the last stage after K-fold oversampling of 44.1k material (band 0-20 kHz).
Kernel: h(t), t in periods of the rate F = K*44.1k, even, N unit segments, degree M per segment, in powers of (2mu-1)
(Vesma & Saramaki's modified Farrow basis). H(f) by Gauss-Legendre quadrature (320 nodes resolve 60 image bands).
Design: iteratively reweighted least squares (Lawson) towards minimax; pass band 0..b, stop bands m +- b, m = 1..MB,
b = 20/(44.1 K); between them don't care. Also re-computes the Lagrange table without the old Riemann-sum floor.
NOTE (after Franck 2011 was read): the passband weight wp = 1e-2 below holds the passband deviation to 100x the image error, and that, not
the kernel, limits the designed rows here; only even N is tried. franck_check.py frees the passband and replaces those rows. Lagrange rows stand.
Run: python3 farrow_design.py > farrow_design.out
"""
import numpy as np
x, w = np.polynomial.legendre.leggauss(320); MU = (x + 1) / 2; WU = w / 2
db = lambda v: 20 * np.log10(np.abs(v) + 1e-300)
def basis(N, M, f):
    """columns: even kernel, segment s = 0..N/2-1 on [s, s+1], power m of (2mu-1); H contribution 2 int cos"""
    B = np.empty((len(f), N // 2 * (M + 1)))
    for s in range(N // 2):
        C = np.cos(2 * np.pi * np.outer(f, s + MU))
        for m in range(M + 1): B[:, s * (M + 1) + m] = 2 * C @ (WU * x ** m)
    return B
def lag_coef(order):
    """Lagrange kernel in the same basis (exact up to rounding)"""
    N = order + 1; out = []
    for s in range(N // 2):
        nodes = np.arange(s - N // 2 + 1, s + N // 2 + 1); t = s + MU; v = np.ones_like(t)
        for m in nodes:
            if m: v = v * (t - m) / (0 - m)
        out.append(np.polynomial.polynomial.polyfit(x, v, order))
    return np.concatenate(out)
def grids(b, MB, n=60):
    p = b * np.cos(np.linspace(np.pi / 2, 0, n)); s = np.concatenate([m + b * np.cos(np.linspace(np.pi, 0, n)) for m in range(1, MB + 1)])
    return p, s
def design(N, M, K, MB=12, wp=1e-2, it=60):
    b = 20 / (44.1 * K); p, s = grids(b, MB); A = np.vstack([basis(N, M, p), basis(N, M, s)]); d = np.r_[np.ones(len(p)), np.zeros(len(s))]
    base = np.r_[np.full(len(p), wp), np.ones(len(s))]; lam = np.ones(len(d)) / len(d); best = None
    for _ in range(it):
        W = base * np.sqrt(lam); c, *_ = np.linalg.lstsq(A * W[:, None], d * W, rcond=1e-15); e = np.abs(A @ c - d) * base
        q = e.max()
        if best is None or q < best[0]: best = (q, c)
        lam = lam * e; lam /= lam.sum(); lam = np.maximum(lam, 1e-9 / len(lam))
    return best[1]
def report(N, M, c, K):
    b = 20 / (44.1 * K); p, s = grids(b, 60, 41); P = basis(N, M, p) @ c; S = basis(N, M, s) @ c
    return db(P).min(), db(P).max(), db(np.abs(S).max())
if __name__ == "__main__":
    print("Lagrange kernels, closed quadrature: gain at 20 kHz / worst image of 0-20 kHz (dB)")
    for o in (1, 3, 5, 7):
        c = lag_coef(o); print(f"  order {o}: " + " | ".join(f"K={K}: {(basis(o+1,o,np.array([20/(44.1*K)]))@c).item() and db((basis(o+1,o,np.array([20/(44.1*K)]))@c).item()):+.4f} / {report(o+1,o,c,K)[2]:.1f}" for K in (2, 4, 8, 16, 32)))
    print("\nDesigned kernels (N segments, degree M): passband deviation min,max dB / worst image over the first 60 image bands")
    for N, M in ((2, 1), (2, 2), (4, 2), (4, 3), (4, 4), (6, 3), (6, 4), (6, 5), (8, 3), (8, 4), (8, 5), (8, 6), (8, 7), (10, 5), (12, 6)):
        r = []
        for K in (2, 4, 8, 16):
            lo, hi, im = report(N, M, design(N, M, K), K); r.append(f"K={K}: {max(abs(lo),abs(hi)):.1e} / {im:7.1f}")
        print(f"  N={N:2d} M={M}: " + " | ".join(r) + f"   coefs {N//2*(M+1)}")
