#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Check: does the LP peak constant K(beta) equal the Wunder-Boche bound 1/cos(pi*beta/2) at beta = 1/r (integer
oversampling r = 2, 3, 4), where that bound is known to be sharp? Periodic model as in isp_optimal_bound_lp.py.
Usage: python3 isp_lp_check_integer_oversampling.py"""
import numpy as np
from isp_optimal_bound_lp import lp_peak, pr

for r in (2, 3, 4):
    for N in (240, 480):
        H = N // (2 * r)
        beta = 2 * H / N
        best = max(lp_peak(N, H, t0)[0] for t0 in (0.5, 0.4, 0.3, 0.25))
        pr(f"r={r} N={N} H={H} beta={beta:.4f}: K_LP={best:.6f} ({20*np.log10(best):+.4f} dB); "
           f"1/cos(pi beta/2)={1/np.cos(np.pi*beta/2):.6f} ({-20*np.log10(np.cos(np.pi*beta/2)):+.4f} dB)")
