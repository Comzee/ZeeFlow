#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Look-ahead requantisation with a non-integer NTF, where it can gain something.  Script for
frontier-quantisation.md sections 2-3.

mpc_ladder.py used NTF (1 - z^-1)^3.  Its coefficients are integers, so on a uniform grid a different choice of y_n moves every
later loop input by whole steps and changes no later rounding error: look-ahead gains exactly 0 whatever the horizon.
With e = W^-1 r (W = 1/NTF, monic minimum phase) the minimisation of sum r^2 over integer sequences y is a closest-point search
in the lattice W Z^n, whose cell volume is 1.  Hence mean r^2 >= 1/(2 pi e) = 0.0585 LSB^2 against 1/12 for rounding: 1.53 dB.
Here: M-algorithm (best M paths, decision delay D) for several NTFs; no dither (dither only adds a known offset to the target).
Run: python3 lookahead_lattice.py  (a few minutes, tiny arrays)
"""
import numpy as np
from scipy import signal
rng = np.random.default_rng(3)
FS = 705600.0
db = lambda x: 10 * np.log10(x)


def ntf_zeros(order, poles_r, fb=20000.0, legendre=True):
    """zeros at the least-squares (Legendre) positions in 0-fb, all poles at radius poles_r (0 = FIR)"""
    x = np.polynomial.legendre.leggauss(order)[0]
    z = np.exp(1j * 2 * np.pi * fb * x / FS) if legendre else np.ones(order)
    b = np.real(np.poly(z)); a = np.poly(np.full(order, poles_r)) if poles_r else np.eye(1, order + 1)[0]
    return b, a


def search(u0, b, a, M, D, lim=None):
    """minimise sum r^2, y integer, e = y - u0, r = (a/b) e  ->  r_n = e_n + sum a_k e_{n-k} - sum b_k r_{n-k}"""
    p = len(b) - 1
    E = np.zeros((1, p)); Rh = np.zeros((1, p)); cost = np.zeros(1)
    hist = np.zeros((1, D), int); histr = np.zeros((1, D)); out = np.empty(len(u0)); outr = np.empty(len(u0))
    nb = np.arange(-1, 3) if M > 1 else np.arange(0, 1)
    for n in range(len(u0)):
        t = u0[n] - E @ a[1:] + Rh @ b[1:]                  # y that would give r = 0
        if M == 1:
            y = np.round(t)[:, None]
        else:
            y = np.floor(t)[:, None] + nb[None, :]
        if lim: y = np.clip(y, *lim)
        r = y - t[:, None]
        c = (cost[:, None] + r ** 2)
        idx = np.argsort(c, axis=None, kind="stable")[:4 * M]
        pi, ci = np.unravel_index(idx, c.shape)
        # drop paths whose whole recent state is identical (keep the cheapest)
        if M > 1:
            key = np.round(np.column_stack([y[pi, ci] - u0[n], E[pi, :p - 1], r[pi, ci], Rh[pi, :p - 1]]), 7)
            _, keep = np.unique(key, axis=0, return_index=True)
            keep = np.sort(keep)[:M]; pi, ci = pi[keep], ci[keep]
        yy = y[pi, ci]
        E = np.column_stack([yy - u0[n], E[pi, :p - 1]]); Rh = np.column_stack([r[pi, ci], Rh[pi, :p - 1]])
        cost = c[pi, ci]; cost = cost - cost.min()
        hist = np.column_stack([hist[pi, 1:], yy.astype(int)]); histr = np.column_stack([histr[pi, 1:], r[pi, ci]])
        best = np.argmin(cost)
        if n >= D - 1:
            out[n - D + 1] = hist[best, 0]; outr[n - D + 1] = histr[best, 0]
            ok = hist[:, 0] == hist[best, 0]                 # survivors must agree with the released decision
            E, Rh, cost, hist, histr = E[ok], Rh[ok], cost[ok], hist[ok], histr[ok]
    return out[:len(u0) - D], outr[:len(u0) - D]


N = 12000
t = np.arange(N) / FS
u0 = 40.3 * np.sin(2 * np.pi * 997 * t) + 0.1234
cases = [("(1-z^-1)^3 (integer coefficients)", *ntf_zeros(3, 0.0, legendre=False)),
         ("order 3, optimised zeros, FIR", *ntf_zeros(3, 0.0)),
         ("order 3, poles 0.5", *ntf_zeros(3, 0.5)),
         ("order 5, poles 0.6", *ntf_zeros(5, 0.6)),
         ("order 5, poles 0.4", *ntf_zeros(5, 0.4))]
print("mean r^2 re 1/12 LSB^2 (dB; 0 = rounding, floor -1.53), and in-band 0-20 kHz error change re M=1 (dB)")
for name, b, a in cases:
    w, H = signal.freqz(b, a, 4096); pg = np.mean(np.abs(H) ** 2)
    print(f"{name:36s} NTF peak {20*np.log10(np.abs(H).max()):5.1f} dB, power gain {db(pg):5.1f} dB")
    ref = None
    for M, D in ((1, 1), (4, 2), (16, 3), (8, 16), (64, 32)):
        y, rr = search(u0, b, a, M, D)
        e = (y - u0[:len(y)])[:N - 64]; rr = rr[:N - 64]
        q = np.mean(rr[1000:] ** 2) * 12
        X = np.abs(np.fft.rfft(e[1000:] * np.blackman(len(e) - 1000))) ** 2
        ib = X[np.fft.rfftfreq(len(e) - 1000, 1 / FS) <= 20000].sum()
        ref = ref or ib
        print(f"      paths {M:3d}, delay {D:2d} samples: seed power {db(q):6.2f} dB   in-band {db(ib/ref):6.2f} dB   max|e| {np.abs(e).max():5.1f} LSB")

# The published counter-example: Adhikari et al. 2024 Fig. 10 (after Goodwin et al. 2003), 4-bit quantiser, H = 1/NTF below, 44.1 kHz,
# full-scale 3 Hz sine: SINAD gain 12.03 -> 14.61 -> 14.70 -> 14.90 dB for horizons 1-4.  SINAD there is a ratio of filtered powers, i.e. r.
b, a = np.array([1.0, -1.335, 0.664]), np.array([1.0, 0.91, 0.0])
print("\nGoodwin/Adhikari filter: NTF = (1 - 1.335 z^-1 + 0.664 z^-2)/(1 + 0.91 z^-1)")
tt = np.arange(N) / 44100.0
for lab, u, lim in [("4-bit levels 0..15, sine 7.5 +- 8.0 (clips), 3 Hz", 7.5 + 8.0 * np.sin(2 * np.pi * 3 * tt), (0, 15)),
                    ("4-bit levels 0..15, sine 7.5 +- 5.0 (no clipping), 3 Hz", 7.5 + 5.0 * np.sin(2 * np.pi * 3 * tt), (0, 15)),
                    ("no level limit, same slow sine, +- 7.5", 7.5 + 7.5 * np.sin(2 * np.pi * 3 * tt), None),
                    ("no level limit, 997 Hz, +- 40.3", 40.3 * np.sin(2 * np.pi * 997 * tt) + 0.1234, None)]:
    print("   " + lab)
    for M, D in ((1, 1), (4, 2), (16, 3), (64, 4), (64, 32)):
        y, rr = search(u, b, a, M, D, lim)
        print(f"      paths {M:3d}, delay {D:2d}: mean r^2 {db(np.mean(rr[500:]**2)*12):6.2f} dB re 1/12")
