# SPDX-License-Identifier: MIT
"""topic 15: index order against outer-taps-first at 65,537 and 1,048,577 taps, x16 (fragments P24, P30), computed here.
Exact reference: the same binary64 taps and inputs summed in integers (fractions of 2^-B). numpy cumsum is a strictly serial sum.
Usage: python3 order_1m.py"""
import numpy as np, math
L = 16
def exact(h, x):
    """sum h x exactly: 53-bit integer mantissas, Python integers"""
    mh, eh = np.frexp(h); mx, ex = np.frexp(x); a = (mh * 2. ** 53).astype(np.int64).astype(object); b = (mx * 2. ** 53).astype(np.int64).astype(object)
    s = eh + ex + 400; return int(np.sum((a * b) << np.maximum(s, 0).astype(object))), 506      # value = int * 2^-506; terms under 2^-400 vanish in the h==0 taps only
dB = lambda v: 20 * math.log10(v)
for N in (65537, 1048577):
    c = (N - 1) // 2; beta = 36.03125; res = {"index": [], "outer": [], "fsum": []}
    rng = np.random.default_rng(17)
    for ph in (1, 5, 8, 13):
        k = np.arange(-((c + ph) // L), (c - ph) // L + 1); n = k * L + ph
        h = np.sin(np.pi * ph / L) * np.where(k % 2, -1., 1.) / (np.pi * n / L) * np.i0(beta * np.sqrt(1 - (n / c) ** 2)) / np.i0(beta)
        order = np.argsort(-np.abs(n), kind="stable")
        for f in (20., 50., 997., 7919., 15013., 20011., 23000.):
            for p in rng.random(4):
                x = np.cos(2 * np.pi * (f / 48000 * -k + p)); y = h * x                   # products rounded once, as without FMA
                ex, sh = exact(h, x)
                for nm, v in (("index", np.cumsum(y)[-1]), ("outer", np.cumsum(y[order])[-1]), ("fsum", math.fsum(y))):
                    m, e = math.frexp(float(v)); iv = int(m * 2 ** 53) << (e - 53 + sh); res[nm].append((iv - ex) / 2 ** sh if abs(iv - ex) < 2 ** 1000 else 0)
    print("%8d taps, 112 sums of full-scale tones 20 Hz to 23 kHz, arithmetic error only: " % N + ";  ".join("%s peak %.2e (%.1f dBFS), rms %.1f" % (a, max(map(abs, v)), dB(max(map(abs, v))), dB(math.sqrt(sum(q * q for q in v) / len(v)))) for a, v in res.items()), flush=True)
print("reported (P30): index order peak 5.09e-14, outer first 2.81e-16")
