#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Goodwin, Quevedo, McGrath 2003 (J. AES 51(3)) section 7, repeated, and the question it raises: is its look-ahead gain an
overload effect?  Script for frontier-quantisation.md section 3.

True moving horizon: at each sample minimise sum_{j<N} (e+d)^2, e = H(a-u), over u in a finite level set, apply the first choice.
H = (1 + .91 z^-1)/(1 - 1.335 z^-1 + .664 z^-2) (their F; the .644 printed in their H does not follow from F).
Tree search over the 8 levels nearest to the target at each node (exhaustive for 3 bits).
Part 1: their test: white uniform input filling the whole range +-1/2 LSB, 1000 samples; mean of e^2 in LSB^2 (Figs. 12, 13).
Part 2: the same with the input range shrunk, so that the horizon-1 loop does not overload.
Part 3: Adhikari et al. 2024 Fig. 10: levels 0..15, 3 Hz sine, several amplitudes.
References: 1/12 = 0.083 (rounding loop, no overload), 1/(2 pi e) = 0.0585 (sphere bound), 1/4 (with TPDF dither).
Run: python3 goodwin_mhoq.py
"""
import numpy as np

def mhoq(a, lev, N, d=None):
    n = len(a); d = np.zeros(n) if d is None else d
    lev = np.sort(np.asarray(lev, float)); L = len(lev); K = min(8, L)
    v1 = e1 = e2 = 0.0; E = np.empty(n); clip = 0
    for k in range(n):
        V, E1, E2 = np.array([v1]), np.array([e1]), np.array([e2]); cost = np.zeros(1); first = None
        for j in range(min(N, n - k)):
            s = .91 * V + 1.335 * E1 - .664 * E2                       # e if a = u
            t = a[k + j] + s + d[k + j]                                # u that makes e + d = 0
            lo = np.clip(np.round(t - lev[0]).astype(int) - K // 2, 0, L - K)
            u = lev[lo[:, None] + np.arange(K)]
            v = a[k + j] - u; e = v + s[:, None]
            cost = (cost[:, None] + (e + d[k + j]) ** 2).ravel()
            first = u.ravel() if first is None else np.repeat(first, K)
            E2 = np.repeat(E1, K); E1 = e.ravel(); V = v.ravel()
        u0 = first[np.argmin(cost)]
        s0 = .91 * v1 + 1.335 * e1 - .664 * e2; t0 = a[k] + s0 + d[k]
        clip += (t0 < lev[0] - .5) or (t0 > lev[-1] + .5)
        v1 = a[k] - u0; e = v1 + s0; e2, e1 = e1, e; E[k] = e
    return E, clip / n

def direct(a, lev, d):
    u = np.clip(np.round(a + d), lev[0], lev[-1]); v = a - u; e = np.zeros(len(a)); v1 = e1 = e2 = 0.
    for k in range(len(a)):
        e[k] = v[k] + .91 * v1 + 1.335 * e1 - .664 * e2; v1, e2, e1 = v[k], e1, e[k]
    return e

def table(shrink, dith, runs=4, T=1000):
    for B in (3, 4, 5):
        h = 2 ** (B - 1); lev = np.arange(-h, h); r = []
        for N in range(5):
            q = []; c = []
            for s in range(runs):
                g = np.random.default_rng(100 * B + s)
                a = g.uniform(-h - .5 + shrink, h - .5 - shrink, T)
                d = g.uniform(-.5, .5, T) + g.uniform(-.5, .5, T) if dith else np.zeros(T)
                if N == 0: q.append(np.mean(direct(a, lev, d) ** 2)); c.append(0)
                else:
                    e, cl = mhoq(a, lev, N, d); q.append(np.mean(e ** 2)); c.append(cl)
            r.append((np.mean(q), np.mean(c)))
        print(f"  {B} bit  " + "  ".join(f"N={i}: {x[0]:7.3f}" for i, x in enumerate(r)) +
              f"   gain N=1->4 {10*np.log10(r[1][0]/r[4][0]):5.2f} dB; loop input outside the levels at N=1: {100*r[1][1]:.0f} %", flush=True)

print("Part 1, full-range white input, no dither (paper Fig. 12, read off: 3 bit 1.6 .9 .22 .15 .13; 4 bit 1.27 .85 .16 .12 .11; 5 bit 1.33 .49 .13 .11 .10)")
table(0.0, False)
print("Part 1, full-range white input, TPDF dither (paper Fig. 13, read off: 3 bit 3.7 2.05 .42 .28 .25; 4 bit 3.9 2.85 .6 .3 .28; 5 bit 4.3 2.25 1.3 .3 .25)")
table(0.0, True)
print("Part 2, input range reduced by 2 LSB at each end, no dither"); 
for B in (4, 5):
    h = 2 ** (B - 1); lev = np.arange(-h, h); out = []
    for N in (1, 2, 3, 4):
        z = [mhoq(np.random.default_rng(7 + s).uniform(-h + 2, h - 3, 1000), lev, N) for s in range(4)]
        out.append((np.mean([np.mean(e ** 2) for e, _ in z]), np.mean([c for _, c in z])))
    print(f"  {B} bit  " + "  ".join(f"N={i+1}: {x[0]:7.4f}" for i, x in enumerate(out)) + f"   gain N=1->4 {10*np.log10(out[0][0]/out[3][0]):5.2f} dB; outside {100*out[0][1]:.1f} %", flush=True)
print("Part 3, levels 0..15, sine about 7.5, 3 Hz at 44.1 kHz, one period; mean e^2 in dB re 1/12 LSB^2")
t = np.arange(14700) / 44100.
for A in (8.0, 7.75, 7.5, 7.25, 7.0, 6.0, 5.0):
    a = 7.5 + A * np.sin(2 * np.pi * 3 * t); o = []
    for N in (1, 2, 3):
        e, c = mhoq(a, np.arange(16), N); o.append((10 * np.log10(12 * np.mean(e[100:] ** 2)), c))
    print(f"  A = {A:4.2f}  " + "  ".join(f"N={i+1}: {x[0]:6.2f}" for i, x in enumerate(o)) + f"   gain N=1->3 {o[0][0]-o[2][0]:5.2f} dB; outside at N=1 {100*o[0][1]:.1f} %", flush=True)
