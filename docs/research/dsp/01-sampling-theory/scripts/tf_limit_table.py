#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""The time-frequency limit on interpolation filters, in audio numbers (computed here, topic 01).
Minimax limit (from Eremenko-Yuditskii 2007 Thm 2, rescaled in time-frequency-limits.md):
    delta_opt(D) ~ exp(-pi D / 2) / (pi sqrt(D)),   D = (filter duration in samples) * (transition width / fs)
Kaiser best-beta law (fitted in tbw_rate.py, equal ripple): A_K(D) ~ 14.1 D + 9 (dB), and Kaiser 1974: A = 14.36 D + 7.95.
For each target depth A = -20 log10 delta, solve for D, then print taps for typical audio transitions at 705.6 kHz.
Run: python3 tf_limit_table.py"""
import numpy as np
from scipy.optimize import brentq

def D_minimax(A):
    f = lambda D: 20*np.log10(np.exp(-np.pi*D/2)/(np.pi*np.sqrt(D))) + A
    return brentq(f, 0.5, 200)

def D_kaiser(A):
    return (A - 7.95) / 14.36

fs_out = 705600.0
trans = {"20.0-22.05k": 2050.0, "21.0-22.05k": 1050.0, "21.8-22.05k": 250.0, "22.0-22.05k (50 Hz)": 50.0, "10 Hz": 10.0}
print(" A dB | D minimax | D Kaiser74 | Kaiser excess | taps @705.6k, minimax / Kaiser, per transition")
for A in (100, 120, 140, 160, 180, 200, 250, 300):
    dm, dk = D_minimax(A), D_kaiser(A)
    row = f"{A:5d} | {dm:8.2f} | {dk:9.2f} | {100*(dk/dm-1):5.1f} % |"
    for name, df in trans.items():
        row += f" {name}: {dm*fs_out/df:,.0f} / {dk*fs_out/df:,.0f};"
    print(row)
print("\nWhat a given length buys at 705.6k (minimax transition width for A = 200 dB):")
for N in (4096, 65536, 1048575, 16*1048575):
    print(f"   N = {N:>10,d} taps ({N/fs_out*1e3:8.1f} ms): transition >= {D_minimax(200)*fs_out/N:9.2f} Hz")
