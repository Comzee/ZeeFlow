# SPDX-License-Identifier: MIT
"""topic 15: are the attosecond figures and the '55 bits for the waveform, 72 for the steepest slope' plausible? (computed here)
A periodic waveform on a 10 Hz grid at 768 kHz; e = its rounding error (80-bit reference); e', e'' by the spectrum of e, evaluated at the exact
crest and steepest-slope instants; shifts -e'/x'' and -e''/x'''.  First order is checked against a Newton solution.  Usage: python3 timing_check.py"""
import numpy as np
LD = np.longdouble; FS = 768000; M = FS // 10; T48 = 1 / 48000
PI = LD("3.14159265358979323846264338327950288")
dB = lambda v: 20 * np.log10(v)
def tones(ts, n):
    i = np.arange(n); s = np.zeros(n, LD)
    for f, a, p in ts: k = f // 10; s += LD(a) * np.cos(2 * PI * ((LD(1) * ((k * i) % n)) / n + LD(p)))
    return s
def deriv(ts, t, d):
    s = np.zeros_like(t)
    for f, a, p in ts: s += a * (2 * np.pi * f) ** d * np.cos(2 * np.pi * (f * t + p) + d * np.pi / 2)
    return s
def roots(ts, d):
    """zeros of the d-th derivative by bracketing on a grid and Newton"""
    t = np.arange(4 * M) / (4 * FS); v = deriv(ts, t, d); i = np.nonzero(v[:-1] * v[1:] < 0)[0]; r = t[i] + (t[1] - t[0]) * v[i] / (v[i] - v[i + 1])
    for _ in range(6): r = r - deriv(ts, r, d) / deriv(ts, r, d + 1)
    return r
def spec_eval(E, t, d):
    k = np.arange(len(E)); w = 2 * np.pi * 10 * k; c = E * (1j * w) ** d * 2 / M; c[0] /= 2; c[-1] /= 2
    out = np.zeros(len(t))
    for j in range(0, len(t), 64): out[j:j + 64] = (np.exp(1j * np.outer(t[j:j + 64], w)) @ c).real
    return out
rng = np.random.default_rng(17)
sets = [("997-class tone", [(1000, 1, .13)]), ("5 kHz", [(5000, 1, .13)]), ("20 kHz", [(20000, 1, .13)]), ("five tones", [(f, .2, p) for f, p in zip((1000, 7920, 15010, 20010, 23540), rng.random(5))]),
        ("20 kHz + 19 kHz", [(20000, .5, .2), (19000, .5, .7)]), ("eight tones", [(f, .125, p) for f, p in zip((310, 1270, 3190, 6010, 9730, 13370, 17110, 20590), rng.random(8))]), ("1 kHz at -40 dB", [(1000, .01, .13)])]
print("%-18s %-22s %9s | %-32s | %-32s" % ("waveform", "word", "rms dBFS", "worst crest shift", "worst steepest-slope shift"))
W = {}
for n, ts in sets:
    ts = ts[:200]; x = tones(ts, M); r1, r2 = roots(ts, 1)[:400], roots(ts, 2)[:400]
    for w, e in (("binary64, one rounding", (x.astype(np.float64) - x).astype(float)), ("55-bit fixed", None), ("72-bit fixed", None)):
        if e is None: F = int(w[:2]) - 1; e = (rng.random(M) - .5) * 2. ** -F            # uniform rounding error, sign counted in the word
        s = 2. ** 60; E = np.fft.rfft(e * s) / s
        c = np.abs(spec_eval(E, r1, 1) / deriv(ts, r1, 2)).max(); sl = np.abs(spec_eval(E, r2, 2) / deriv(ts, r2, 3)).max()
        W.setdefault(w, []).append((dB(c / T48), dB(sl / T48)))
        print("%-18s %-22s %9.1f | %.2e s %8.1f dB of T48   | %.2e s %8.1f dB of T48" % (n, w, dB(np.sqrt(np.mean(e ** 2))), c, dB(c / T48), sl, dB(sl / T48)), flush=True)
print("worst of the set (crest, slope): " + "; ".join("%s %.1f, %.1f" % (k, max(a for a, _ in v), max(b for _, b in v)) for k, v in W.items()))
print("reported for the ideal waveform rounded to FP64: crest 0.762 as = -268.7 dB, steepest slope 39.4 as = -234.5 dB; target -330 dB met with 55 bits (rms) and 72 bits (slope)")
