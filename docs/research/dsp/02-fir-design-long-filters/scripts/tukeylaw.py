# SPDX-License-Identifier: MIT
"""Tukey (cosine-tapered) windows as sinc windows: half-transition b(A) in bins, large-N law (topic 02, computed here).
Motivated by the public description of Chord's WTA as 'a rectangular window with cosine tapers' (GoldenSound) and by
Watts' own transition figures (rectangular 'some 6 kHz', Kaiser '3 Hz', WTA '12 Hz', corner to -100 dB, 1M taps).
Usage: python3 tukeylaw.py"""
import numpy as np
from scipy.signal import windows as sw
import sys
sys.argv = [sys.argv[0], "16384", "32"]
import winlaw as W

AS = [60, 80, 100, 120, 140, 160]
print("# Tukey r: half-transition b(A) = D/2 in bins (cutoff to error delta); M=16384, P=32 (b up to ~3700)")
print("# r      " + "".join(f"{A:>9d}" for A in AS))
for r in (0.0, 0.01, 0.02, 0.05, 0.1, 0.2, 0.3, 0.5, 0.75, 1.0):
    w = sw.tukey(W.M + 1, r) if r > 0 else np.ones(W.M + 1)
    b, T = W.tail(w)
    row = []
    for A in AS:
        d = 10 ** (-A / 20)
        bad = np.nonzero(np.abs(T) > d)[0]
        i = bad[-1]
        row.append(b[i + 1] if b[i] < 0.45 * b[-1] else np.inf)
    print(f"{r:5.2f}  " + "".join(f"{v:9.2f}" for v in row))
# analytic rectangular law: T(b) = 1/2 - Si(pi b)/pi, envelope 1/(pi^2 b)
for A in AS:
    print(f"  rectangular analytic envelope b = 10^(A/20)/pi^2 at A={A}: {10**(A/20)/np.pi**2:10.1f} bins")
