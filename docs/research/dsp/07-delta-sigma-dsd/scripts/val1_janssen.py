# SPDX-License-Identifier: MIT
"""val1_janssen.py - validate the simulator against Janssen (2010) app. B loop filters SDM1/SDM2 (computed here).

SDM1: 5th-order CIFF, delaying integrators, feed-forward b = 0.72, 0.2524, 0.0530, 0.0066, 0.0004 at 64 x 44.1 kHz.
Its NTF = (1-z^-1)^5 / ((1-z^-1)^5 + sum_i b_i z^-i (1-z^-1)^(5-i)).
SDM2: same poles, NTF zeros at DC, +-12 kHz, +-20 kHz (the LDI resonators f1 = 0.0007, f2 = 0.0020 put them at
11.9 and 20.1 kHz exactly on the unit circle).
Janssen reports (his figs 11.1, 11.2, 1 kHz sine, amplitude 0.5, 20 kHz band): SNR about 96-98 dB (SDM1) and
about 112.5-114.5 dB (SDM2) across look-ahead variants.
"""
import numpy as np
from sdmlib import *

fs = DSD["DSD64"]
b = [0.72, 0.2524, 0.0530, 0.0066, 0.0004]
d = np.array([1.0, -1.0])
den = np.polymul(np.polymul(np.polymul(np.polymul(d, d), d), d), d)  # (1-z^-1)^5 in z^-1 powers
acc = den.copy()
for i, bi in enumerate(b, start=1):
    term = np.concatenate([np.zeros(i), bi * np.poly1d(np.ones(1)).c])  # z^-i
    pw = np.array([1.0])
    for _ in range(5 - i):
        pw = np.polymul(pw, d)
    t = np.polymul(np.concatenate([np.zeros(i), [bi]]), pw)
    L = max(len(acc), len(t))
    acc = np.pad(acc, (0, L - len(acc))) + np.pad(t, (0, L - len(t)))
acc = acc[:6]
p = np.roots(acc)          # poles (roots in z of the z^-1 polynomial written with positive powers)
z1 = np.ones(5, complex)
print("SDM1 poles |p|:", np.round(np.abs(p), 4), "Hinf", round(hinf(z1, p, fs), 4))
z2 = zeros_from_freqs([0.0, 11.9e3, 20.1e3], fs)
print("SDM2 Hinf", round(hinf(z2, p, fs), 4))
N = 1 << 20
u, f0 = sine(N, fs, 1000.0, 0.5)
for name, z in [("SDM1", z1), ("SDM2", z2)]:
    sos = to_sos(z, p)
    # check the SOS cascade reproduces the zpk response
    f = np.array([1e3, 2e4, 1e5, 1e6])
    hz = ntf_resp(z, p, f, fs)
    hs = np.ones(len(f), complex)
    zz = np.exp(-2j * np.pi * f / fs)
    for b1, b2, a1, a2 in sos:
        hs *= (1 + b1 * zz + b2 * zz ** 2) / (1 + a1 * zz + a2 * zz ** 2)
    print(name, "sos check max rel err", np.max(np.abs(hs / hz - 1)))
    # linear-model prediction: e white, variance 1/3 (uniform over +-1), in-band 20 Hz..20 kHz
    ff = np.linspace(20, 20000, 20001)
    nlin = (1 / 3) * 2 / fs * np.trapezoid(np.abs(ntf_resp(z, p, ff, fs)) ** 2, ff)
    print(name, "linear-model SNR (sigma_e^2=1/3):", round(10 * np.log10(0.125 / nlin), 1), "dB")
    y, bad, st = run_sdm(sos, u)
    m = measure(y, fs, f0)
    print(name, "simulated", {k: round(v, 2) for k, v in m.items()}, "bad", bad, "max|v|", round(st[0], 2),
          "var(v)", round(st[3], 3))
    # effective quantiser gain from simulation: k = E[y v]/E[v^2] is not available here; report sigma_e^2
    # implied by matching the in-band noise:
    print(name, "implied in-band error variance re linear model:", round(10 ** (m['noise_db'] / 10) / nlin * (1 / 3), 3))
