# SPDX-License-Identifier: MIT
"""Check of Remastero's published equal-length window comparison (260k taps at 705.6k, cutoff at 22.05 kHz) with the
large-N tail law of winlaw.py (topic 02, computed here).  Error at distance b bins from the cutoff is |T(b)|; the worst
error over a band [0, f1] is max_{b >= b1} |T(b)|, b1 = (22050 - f1) / (fs/N).  Their metric also counts the image at
the mirror distance, which for a symmetric response has the same |T|, so their combined error lies between |T| and
2|T| (one bit).  Usage: python3 pggb_check.py"""
import sys
import numpy as np
from scipy.signal import windows as sw
sys.argv = [sys.argv[0], "16384", "32"]
import winlaw as W

N = 260000
fs = 705600.0
binhz = fs / N
cases = {"rectangular": np.ones(W.M + 1), "kaiser beta=10.35": np.kaiser(W.M + 1, 10.35),
         "tukey alpha=0.5": sw.tukey(W.M + 1, 0.5), "hann": sw.hann(W.M + 1)}
print(f"# N={N}, bin={binhz:.3f} Hz; bits = -log2(max |T| beyond the band edge)")
for name, w in cases.items():
    b, T = W.tail(w)
    out = []
    for f1 in (20000.0, 22000.0):
        b1 = (22050 - f1) / binhz
        m = np.max(np.abs(T[b >= b1]))
        out.append(-np.log2(m))
    print(f"  {name:20s}  DC-20k: {out[0]:6.1f} bits   20-22k: {out[1]:6.1f} bits")
