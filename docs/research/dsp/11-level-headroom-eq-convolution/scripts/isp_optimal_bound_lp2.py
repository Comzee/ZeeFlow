#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Part 2 of the band-limited peak bound: (a) K(beta) at higher source rates (beta < 1/2) against 1/cos(pi beta/2);
(b) the extremal sample pattern for 20 kHz content at 44.1 kHz (what the worst signal looks like), and how its true
peak depends on t0 (position between samples). Uses lp_peak from isp_optimal_bound_lp.py.
Usage: python3 isp_optimal_bound_lp2.py"""
import numpy as np
from isp_optimal_bound_lp import lp_peak, pr

pr("(a) K(beta) for 20 kHz content at higher rates and at 48k")
for fs, N in [(48000, 480), (88200, 441), (96000, 480), (176400, 441), (192000, 480)]:
    H = int(round(20000 / fs * N))
    beta = 2 * H / N
    v, _ = lp_peak(N, H, 0.5)
    pr(f"fs={fs} N={N} H={H} beta={beta:.4f}: K_LP={v:.5f} ({20*np.log10(v):+.3f} dB); "
       f"1/cos(pi beta/2) = {-20*np.log10(np.cos(np.pi*beta/2)):+.3f} dB")
pr("(b) t0 dependence, 20 kHz at 44.1k (N=441, H=200)")
for t0 in [0.5, 0.45, 0.4, 0.3, 0.2, 0.1, 0.05]:
    v, _ = lp_peak(441, 200, t0)
    pr(f"  t0={t0}: K={v:.4f} ({20*np.log10(v):+.2f} dB)")
v, x = lp_peak(441, 200, 0.5)
N, H = 441, 200
k = np.arange(1, H + 1)
n = np.arange(N)
f = x[0] + np.cos(2*np.pi*np.outer(n, k)/N) @ x[1:H+1] + np.sin(2*np.pi*np.outer(n, k)/N) @ x[H+1:]
pr("(b) extremal samples f(n), n = -12..13 around t0 = 0.5 (between n=0 and n=1):")
idx = [(i % N) for i in range(-12, 14)]
pr("  " + " ".join(f"{f[i]:+.2f}" for i in idx))
pr(f"  share of samples at |f|=1 (+-1e-6): {np.mean(np.abs(np.abs(f)-1)<1e-6):.3f}")
