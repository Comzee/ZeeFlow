# SPDX-License-Identifier: MIT
"""exp1b_gain.py - why the simulated 1-bit SNR beats the plain linear model, and the quantiser's effective gain
(computed here).

Model: y = k v + e', with k = E[y v]/E[v^2] (the least-squares, "describing-function" gain) and e' uncorrelated
with v. Then the realised noise transfer is NTF_k = NTF / (k + (1 - k) NTF) (substitute y = k v + e' into
v = L0 u - L1 y with L1 = 1/NTF - 1). Predicted in-band noise = var(e') * int |NTF_k|^2 over the band.
Compared with the measured in-band noise for several orders and amplitudes. Also compares our Butterworth-pole
NTF synthesis with the Delta-Sigma Toolbox example synthesizeNTF(5,32,1).
"""
import numpy as np
from sdmlib import *

fs = DSD["DSD64"]
B = 20000.0
N = 1 << 20
ff = np.linspace(1, B, 20001)
print("order Hinf A | k var(e') | measured_noise_dB  plain_model(1/3)_dB  k-model_dB | SNR")
for n in (3, 5, 7, 9):
    z, p, fc = butter_for_hinf(n, 1.5, fs, opt_zero_freqs(n, B))
    sos = to_sos(z, p)
    H = ntf_resp(z, p, ff, fs)
    for A in (0.5, 0.1, 0.01):
        u, f0 = sine(N, fs, 1000.0, A)
        y, bad, st, v = run_sdm(sos, u, want_v=True)
        if bad >= 0:
            print(n, A, "unstable"); continue
        k = np.dot(y, v) / np.dot(v, v)
        ep = y - k * v
        ve = ep.var()
        m = measure(y, fs, f0)
        Hk = H / (k + (1 - k) * H)
        plain = 10 * np.log10((1 / 3) * 2 / fs * np.trapezoid(np.abs(H) ** 2, ff))
        kmod = 10 * np.log10(ve * 2 / fs * np.trapezoid(np.abs(Hk) ** 2, ff))
        print(n, 1.5, A, "|", round(k, 3), round(ve, 3), "|", round(m["noise_db"], 1), round(plain, 1),
              round(kmod, 1), "|", round(m["snr"], 1), flush=True)

# toolbox cross-check: synthesizeNTF(5,32,1) poles (z-0.7778)(z^2-1.613z+0.6649)(z^2-1.796z+0.8549), Hinf 1.5
fsn = 1.0
osr = 32
zf = opt_zero_freqs(5, 0.5 / osr)
z, p, fc = butter_for_hinf(5, 1.5, fsn, zf, lo=0.01, hi=0.45)
print("ours (Butterworth poles, Hinf 1.5, OSR 32): real pole", np.round(p[np.abs(p.imag) < 1e-9].real, 4),
      "quadratics", [np.round(np.real(np.poly([q, np.conj(q)])), 4).tolist() for q in p if q.imag > 1e-9])
tb_p = np.concatenate([[0.7778], np.roots([1, -1.613, 0.6649]), np.roots([1, -1.796, 0.8549])])
tb_z = zeros_from_freqs(zf, fsn)
ff2 = np.linspace(1e-6, 0.5 / osr, 4001)
for name, pp in [("toolbox", tb_p), ("ours", p)]:
    rms = 10 * np.log10(np.mean(np.abs(ntf_resp(tb_z, pp, ff2, fsn)) ** 2))
    print(name, "Hinf", round(hinf(tb_z, pp, fsn), 3), "in-band rms gain dB", round(rms, 1))
