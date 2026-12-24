# SPDX-License-Identifier: MIT
"""How many boxes are needed, what the droop is, and how long the droop filter must be.  Prints the tables quoted in docs/dsp/dsd-oversampling.md."""
import numpy as np, sys
from numpy.polynomial import polynomial as P
from comb import *
import mpmath as mp

def worst_image(up, order, band, n=4001):
    f = np.linspace(-band, band, n); w = 0
    for k in range(1, min(up // 2, 40) + 1):
        w = max(w, np.max(np.abs(comb_gain(k + f, up, order, band) )))
    return db(w)

print("A. law: worst image = N*20log10((1-b)/b) + 6.02(N-1) dB, against the exact response (up = 128)")
print("   b = content edge / input rate; 1/32 is a source at 16x, 1/16 at 8x, 1/8 at 4x, 1/4 at 2x")
for band in (1/128, 1/64, 1/32, 1/16, 1/8, 1/4):
    row = []
    for N in range(3, 24, 2):
        law = -(N * 20 * np.log10((1 - band) / band) + 20 * np.log10(2) * (N - 1))
        got = worst_image(128, N, band)
        row.append((N, law, got))
        if law < -330: break
    print(f"  b=1/{int(1/band):<4d}", "  ".join(f"N={N}: {l:.1f}/{g:.1f}" for N, l, g in row))

print("\nB. zeros all at k*Fi (plain comb) against zeros spread over the band, up = 128")
for band, N in ((1/32, 9), (1/16, 11), (1/8, 15), (1/4, 21)):
    f = np.linspace(-band, band, 4001)
    plain = max(np.max(np.abs(box_gain(k + f, 128, 0.0))) ** N for k in range(1, 40))
    print(f"  b=1/{int(1/band):<3d} N={N}: plain {db(plain):.1f} dB, spread {worst_image(128, N, band):.1f} dB")

print("\nC. droop filter: half length against the peak deviation of the product over the band (40 digits), and its largest gain outside")
mp.mp.dps = 40
def mp_comb(f, up, N, band):
    g = mp.mpf(1)
    for j in range(1, N + 1):
        w = mp.mpf(band) * mp.cos((2*j-1) * mp.pi / (2*N))
        def box(v):
            a = mp.pi * v
            return mp.mpf(1) if abs(mp.sin(a / up)) < mp.mpf(10) ** -35 else mp.sin(a) / (up * mp.sin(a / up))
        g *= box(f - w) / box(-w)
    return g
def mp_fit(half, up, N, band):
    lo = mp.cos(2 * mp.pi * mp.mpf(band))
    xs = [(1 + lo) / 2 + (1 - lo) / 2 * mp.cos((2*i+1) * mp.pi / (2*half+2)) for i in range(half + 1)]
    ys = [1 / mp_comb(mp.acos(x) / (2 * mp.pi), up, N, band) for x in xs]
    # Newton divided differences
    c = ys[:]
    for k in range(1, half + 1):
        for i in range(half, k - 1, -1): c[i] = (c[i] - c[i-1]) / (xs[i] - xs[i-k])
    def ev(x):
        r = c[-1]
        for i in range(half - 1, -1, -1): r = r * (x - xs[i]) + c[i]
        return r
    d = ev(mp.mpf(1))
    return lambda x: ev(x) / d
for band, N in ((1/32, 9), (1/16, 11), (1/8, 15), (1/4, 21)):
    droop = mp_comb(mp.mpf(band), 128, N, band)
    out = []
    for half in range(1, 15):
        p = mp_fit(half, 128, N, band)
        dev = max(abs(p(mp.cos(2*mp.pi*f)) * mp_comb(f, 128, N, band) - 1) for f in [mp.mpf(band) * i / 60 for i in range(61)])
        rip = 20 * mp.log10(1 + dev)
        peak = max(abs(p(mp.cos(2*mp.pi*f)) * mp_comb(f, 128, N, band)) for f in [mp.mpf(i) / 200 for i in range(101)])
        out.append(f"{half}: {mp.nstr(rip, 2)} dB (max {mp.nstr(peak, 5)}, P(pi) {mp.nstr(abs(p(mp.mpf(-1))), 3)})")
        if rip < 1e-12: break
    print(f"  b=1/{int(1/band)} N={N} droop at band edge {mp.nstr(20*mp.log10(droop), 5)} dB")
    for o in out: print("     half", o)
