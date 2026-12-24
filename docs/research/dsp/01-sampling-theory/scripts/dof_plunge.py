#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Degrees of freedom of time- and band-limited signals (computed here, topic 01).
Counts DPSS concentration eigenvalues lambda_k in (alpha, 1-alpha) and compares with the
Landau-Widom asymptotic (2/pi^2) ln((1-alpha)/alpha) ln(c), c = pi N W (Slepian's c).
Then extrapolates to a 3-minute track band-limited to 20 kHz.
Run: python3 dof_plunge.py"""
import numpy as np
from scipy.signal.windows import dpss

for N, NW in ((1000, 20), (2000, 50), (4000, 100)):
    K = int(2 * NW + 60)
    _, r = dpss(N, NW, Kmax=K, return_ratios=True)
    c = np.pi * NW
    for a in (1e-3, 1e-6, 1e-10):
        cnt = np.sum((r > a) & (r < 1 - a))
        lw = 2 / np.pi ** 2 * np.log((1 - a) / a) * np.log(2 * c)  # Landau-Widom: ln(2 pi W T) = ln(2c)
        print(f"N={N} 2NW={2*NW}: eigenvalues in ({a:g},1-{a:g}) = {cnt:3d}; Landau-Widom {lw:6.1f}; "
              f"count > 0.5 = {np.sum(r > 0.5)}")
W, T = 20000.0, 180.0
c = np.pi * W * T
for a in (1e-5, 1e-10, 1e-15):
    print(f"3-min track, W=20 kHz: 2WT = {2*W*T:.3e}; transition-region dimensions at alpha={a:g}: "
          f"{2/np.pi**2*np.log((1-a)/a)*np.log(2*c):.1f}")
