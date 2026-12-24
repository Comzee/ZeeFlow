# SPDX-License-Identifier: MIT
"""exp3_lv01.py - reproduce Lipshitz & Vanderkooy (AES 2001, preprint 5395) "Lip7ZP" results (computed here).

LV01 give the error-feedback filter H(z) (strictly proper, degree 6/7); the noise transfer function is 1 - H(z).
Their units: quantiser levels +-D/2 with D = 1, DSD full scale +-D/4. Ours: levels +-1, so everything x2
(full scale 0.5, the SACD 0 dB level; their 0.17 D p-p RPDF dither = +-0.17 here).
Checks:
 1. NTF zeros: one at DC, pairs near 4, 12, 20 kHz (their text).
 2. Undithered, zero input, zero initial state: a limit cycle of period 328 samples (8.605 kHz) after ~16 000
    samples (their Fig. 5, 6).
 3. Full TPDF dither (+-1 LSB, i.e. +-2 here) with a multi-level quantiser: how many levels are used (they: up to
    +-4 levels, a 3-bit quantiser).
 4. Largest RPDF dither keeping the 1-bit quantiser out of overload (|v| < 2 here): they found 0.17 D p-p.
 5. Noise modulation in 20 Hz..20 kHz: zero input with a smidgen of dither versus a full-scale 22.05 kHz sine,
    undithered (they: about 10 dB) and with the maximal RPDF dither (they: about 2 dB).
"""
import numpy as np
from sdmlib import *

fs = DSD["DSD64"]
num = 0.67147148261434210554 * np.polymul(np.polymul([1, -1.8188518739882731732, 0.82800290523865701387],
                                                    [1, -1.8703147300286237302, 0.88232721441979615814]),
                                          [1, -1.9638172195444934487, 0.98421718272643295544])
den = np.polymul(np.polymul(np.polymul([1, -1.9124580, 0.935593], [1, -1.804714, 0.8264]),
                            [1, -1.737374, 0.758104]), [1, -0.855219])
# NTF = 1 - H = (den - num_shifted) / den ; num has degree 6, den degree 7 (positive powers of z)
ntf_num = den - np.concatenate([[0.0], num])
z = np.roots(ntf_num)
p = np.roots(den)
fz = np.angle(z) / (2 * np.pi) * fs
print("NTF zeros (Hz, |z|):", sorted([(round(a), round(abs(b), 6)) for a, b in zip(fz, z) if a >= -1]))
print("Hinf", round(hinf(z, p, fs), 3), "lead coeff", ntf_num[0])
sos = to_sos(z, p)

# 2. limit cycle
N = 1 << 17
y, bad, st = run_sdm(sos, np.zeros(N))
tail = y[-8192:]
per = None
for P in range(2, 4000):
    if np.array_equal(tail[P:], tail[:-P]):
        per = P
        break
# when does the periodic regime start?
start = None
if per:
    k = N - 1
    while k - per >= 0 and y[k] == y[k - per]:
        k -= 1
    start = k + 1
print("zero input undithered: period", per, "samples ->", round(fs / per, 1) if per else None, "Hz; periodic from",
      start, "bad", bad)
# also with v==0 -> -1 convention, by a tiny negative offset on the first sample
u = np.zeros(N); u[0] = -1e-12
y2, _, _ = run_sdm(sos, u)
t2 = y2[-8192:]
per2 = next((P for P in range(2, 4000) if np.array_equal(t2[P:], t2[:-P])), None)
print("same, first decision -1: period", per2)

# 3. full TPDF dither, multi-level quantiser with step 2 (levels +-1, +-3, ... scaled): emulate with nlev large
# our quantiser spans [-1,1]; use a scale factor: run with input/16 and nlev=17 -> step 0.125 = 2/16 LSB-equivalent
scale = 15.0   # mid-riser: 16 levels at +-1, +-3, ... +-15 in 1-bit units, like LV Fig. 2
nlev = 16
u, f0 = sine(N, fs, 22050.0, 0.5)
for name, uu in [("zero input", np.zeros(N)), ("FS 22.05 kHz", u)]:
    y3, bad3, st3 = run_sdm(sos, uu / scale, nlev=nlev, dith=2.0 / scale, tpdf=True, seed=7)
    lev = np.unique(np.round(y3 * scale, 6))
    print("TPDF-dithered", name, ": output levels used (in units of the 1-bit level):", lev, "bad", bad3)

# 4. largest RPDF dither with |v| < 2 (no 1-bit overload in LV's sense), zero input and FS sine
for name, uu in [("zero input", np.zeros(N)), ("FS 22.05 kHz", u)]:
    best = 0
    for d in np.arange(0.02, 0.8, 0.02):
        y4, bad4, st4 = run_sdm(sos, uu, dith=d, seed=3)
        if st4[0] < 2.0:
            best = d
    print("max RPDF dither (p-p, our units) with |v|<2,", name, ":", round(best, 2), "-> LV units",
          round(best / 2, 3))

# 5. noise modulation
Nm = 1 << 20
u5, f5 = sine(Nm, fs, 22050.0, 0.5)
for label, d in [("undithered", 0.0), ("RPDF 0.34 p-p", 0.34)]:
    yz, _, _ = run_sdm(sos, np.zeros(Nm), dith=max(d, 0.026), seed=11)
    ys, _, _ = run_sdm(sos, u5, dith=d, seed=11)
    nz = band_power(yz, fs, 20, 20000)
    ns = band_power(ys, fs, 20, 20000)
    print(label, ": in-band (20 Hz-20 kHz) noise, zero input %.1f dB, FS 22.05k sine %.1f dB (sine is above "
          "the band), difference %.1f dB" % (nz, ns, ns - nz))
