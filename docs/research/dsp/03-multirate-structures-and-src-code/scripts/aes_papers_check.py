#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""aes_papers_check.py: checks against two AES papers obtained later.
 1 Gardner 1995: his cost per output (Table 4, N = 32) summed block by block against his closed fit 34 log2 n - 151
 2 his doubling partition in this project's flop model (nupols_cost.py) against the optimum, and what true zero delay costs
 3 Brueckl & Schoenle 2026: how much of the untapered giant FFT's error on a switched tone is the method's (difference from
   the plain aperiodic sinc sum) and how much the brick wall's own ringing, which the plain sinc has too
Run: python3 aes_papers_check.py > aes_papers_check.out
"""
from math import log2
from functools import lru_cache
import numpy as np
print("1 Gardner 1995, multiplications per output sample, N = 32: 2N direct, then N N 2N 2N 4N 4N ...")
for e in (8, 9, 10, 12, 14, 17, 20):
    s = 64 + (3 * 5 + 6) + (5 + 4); j = 6
    while (4 << j) <= (1 << e): s += (2 * j + 7) + (j + 4); j += 1
    print(f"   n = 2^{e:2d}: Table 4 summed {s:4d}   fit 34 log2 n - 151 = {34*e-151:4d}")
N = 1 << 20; FS = 705600.
F = lambda B: 10 * log2(2 * B)
mac = lambda B: 8 * (B + 1) / B
def best(B0, D):                    # cheapest plan from offset 0, total delay budget D: level B may start at d >= 2B - D (first level free)
    @lru_cache(None)
    def go(d, j):
        if d >= N: return 0., ()
        out = (1e99, ())
        for k in range(j + 1, int(log2(N / B0)) + 1):
            B = B0 << k
            if d < 2 * B - D and not (D and d == 0 and k == 0): break
            for s in {N} | {max(2 * (B0 << q) - D, d + B) for q in range(k + 1, int(log2(N / B0)) + 1)}:
                P = -(-(min(s, N) - d) // B); c, t = go(min(d + P * B, N), k); c += F(B) + mac(B) * P
                if c < out[0]: out = (c, ((P, B),) + t)
        return out
    return go
def doubling(B0, half=False):       # Gardner: two blocks of each size; forward FFT once per size (both blocks share it), inverse once per size (summed);
    c = 0.; B = B0; d = 0           # half: the even bins of each larger input spectrum are taken from the size below (his 4.1), about half the forward FFT saved
    while d < N: P = min(2, -(-(N - d) // B)); c += F(B) * (.75 if half and B > B0 else 1) + mac(B) * P; d += P * B; B *= 2
    return c
print("2 2^20 taps at 705.6 kHz, flops per output (GFLOP/s per channel)")
for B0 in (64, 256, 1024, 4096):
    H = 2 * B0; z, zt = best(B0, 0)(H, -1); o, ot = best(B0, B0)(0, -1); g = doubling(B0); h = doubling(B0, True)
    f = lambda v: f"{v:8.1f} ({v*FS/1e9:.3f})"
    print(f"   B0 = {B0:5d}: optimum, delay B0 {f(o)} | doubling from tap 0 (delay 2 B0) {f(g)}, with half-size spectra reused {f(h)} | zero delay: direct {H} taps {f(2*H)} + optimum {f(z)} = {f(2*H+z)}  " + " ".join(f"{p}x{b}" for p, b in zt))
print("3 untapered giant FFT, 44.1 -> 48 kHz, 13.65 s, 15 kHz tone switched on at 2 s and off at 6 s")
Fi, P, Q = 44100, 160, 147; L = Q * 4096; M = L * P // Q
n = np.arange(L); x = np.sin(2 * np.pi * 15000 * n / Fi) * ((n >= 2 * Fi) & (n < 6 * Fi))
X = np.fft.rfft(x); Y = np.zeros(M // 2 + 1, complex); Y[:L // 2 + 1] = X; Y[L // 2] *= .5; y = np.fft.irfft(Y, M) * M / L
db = lambda v: 20 * np.log10(np.max(np.abs(v)) + 1e-300)
a, b = 2 * Fi, 6 * Fi; xs = x[a:b]; ns = np.arange(a, b)
for lab, t0 in (("1-3 ms after the start of the tone", 2.001), ("5-7 ms", 2.005), ("100-102 ms", 2.1), ("500-502 ms", 2.5), ("middle, 4 s", 4.), ("0-2 ms from the start of the file", 0.), ("last 2 ms of the file", 13.651)):
    m = np.arange(int(np.ceil(t0 * 48000)), min(int(t0 * 48000) + 96, M)); t = m * Q / P
    s = np.array([np.dot(xs, np.sinc(u - ns)) for u in t]); ideal = np.sin(2 * np.pi * 15000 * m / 48000) * ((m >= 96000) & (m < 288000))
    print(f"   {lab:36s} giant FFT - tone {db(y[m]-ideal):7.1f} dB   plain sinc - tone {db(s-ideal):7.1f} dB   giant FFT - plain sinc {db(y[m]-s):7.1f} dB")
