# SPDX-License-Identifier: MIT
"""topic 15: phase-accumulator drift checked with exact rationals (computed here); why it is steady, and how it varies with frequency.
Usage: python3 drift_check.py"""
from fractions import Fraction as F
import numpy as np, math
FS = 705600.0
def drift(f, n):
    """rounding errors of p += f (mod 1), each exact by TwoSum; no other operation rounds"""
    p = 0.0; e = 0.0
    for _ in range(n):
        s = p + f; v = s - p; e += (f - v) + (p - (s - v)); p = s - 1 if s >= 1 else s
    return p, -e
f = 997 / FS; n = 200000; p, e = drift(f, n); ex = F(p) - (F(f) * n) % 1
print("997 Hz, %d steps: error by exact rationals %.4e cycles, by summed TwoSum errors %.4e; per step %.3e" % (n, float(ex), e, e / n))
print("steady rate: %.3e cycles per step x 2.54016e9 steps = %.2e cycles -> %.1f dB after an hour (drift.c: -133.2)" % (e / n, e / n * 2.54016e9, 20 * math.log10(2 * math.pi * abs(e / n) * 2.54016e9)))
r = []
for hz in (50, 100, 440, 1000, 3000, 5000, 7000, 10000, 12345, 15000, 19000, 20000):
    _, a = drift(hz / FS, 60000); _, b = drift(hz / FS, 120000); r.append((hz, (b - a) / 60000))
print("one hour at 705.6 kHz, from the rate over 60,000 steps: " + ", ".join("%d Hz %s" % (h, "exact" if v == 0 else "%.0f dB" % (20 * math.log10(2 * math.pi * abs(v) * 2.54016e9))) for h, v in r))
print("bound: half an ulp per step, 2^-54 cycles, for an hour: %.0f dB; a random walk of the same size would give about %.0f dB" % (20 * math.log10(2 * math.pi * 2 ** -54 * 2.54e9), 20 * math.log10(2 * math.pi * 2 ** -54 / math.sqrt(3) * math.sqrt(2.54e9) * .6)))
