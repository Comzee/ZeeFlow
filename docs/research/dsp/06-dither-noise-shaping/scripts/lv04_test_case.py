#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""A published fully dithered shaper as a test of this topic's tools: Lipshitz & Vanderkooy, JAES 52(3), 2004, pp. 212-213, first example
(8 bits, 176.4 kHz, 12th-order recursive filter; 120.4 dB SNR to 20 kHz; noise takes about 70 of 256 levels). Their coefficients are not
printed, so this designs a filter for the same job with optimal_ntf.py's solver and runs it.
(1) their idealised arithmetic redone; (2) the least total noise for their in-band figure, by order; (3) the order-12 loop
simulated at 8 bits with TPDF: SNR, levels used, clips, and our guaranteed bound 1.5 ||h||_1 against the peak seen.
Run: python3 lv04_test_case.py"""
import math, os
os.environ["NTF_FS"] = "176400"
import numpy as np
from scipy.signal import lfilter, windows
import optimal_ntf as o
dB = o.dB
def imp(p, N, n=3000):
    th, dc, ab = o.unpack(p, N); h = np.zeros(n); h[0] = 1; z = [[1, -2 * math.cos(t), 1] for t in th] + [[1, -1.0]] * dc
    a = [[1, u, v] if v is not None else [1, u] for u, v in ab]
    for i in range(max(len(z), len(a))): h = lfilter(z[i] if i < len(z) else [1.0], a[i] if i < len(a) else [1.0], h)
    return h
def loop(h, x, seed, bits=8):
    r = np.random.default_rng(seed); n = len(x); d = r.random(n) - r.random(n); K = len(h) - 1; w = np.zeros(n + K); y = np.empty(n); hr = h[1:][::-1]; hi = 2 ** (bits - 1) - 1; clips = 0
    for i in range(n):
        v = x[i] + hr @ w[i:i + K]; q = float(np.rint(v + d[i]))
        if q > hi or q < -hi - 1: clips += 1; q = min(max(q, -hi - 1), hi)
        y[i] = q; w[i + K] = q - v
    return y, clips
g = (10 ** -7.2 + 3 * 10 ** 2.4) / 4; print(f"(1) -72 dB in 1/4 of the band, +24 dB in the rest: noise gain {dB(g):.2f} dB; full-scale SNR with a 90 LSB sine {dB(4050 / (g / 4)):.2f} dB (paper: 22.75, 19.34)")
A = 93.0; J = 120.4 - dB(A * A / 2) + dB(.25 * 20000 / 88200); J = -J
print(f"    their 120.4 dB with 70 levels taken by noise (sine peak {A:.0f} LSB) needs J = {J:.1f} dB in 0-20 kHz")
b = o.BETA; print(f"    bound at any order: noise gain {dB(b*10**(J/10) + (1-b)*10**(-J/10*b/(1-b))):.2f} dB")
print("(2) least noise gain for that J:  N   J dB   gain dB   peak dB   ||h||1   1.5||h||1")
keep = None
for N in (6, 8, 10, 12):
    r = o.solve(N, "P3", J, corners=(1.1, 1.3, 1.6, 2, 2.5, 3))
    if r is None: print(f"   {N:2d}  no solution"); continue
    h = imp(r[3], N); print(f"   {N:2d} {r[0]:7.1f} {r[1]:7.2f} {r[2]:8.2f} {np.abs(h).sum():8.1f} {1.5*np.abs(h).sum():8.1f}", flush=True); keep = (N, h)
N, h = keep; k = int(np.nonzero(np.abs(h) > 1e-9)[0][-1]) + 1; h = h[:k]; n = 1 << 16; f0 = round(997 * n / 176400); t = np.arange(n)
print(f"(3) order {N} loop, 8 bits, {k} taps kept")
W = windows.kaiser(n, 25.0); f = np.fft.rfftfreq(n, 1 / 176400.); sel = (f <= 20000) & (f > 20)
for amp in (0.0, 1.0, 60.0, 90.0):
    x = amp * np.sin(2 * np.pi * f0 / n * t); y, c = loop(h, x, 4); e = y - x
    P = np.abs(np.fft.rfft(e * W)) ** 2 / (W ** 2).sum() * 2 / n; ib = P[sel].sum()
    print(f"   sine {amp:4.0f} LSB: clips {c}, error p-p {e.max()-e.min():.0f} levels, peak {np.abs(e).max():.1f} LSB, in-band noise {dB(ib):.1f} dB re LSB^2 -> SNR re a {A:.0f} LSB sine {dB(A*A/2/ib):.1f} dB, total error {dB((e**2).mean()/.25):.2f} dB over plain TPDF")
