# SPDX-License-Identifier: MIT
"""exp5_lookahead.py - pruned-tree look-ahead 1-bit modulation against a plain modulator (computed here).

Algorithm: Janssen 2010 ch. 9 (pruned tree, M paths, cost = running sum of the quantiser-input energy v^2), our
implementation in sdmcore.c pt_run with unbounded trace-back (the best final path is output).
Loop filters (DSD64, 20 kHz band):
  SDM2-like: 5th order, Butterworth poles with 100 kHz corner, zeros at DC, +-12 kHz, +-20 kHz (Janssen app. B);
  AGG7:      7th order, Butterworth poles tuned to max|NTF| = 1.7, Legendre zeros (a plain 1-bit loop of this is
             stable only below about amplitude 0.2, exp2);
  AGG7b:     7th order, max|NTF| = 2.0 (a plain loop is unstable even at zero input, exp2).
For each M: SNR, THD at 1 kHz amplitude 0.5 (or the largest stable of 0.5/0.35/0.2), and the maximum stable
sine amplitude (bisection, 2^17 samples). Plain modulator = M "1" column (sdm_run).
"""
import time
import numpy as np
from sdmlib import *

fs = DSD["DSD64"]
B = 20000.0
designs = {
    "SDM2-like": ntf_butter(5, 100e3, fs, [0.0, 11.9e3, 20.1e3]),
    "AGG7 Hinf1.7": butter_for_hinf(7, 1.7, fs, opt_zero_freqs(7, B))[:2],
    "AGG7b Hinf2.0": butter_for_hinf(7, 2.0, fs, opt_zero_freqs(7, B))[:2],
}


def run(sos, u, M):
    if M == 1:
        return run_sdm(sos, u, vlim=100.0)
    return run_pt(sos, u, M, vlim=100.0)


def msa(sos, M, N=1 << 17):
    lo, hi = 0.0, 0.95
    for _ in range(9):
        mid = 0.5 * (lo + hi)
        u, _ = sine(N, fs, 1000.0, mid)
        y, bad, st = run(sos, u, M)
        if bad < 0:
            lo = mid
        else:
            hi = mid
    return lo


N = 1 << 19
for name, (z, p) in designs.items():
    sos = to_sos(z, p)
    print("==", name, "Hinf", round(hinf(z, p, fs), 3), flush=True)
    for M in (1, 2, 4, 8, 16, 32, 64):
        t0 = time.time()
        out = None
        for A in (0.5, 0.35, 0.2, 0.1):
            u, f0 = sine(N, fs, 1000.0, A)
            y, bad, st = run(sos, u, M)
            if bad < 0:
                m = measure(y, fs, f0)
                out = (A, round(m["snr"], 1), round(m["thd_db"], 1), round(m["sinad"], 1))
                break
        ms = msa(sos, M)
        print(name, "M", M, "A,SNR,THD,SINAD", out, "MSA", round(ms, 3), "sec", round(time.time() - t0, 1),
              flush=True)
