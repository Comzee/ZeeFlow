# SPDX-License-Identifier: MIT
"""topic 15: what the SAME reconstruction reads with one, two, three and four binary64 words per number (computed here).
Input and output rounded to K words (x0 = RN(x), x1 = RN(x - x0), ...), taps and sums exact, x16 Kaiser sinc of 60,033 taps (own error about -1014 dB; 80,065 taps for
K = 4), signals of one to five tones scaled to the level implied by the scorecard: rms -665.30 + 651.27 = -14.03 dBFS.   Usage: python3 words_ladder.py"""
from mpmath import mp, mpf, besseli, sqrt, sin, cos, pi, log10
import random
mp.prec = 420; random.seed(17); L, EDGE, MO = 16, mpf("0.9809"), 16
dB = lambda v: float(20 * log10(v)); rms = lambda e: sqrt(sum(x * x for x in e) / len(e))
psum = lambda *a: float(10 * log10(sum(mpf(10) ** (mpf(v) / 10) for v in a)))
print("from the scorecard: -668.19 (input words) and -668.44 (output words) add in power to %.2f (shown: -665.30); signal rms %.2f dBFS" % (psum(-668.19, -668.44), -665.30 + 651.27))
def words(x, K):
    s = mpf(0)
    for _ in range(K): s += mpf(float(x - s))                      # float() rounds to nearest
    return s
def kernel(N):
    c = (N - 1) // 2; b = pi * N * (1 - EDGE) / L / 2; i0 = besseli(0, b); H = {}
    for ph in (1, 5, 8, 13):
        s = sin(pi * mpf(ph) / L)
        H[ph] = [(k, (-1) ** k * s * L / (pi * (k * L + ph)) * besseli(0, b * sqrt(1 - (mpf(k * L + ph) / c) ** 2)) / i0) for k in range(-((c + ph) // L), (c - ph) // L + 1)]
    return H
SIG = []
for n in (1, 2, 3, 5, 5, 5):
    a = [mpf(random.uniform(.3, 1)) for _ in range(n)]; g = mpf(10) ** (mpf("-14.03") / 20) / sqrt(sum(v * v for v in a) / 2)
    SIG.append([(mpf(random.uniform(200, 23500)) / 48000, v * g, mpf(random.random())) for v in a])
val = lambda S, t: sum(a * cos(2 * pi * (f * t + p)) for f, a, p in S)
res = {}
for N, Ks in ((60033, (1, 2, 3)), (80065, (4,))):
    H = kernel(N); R = max(-l[0][0] for l in H.values()) + 2
    for S in SIG:
        X = [val(S, k) for k in range(-R, MO + R)]; W = {K: [words(x, K) for x in X] for K in Ks}
        for ph, l in H.items():
            for m in range(MO):
                r = val(S, m + mpf(ph) / L); f = sum(h * X[m - k + R] for k, h in l); res.setdefault(("filter", N), []).append(f - r)
                for K in Ks:
                    i = sum(h * W[K][m - k + R] for k, h in l); o = words(i, K)
                    for key, v in (("in", i - f), ("out", o - i), ("tot", o - r)): res.setdefault((key, K), []).append(v)
print("%-28s %14s %15s %12s %14s" % ("words of binary64", "input rounding", "output rounding", "total rms", "worst sample"))
for K, name in ((1, "1  binary64"), (2, "2  double-double"), (3, "3  triple-double"), (4, "4  quad-double")):
    t = res[("tot", K)]; print("%-28s %14.1f %15.1f %12.1f %14.1f" % (name, dB(rms(res[("in", K)])), dB(rms(res[("out", K)])), dB(rms(t)), dB(max(map(abs, t)))))
print("filter alone: 60,033 taps %.1f, 80,065 taps %.1f dBFS" % (dB(rms(res[("filter", 60033)])), dB(rms(res[("filter", 80065)]))))
print("shown on the scorecard: input -668.19, output -668.44, total -665.30.  One more word lowers it by 54 x 6.0206 = %.1f dB: -665.30 -> %.1f" % (54 * 6.0206, -665.30 - 54 * 6.0206))
P = (33554433 - 1) // 16
print("taps 'stored' at -766.44: as fixed point over %d taps per phase at -14.03 dBFS rms that is F = %.1f fraction bits" % (P, (766.44 - 10.79 - 14.03 + float(10 * log10(P))) / 6.0206))
for A in (886., 900.56): 
    D = (A - 3.92 - 18) / 13.6438; print("a filter at about -%.0f dB: D = %.1f; at 33,554,433 taps the transition is %.2f Hz each side of Nyquist" % (A, D, D * 768000 / 33554433 / 2))
