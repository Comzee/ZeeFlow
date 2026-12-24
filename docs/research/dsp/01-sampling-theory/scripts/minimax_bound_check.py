#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Check the minimax limit delta_opt(D) ~ exp(-pi D/2)/(pi sqrt(D)) (from Eremenko-Yuditskii
2007 Thm 2, rescaled: see time-frequency doc) against Parks-McClellan designs and the best
Kaiser window, at moderate N where remez converges. Computed here, topic 01.
Run: python3 minimax_bound_check.py"""
import numpy as np
from scipy.signal import remez
from tbw_rate import best_kaiser, err_db

for N in (201, 401):
    print(f"N = {N}")
    print("  D    PM err dB   Kaiser err dB   bound -20log10(e^(-piD/2)/(pi sqrt D))")
    for D in (4, 6, 8, 10, 12):
        dF = D / N
        fc = 0.25
        try:
            h = remez(N, [0, fc - dF/2, fc + dF/2, 0.5], [1, 0], weight=[1, 1], maxiter=200)
            epm = err_db(h, fc, dF)
        except Exception as e:
            epm = float('nan')
        ek, _ = best_kaiser(N, D)
        bound = 20*np.log10(np.exp(-np.pi*D/2)/(np.pi*np.sqrt(D)))
        print(f"  {D:2d}   {epm:8.1f}     {ek:8.1f}        {bound:8.1f}")
