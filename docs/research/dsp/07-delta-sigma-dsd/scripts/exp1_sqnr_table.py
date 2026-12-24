# SPDX-License-Identifier: MIT
"""exp1_sqnr_table.py - SQNR laws against simulation, orders 2..9, DSD64..DSD1024, 20 kHz band (computed here).

For each rate and order:
  (a) the textbook MODN law (all zeros at DC, H = (1-z^-1)^n, no 1-bit stability limit), 1-bit linear model,
      e uniform over +-1 (variance 1/3), sine amplitude A = 0.5 (SACD 0 dB = 50 % modulation):
      SQNR = 10log10(A^2/2) - 10log10( (1/3) * pi^(2n) / ((2n+1) OSR^(2n+1)) ),  OSR = fs / (2 * 20 kHz)
  (b) a realisable 1-bit NTF: Butterworth high-pass poles tuned to max|NTF| = 1.5 (the toolbox default "Lee"
      value), zeros at the Legendre-optimal in-band positions; its linear-model SQNR (same e variance);
  (c) the same NTF simulated as a real 1-bit modulator, 1 kHz sine at A = 0.5 (and at A = 0.25 if unstable),
      N = max(2^20, enough for 1 kHz to sit at >= 64 FFT bins) samples, SNR measured in 20 Hz..20 kHz.
Output: table rows printed and written to /tmp/dsd-build/exp1.tsv
"""
import sys, time
import numpy as np
from sdmlib import *

B = 20000.0
rows = []
t0 = time.time()
for rate, fs in DSD.items():
    osr = fs / (2 * B)
    for n in range(2, 10):
        modn = 10 * np.log10(0.125) - 10 * np.log10((1 / 3) * np.pi ** (2 * n) / ((2 * n + 1) * osr ** (2 * n + 1)))
        zf = opt_zero_freqs(n, B)
        z, p, fc = butter_for_hinf(n, 1.5, fs, zf)
        ff = np.linspace(1, B, 40001)
        nlin = (1 / 3) * 2 / fs * np.trapezoid(np.abs(ntf_resp(z, p, ff, fs)) ** 2, ff)
        lin = 10 * np.log10(0.125 / nlin)
        sos = to_sos(z, p)
        N = max(1 << 20, 1 << int(np.ceil(np.log2(64 * fs / 1000.0))))  # 1 kHz at >= 64 bins
        res = {}
        for A in (0.5, 0.25):
            u, f0 = sine(N, fs, 1000.0, A)
            y, bad, st = run_sdm(sos, u, vlim=1e4)
            if bad < 0:
                m = measure(y, fs, f0)
                res = {"A": A, "snr": m["snr"], "thd": m["thd_db"], "maxv": st[0]}
                break
            res = {"A": A, "snr": float("nan"), "thd": float("nan"), "maxv": st[0], "bad": bad}
        row = (rate, n, round(osr, 1), round(fc / 1e3, 1), round(modn, 1), round(lin, 1), res["A"],
               round(res["snr"], 1), round(res["thd"], 1), round(res["maxv"], 2))
        rows.append(row)
        print(*row, flush=True)
with open("/tmp/dsd-build/exp1.tsv", "w") as fh:
    fh.write("rate\torder\tOSR20k\tcorner_kHz\tMODN_SQNR\tlin_SQNR_Hinf1.5\tA\tsim_SNR\tsim_THD\tmax|v|\n")
    for r in rows:
        fh.write("\t".join(map(str, r)) + "\n")
print("seconds", round(time.time() - t0, 1))
