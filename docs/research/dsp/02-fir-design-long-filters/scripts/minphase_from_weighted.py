# SPDX-License-Identifier: MIT
"""How much shorter can a minimum-phase filter be?  Reads the weighted quadruple-precision designs (topic 02, computed here).
Each is a Type I amplitude R of N' = 2N-1 taps, 1 +- dp in the passband and +-ds in the stopband.  R + ds >= 0 is |H|^2 of
a minimum-phase H of N taps (spectral factor), with stopband sqrt(2 ds) and passband deviation about dp/2
(ds is negligible against dp in these designs).  Compared with the length of a linear-phase minimax filter of the same two ripples (theorem;
geometric mean, without the small prefactor bonus, so the saving is slightly overstated for unequal ripples).
Usage: python3 minphase_from_weighted.py out/remez_weighted_q.out     (standard library only)"""
import math
import re
import sys


def dmin(A):
    lo, hi = 1.0, 60.0
    for _ in range(80):
        d = (lo + hi) / 2
        lo, hi = (d, hi) if 10 * math.pi / math.log(10) * d + 10 * math.log10(d) + 20 * math.log10(math.pi) < A else (lo, d)
    return lo


assert abs(dmin(200) - 13.111) < 2e-3 and abs(dmin(100) - 6.029) < 2e-3
print("# D' of |H|^2 | min-phase stop dB, pass dB | D of H | linear-phase D at the mean depth | ratio   (rows with |stop - pass| < 8 dB)")
for N1, D1, K, As, Ap in re.findall(r"N=\s*(\d+) D=\s*(\S+) K=(\S+) As=\s*(\S+) Ap=\s*(\S+)", open(sys.argv[1]).read()):
    N1, D1, As, Ap = int(N1), float(D1), float(As), float(Ap)
    ds, dp = 10 ** (-As / 20), 10 ** (-Ap / 20)
    s, p = -10 * math.log10(2 * ds), -20 * math.log10(dp / 2)
    if abs(s - p) < 8:
        d = D1 * ((N1 + 1) / 2) / N1
        print(f"  {D1:5.1f}  K={K}  {s:7.2f} {p:7.2f}   {d:6.3f}   {dmin((s + p) / 2):6.3f}   {d / dmin((s + p) / 2):.3f}")
