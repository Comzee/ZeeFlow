# SPDX-License-Identifier: MIT
"""topic 15: the author's scorecard (33,554,433 taps, x16, 48 -> 768 kHz) tested (computed here).  Usage: python3 scorecard_check.py"""
import math, random, numpy as np
from mpmath import mp, mpf, besseli, sqrt, sin, cos, pi, log10, floor
mp.prec = 640; random.seed(5); L = 16; N0 = 33554433; P0 = (N0 - 1) // L; X = -665.30 + 651.27; b = 20 * math.log10(2)
dB = lambda v: float(20 * log10(v)) if v else -math.inf
rms = lambda e: sqrt(sum(x * x for x in e) / len(e))
law = lambda D: -(20 * math.log10(math.e) * math.pi * D / 2 + 10 * math.log10(D) + 20 * math.log10(math.pi / 2))
def Dof(A):
    lo, hi = 1., 200.
    for _ in range(80): m = (lo + hi) / 2; lo, hi = (m, hi) if law(m) > A else (lo, m)
    return lo
print("1. formats, signal rms %.2f dBFS" % X)
print("   samples: binary128 rounds a FULL-SCALE sine to %.1f dBFS rms, one at %.2f dBFS rms to about %.1f; shown -668.19 / -668.44" % (-113 * b - 7.78, X, -340.2 - 60 * b))
print("   samples in fixed point: " + ", ".join("F=%d %.1f" % (F, -F * b - 10 * math.log10(12)) for F in (108, 109, 110, 111, 112)))
print("   taps in fixed point, %d per phase: " % P0 + ", ".join("F=%d %.1f" % (F, -F * b - 10 * math.log10(12) + 10 * math.log10(P0) + X) for F in (127, 128, 132, 133, 134)) + "; shown -766.44")
print("2. design term")
for A in (-886.5, -900.56, -914.6):
    D = Dof(A); t = 16 * D / N0
    print("   law %.1f dB: D %.2f beta %.1f; at 2^25+1 taps edge %.5f %% of Nyquist, %.2f Hz below 24 kHz; same depth at 98.09 %%: %d taps, at 20/22.05: %d" % (A, D, math.pi * D / 2, 100 * (1 - t), 24000 * t, 16 * D / .0191, 16 * D / (1 - 20 / 22.05)))
for n in (60033, 1048577, N0): print("   %9d taps at D = 64.4: edge %.4f %%, delay %.3f s" % (n, 100 * (1 - 16 * 64.4 / n), (n - 1) / 2 / 768000))
print("3. feasibility, one channel, 768,000 outputs/s, 1302 ns each")
print("   direct: %.2e tap products/s; binary64 at 0.079 ns: %.0f us per output = %.0f x too slow; 5 x 6 digits of 22 bits: %.1f ms" % (P0 * 768000, P0 * .079e-3, P0 * .079 / 1302, P0 * .079 * 30 / 1e6))
print("   22-bit digits: products of 2^42 x %d taps = 2^%.0f, so each sum must be cut into %d or more pieces of 2048" % (P0, 42 + math.log2(P0), P0 // 2048))
print("   distinct taps (symmetric) %d; bank at 128 bits: %.0f MB full, %.0f MB by symmetry" % ((N0 + 1) // 2, N0 * 16 / 1e6, (N0 + 1) / 2 * 16 / 1e6))
s1 = 1 + sum(1 / (math.pi * (k + .5)) * 2 for k in range(0, P0 // 2)) * 0; s1 = sum(2 / (math.pi * (k + .5)) * float(np.i0(101 * math.sqrt(1 - (k / (P0 / 2)) ** 2)) / np.i0(101.)) for k in range(0, P0 // 2, 1) if k < 400000)
need = 110 + 128 + math.log2(s1) + 1
print("   exact transform: largest sum |h| of a phase %.1f; result %.0f bits: %d primes of 30 bits or %d of 50; if time scales with primes, %d/3 of dsp-10's 21-26 ns = %.0f-%.0f ns per output (estimate; length 2^22 to 2^23, not run)" % (s1, need, math.ceil(need / 29.9), math.ceil(need / 49.9), math.ceil(need / 29.9), 21 * math.ceil(need / 29.9) / 3, 26 * math.ceil(need / 29.9) / 3))
print("4. the structure at small scale: 6,145 taps, D = 64.4, taps in 128 fraction bits, sums in 122-bit floating point")
N = 6145; c = N // 2; D = mpf("64.4"); be = pi * D / 2; edge = 1 - 16 * D / N; i0 = besseli(0, be); MO = 24; H = {}
for ph in (1, 4, 8, 11, 15):
    H[ph] = [(k, sin(pi * mpf(k * L + ph) / L) / (pi * mpf(k * L + ph) / L) * besseli(0, be * sqrt(1 - (mpf(k * L + ph) / c) ** 2)) / i0) for k in range(-((c + ph) // L), (c - ph) // L + 1)]
def words(x, K):
    s = mpf(0)
    for _ in range(K): s += mpf(float(x - s))
    return s
def rp(x, p):
    with mp.workprec(p): return +x
q = lambda x, F: floor(x * mpf(2) ** F + mpf(1) / 2) / mpf(2) ** F
fmts = {"two binary64 words": lambda x: words(x, 2), "binary128 (113 bits)": lambda x: rp(x, 113), "fixed point, F = 109": lambda x: q(x, 109)}
R = c // L + 2; T = {}
for sig in range(6):
    n = (1, 2, 3, 5, 5, 5)[sig]; a = [mpf(random.uniform(.3, 1)) for _ in range(n)]; g = mpf(10) ** (mpf(X) / 20) / sqrt(sum(v * v for v in a) / 2)
    S = [(mpf(random.uniform(.01, float(edge))) / 2, v * g, mpf(random.random())) for v in a]; val = lambda t: sum(A * cos(2 * pi * (f * t + p)) for f, A, p in S)
    x = [val(k) for k in range(-R, MO + R)]; xq = {n_: [f_(v) for v in x] for n_, f_ in fmts.items()}
    for ph, h in H.items():
        hq = [(k, q(v, 128)) for k, v in h]; order = sorted(hq, key=lambda t: -abs(t[0] * L + ph))
        for m in range(MO):
            r = val(m + mpf(ph) / L); y = sum(v * x[m - k + R] for k, v in h); yc = sum(v * x[m - k + R] for k, v in hq)
            T.setdefault("design", []).append(y - r); T.setdefault("taps", []).append(yc - y)
            for n_, f_ in fmts.items():
                z = xq[n_]; yi = sum(v * z[m - k + R] for k, v in hq)
                with mp.workprec(122):
                    s = mpf(0)
                    for k, v in hq: s += v * z[m - k + R]
                o = f_(s)
                for key, e in (("sums", s - yi), ("input", yi - yc), ("output", o - s), ("total", o - r)): T.setdefault((n_, key), []).append(e)
print("   design %.1f   taps %.1f   (scorecard -900.56, -766.44)" % (dB(rms(T["design"])), dB(rms(T["taps"]))))
for n_ in fmts: print("   samples in %-22s sums %.1f  input %.1f  output %.1f  TOTAL %.1f" % ((n_,) + tuple(dB(rms(T[(n_, k)])) for k in ("sums", "input", "output", "total"))))
print("   scorecard                         sums -733.92  input -668.19  output -668.44  TOTAL -665.30")
print("5. all-double Kaiser kernel, 4,097 taps, beta 36.03125, sine argument reduced: independent check of the -295 to -298 dB limit")
k = np.arange(-2048, 2049); mp.prec = 200; B = mpf("36.03125"); ib = besseli(0, B)
tr = [(mpf(1) if j == 0 else mpf(0) if j % 16 == 0 else sin(pi * mpf(int(j)) / 16) / (pi * mpf(int(j)) / 16)) * besseli(0, B * sqrt(1 - (mpf(int(j)) / 2048) ** 2)) / ib for j in k]
r = k % 32; sr = np.where(r % 16 == 0, 0., np.sin(np.pi * r / 16)); hd = np.where(k == 0, 1., sr / np.where(k == 0, 1, np.pi * k / 16)) * np.i0(36.03125 * np.sqrt(1 - (k / 2048) ** 2)) / np.i0(36.03125)
for nm, h in (("double throughout", hd), ("200 bits, rounded once", np.array([float(t) for t in tr]))):
    e = np.array([float(mpf(float(u)) - t) for u, t in zip(h, tr)]); E = np.abs(np.fft.rfft(e, 1 << 16)) / 16
    print("   %-24s tap-error spectrum: max %.1f dB, rms %.1f dB" % (nm, 20 * math.log10(E.max()), 10 * math.log10((E ** 2).mean())))
