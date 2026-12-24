# SPDX-License-Identifier: MIT
"""exp11_high_order.py - how far can very high-order 1-bit loops go? (checks a vendor's "25th order, ~133 bits" claim)

Linear model as in exp1 (e variance 1/3, A = 0.5 = 0 dB SACD, 20 kHz band), Butterworth poles tuned to a given
max|NTF| (H), Legendre-optimal zeros; orders 7..25 at DSD256..DSD2048. Then a real 1-bit simulation (double
precision) of a few designs for stability: the largest sine amplitude (1 kHz) that runs 2^18 samples with
|v| < 1e4, by bisection (a rough MSA).
Note: double precision cannot show in-band floors below about -300 dB in simulation; the linear-model column is
the only figure for those.
"""
import numpy as np
from sdmlib import *

B = 20000.0
RATES = {"DSD256": 256 * 44100.0, "DSD512": 512 * 44100.0, "DSD1024": 1024 * 44100.0, "DSD2048": 2048 * 44100.0}


def lin_sqnr(z, p, fs):
    ff = np.linspace(1, B, 40001)
    nlin = (1 / 3) * 2 / fs * np.trapezoid(np.abs(ntf_resp(z, p, ff, fs)) ** 2, ff)
    return 10 * np.log10(0.125 / nlin)


def msa(sos, fs, N=1 << 18):
    lo, hi = 0.0, 1.0
    for _ in range(7):
        mid = 0.5 * (lo + hi)
        u, _ = sine(N, fs, 1000.0, mid)
        _, bad, _ = run_sdm(sos, u, vlim=1e4)
        if bad < 0:
            lo = mid
        else:
            hi = mid
    return lo


print("linear-model SQNR (dB re 0 dB SACD, 20 kHz) for H = 1.5 / 1.2")
print("rate order  H1.5   H1.2")
for rate, fs in RATES.items():
    for n in (7, 9, 13, 17, 21, 25):
        zf = opt_zero_freqs(n, B)
        out = []
        for H in (1.5, 1.2):
            z, p, fc = butter_for_hinf(n, H, fs, zf)
            out.append(lin_sqnr(z, p, fs))
        print(f"{rate} {n:3d} {out[0]:7.1f} {out[1]:7.1f}  ({out[0] / 6.02:.0f} / {out[1] / 6.02:.0f} bits)", flush=True)

print("rough MSA of real 1-bit loops (fraction of full scale; 0.5 = 0 dB SACD)")
for rate in ("DSD1024", "DSD2048"):
    fs = RATES[rate]
    for n in (9, 17, 25):
        for H in (1.5, 1.2):
            z, p, fc = butter_for_hinf(n, H, fs, opt_zero_freqs(n, B))
            print(f"{rate} order {n} H{H}: MSA ~ {msa(to_sos(z, p), fs):.2f}", flush=True)
