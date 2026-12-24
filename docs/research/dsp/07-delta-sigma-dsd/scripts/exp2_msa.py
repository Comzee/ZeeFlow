# SPDX-License-Identifier: MIT
"""exp2_msa.py - maximum stable amplitude (MSA) of 1-bit modulators against order and max|NTF| (computed here).

NTF: Butterworth high-pass poles tuned to max|NTF| = Hinf, Legendre-optimal zeros in 0..20 kHz, at DSD64.
Input: 1 kHz sine (and DC), amplitude found by bisection (0.005 resolution) as the largest that runs
N = 2^19 samples (0.19 s) without the quantiser input exceeding |v| = 100 (a diverging loop passes that within a
few hundred samples; a stable one stays below about 3). Also reports the SNR at A = 0.5 when stable, and the
Butterworth corner. The same NTF shape at higher rates has the same MSA (the 1-bit loop sees only the NTF; the
OSR only moves the zeros), which is checked for one case at DSD256.
Output: /tmp/dsd-build/exp2.tsv
"""
import numpy as np
from sdmlib import *

B = 20000.0
N = 1 << 19


def stable(sos, fs, A, dc=False, seed=1):
    if dc:
        u = np.full(N, A)
    else:
        u, _ = sine(N, fs, 1000.0, A)
    y, bad, st = run_sdm(sos, u, vlim=100.0)
    return bad < 0


def msa(sos, fs, dc=False):
    lo, hi = 0.0, 0.999   # DC exactly 1.0 is a trivial fixed point (all +1, zero error), so stop below it
    if stable(sos, fs, hi, dc):
        return hi
    while hi - lo > 0.005:
        mid = 0.5 * (lo + hi)
        if stable(sos, fs, mid, dc):
            lo = mid
        else:
            hi = mid
    return lo


rows = []
for rate in ("DSD64",):
    fs = DSD[rate]
    for n in range(2, 10):
        for H in (1.3, 1.5, 1.7, 2.0, 2.5, 3.0):
            z, p, fc = butter_for_hinf(n, H, fs, opt_zero_freqs(n, B))
            sos = to_sos(z, p)
            h = impulse(z, p, 8192)
            m_sin = msa(sos, fs)
            m_dc = msa(sos, fs, dc=True)
            snr = float("nan")
            if m_sin >= 0.5:
                u, f0 = sine(1 << 20, fs, 1000.0, 0.5)
                y, bad, st = run_sdm(sos, u, vlim=1e4)
                if bad < 0:
                    snr = measure(y, fs, f0)["snr"]
            row = (rate, n, H, round(fc / 1e3, 1), round(np.abs(h).sum(), 2), m_sin, m_dc, round(snr, 1))
            rows.append(row)
            print(*row, flush=True)
# OSR independence check: the 5th-order Hinf=1.5 design at DSD256 (same Hinf, zeros for 20 kHz)
fs = DSD["DSD256"]
z, p, fc = butter_for_hinf(5, 1.5, fs, opt_zero_freqs(5, B))
print("DSD256 n=5 Hinf=1.5 msa sine", msa(to_sos(z, p), fs), "dc", msa(to_sos(z, p), fs, dc=True))
with open("/tmp/dsd-build/exp2.tsv", "w") as fh:
    fh.write("rate\torder\tHinf\tcorner_kHz\t||h||1\tMSA_sine\tMSA_dc\tSNR_at_0.5\n")
    for r in rows:
        fh.write("\t".join(map(str, r)) + "\n")
