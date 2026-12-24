#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""B-spline two-scale decimators (Stuart & Craven, JAES 2019, Sec. 4.3): binomial kernels (1,1)/2 ... used for
2:1 decimation. For each order n and each step (192->96, 96->48, 88.2->44.1 kHz): gain at 20 kHz (in-band droop)
and the gain at fs_in/2 + (fs_in/2 - 20 kHz) = fs_out - 20 kHz, the frequency that folds onto 20 kHz.
Also: end-to-end droop at 20 kHz of order-2 sampling + order-2 reconstruction at 96 kHz (sinc^4). Computed here."""
import numpy as np
from math import comb

def gain_db(n, f, fs):
    h = np.array([comb(n, k) for k in range(n + 1)], float) / 2 ** n
    w = 2 * np.pi * f / fs
    return 20 * np.log10(abs(np.sum(h * np.exp(-1j * w * np.arange(n + 1)))))

print("order taps | step            20 kHz gain   gain at fs_out-20k (folds onto 20k)")
for n in (1, 2, 3, 4, 5, 6):
    for fs_in in (192000, 96000, 88200):
        fo = fs_in / 2
        print(f"  {n}    {n+1}   | {fs_in/1000:5.1f}->{fo/1000:4.1f} kHz   {gain_db(n,20000,fs_in):7.2f} dB   "
              f"{gain_db(n,fo-20000,fs_in):8.1f} dB at {(fo-20000)/1000:.1f} kHz")
x = 20000 / 96000
print(f"triangle sampling + triangle reconstruction at 96 kHz: sinc^4(20/96) = {80*np.log10(np.sinc(x)):.2f} dB")
