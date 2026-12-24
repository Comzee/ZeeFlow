# SPDX-License-Identifier: MIT
"""Coefficients of the two shapers in ../../our-own-design-recipe.md, and a sample-by-sample check of each at 24 bits.
order 4: least total noise at -48 dB in band (problem P3 of optimal_ntf.py); order 7: least in-band noise at 10 dB
of total noise (P2). Printed as cascaded sections (b1 b2 a1 a2): NTF(z) = prod (1 + b1/z + b2/z^2) / (1 + a1/z + a2/z^2).
The loop, per sample (x in LSB, d = TPDF in +-1 LSB, s1/s2 = the sections' states):
    v = x + sum(s1);  q = round_half_even(v + d);  u = q - v
    for each section:  y = u + s1;  s1 = b1*u - a1*y + s2;  s2 = b2*u - a2*y;  u = y
The check runs only the printed decimal coefficients. It shapes a 997 Hz tone at -16 dBFS and measures q - x.
Usage: python3 shaper_recipe.py   (about a minute)"""
import math
import numpy as np
from optimal_ntf import FS, dB, l1, solve, unpack

NS = 1 << 20


def sections(p, N):
    th, dc, ab = unpack(p, N)
    th = sorted(th)
    pairs = sorted((s for s in ab if s[1] is not None), key=lambda s: -s[1])
    out = [(-2 * math.cos(t), 1.0, a, b) for t, (a, b) in zip(th[::-1], pairs)]
    return out + [(-1.0, 0.0, a, 0.0) for a, b in ab if b is None]


def run(sec, x, d):
    st = [[0.0, 0.0, *s] for s in sec]
    q = np.empty(len(x))
    for n, (xn, dn) in enumerate(zip(x.tolist(), d.tolist())):
        v = xn
        for s in st:
            v += s[0]
        w = round(v + dn)                   # Python rounds half to even
        q[n] = w
        u = w - v
        for s in st:
            y = u + s[0]
            s[0] = s[2] * u - s[4] * y + s[1]
            s[1] = s[3] * u - s[5] * y
            u = y
    return q


def main():
    rng = np.random.default_rng(1)
    d = rng.random(NS) + rng.random(NS) - 1
    x = (2 ** 23 - 33) * 10 ** (-16 / 20) * np.sin(2 * np.pi * 997 / FS * np.arange(NS))
    M = 1 << 17
    win = np.kaiser(M, 30)
    f = np.arange(M // 2 + 1) * FS / M
    for N, kind, val in ((4, "P3", -48.01), (7, "P2", 10.0)):
        J, P, G, p = solve(N, kind, val)
        sec = [tuple(float(f"{c:.17g}") for c in s) for s in sections(p, N)]
        h1 = l1(p, N)
        print(f"order {N}: J {J:.2f} dB, P {P:.2f} dB, G {G:.2f} dB, sum|h| {h1:.2f}, worst-case error {1.5 * h1:.1f} LSB")
        for s in sec:
            print("    " + "  ".join(f"{c:.17g}" for c in s))
        print("    largest pole radius " + f"{max(abs(r) for s in sec for r in np.roots([1, s[2], s[3]])):.4f}")
        e = run(sec, x, d) - x
        psd = np.mean([np.abs(np.fft.rfft(win * e[k:k + M])) ** 2 for k in range(M // 2, NS - M + 1, M // 2)], axis=0)
        psd *= 2 / (np.sum(win ** 2) * FS)                      # LSB^2 per Hz
        ref = 0.25 / (FS / 2)                                   # the plain dithered quantiser
        band = (f > 10) & (f <= 20000)
        inband = np.mean(psd[band])
        fs_db = dB(inband * 20000 / (2 ** 23) ** 2 * 2)         # against a full-scale sine
        print(f"    run: in band {dB(inband / ref):.2f} dB = {fs_db:.1f} dBFS, total {dB(np.mean(e ** 2) / 0.25):.2f} dB, "
              f"largest error {np.abs(e).max():.1f} LSB", flush=True)


if __name__ == "__main__":
    main()
