# SPDX-License-Identifier: MIT
"""What the step does to anything above the music that the user's own filter let through (slow filters, short filters, none).
Source 44.1 kHz at 705.6 kHz, order 9; and 96 kHz at 768 kHz, order 11.

usage: leftovers.py ROUTES_PROGRAM   (cargo build --release --example routes)"""
import numpy as np
from comb import comb_gain, db
import subprocess, sys
def flat(src, frm, dsd):
    t = subprocess.run([sys.argv[1], "--taps", str(src), str(frm), str(dsd)], capture_output=True, text=True, check=True).stdout.splitlines()[0]
    return [float(v) for v in t[t.index("[")+1:-1].split(",")]
for src, frm, N in ((44100, 705600, 9), (96000, 768000, 11)):
    c = flat(src, frm, frm * 128); b = src / 2 / frm
    P = lambda f: sum(t * np.cos(2 * np.pi * f * (i - len(c) // 2)) for i, t in enumerate(c))
    print(f"source {src} Hz at {frm} Hz: leftover at f comes out at f with 'kept', and once more at {frm} - f with 'its image' (dB re the leftover)")
    for hz in (src / 2, 24100, 30000, 44100, 60000, 88200, 120000, 176400, 250000, 300000, 352800):
        if hz < src / 2: continue
        f = hz / frm; p = P(f)
        print(f"  {hz/1e3:7.1f} kHz  kept {db(p * comb_gain(np.array([f]), 128, N, b)[0]):8.2f}   its image {db(p * comb_gain(np.array([1 - f]), 128, N, b)[0]):8.1f}")
