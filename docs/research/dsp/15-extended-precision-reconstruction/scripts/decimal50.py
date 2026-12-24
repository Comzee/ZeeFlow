# SPDX-License-Identifier: MIT
"""topic 15: what '50 decimal digits' gives in Python's decimal module (computed here): 60,033 taps, x16, five tones, against 90 digits.
Usage: python3 decimal50.py"""
from decimal import Decimal as D, getcontext, localcontext
from mpmath import mp, mpf, besseli, sqrt, sin, cos, pi, log10, nstr
import math, random
mp.dps = 100; random.seed(17); N, L, e = 60033, 16, .9809
beta = pi * mpf(N) * (1 - mpf(e)) / L / 2; c = (N - 1) // 2; i0 = besseli(0, beta)
T = [(mpf(f) / 48000, mpf(random.random())) for f in (1000, 7919, 15013, 20011, e * 24000)]
d = lambda v: D(nstr(v, 95)); err = {}
for ph in (1, 5, 8, 13):
    ks = list(range(-((c + ph) // L), (c - ph) // L + 1)); s = sin(pi * mpf(ph) / L)
    H = [d((-1) ** k * s * L / (pi * (k * L + ph)) * besseli(0, beta * sqrt(1 - (mpf(k * L + ph) / c) ** 2)) / i0) for k in ks]
    for m in range(8):
        X = [sum(cos(2 * pi * (f * (m - k) + p)) for f, p in T) / 5 for k in ks] if m == 0 else [sum(cos(2 * pi * (f * (m - ks[0]) + p)) for f, p in T) / 5] + X[:-1]
        if m == 0: Xd = [d(v) for v in X]
        else: Xd = [d(X[0])] + Xd[:-1]
        ref = d(sum(cos(2 * pi * (f * (m + mpf(ph) / L) + p)) for f, p in T) / 5)
        for name, order in (("index order", range(len(ks))), ("outer taps first", sorted(range(len(ks)), key=lambda i: -abs(ks[i])))):
            with localcontext() as ctx:
                ctx.prec = 50; a = D(0)
                for i in order: a += (+H[i]) * (+Xd[i])
                ctx.prec = 95; err.setdefault(name, []).append(float(abs(a - ref) * D(10) ** 49))
for n, v in err.items(): print("decimal, 50 digits, %-17s error against the analytic waveform: rms %8.1f dBFS, largest %8.1f" % (n, 20 * math.log10(math.sqrt(sum(q * q for q in v) / len(v))) - 980, 20 * math.log10(max(v)) - 980))
