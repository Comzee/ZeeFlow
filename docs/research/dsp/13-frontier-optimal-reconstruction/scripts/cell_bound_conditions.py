#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""When does the per-cell bound 'best linear gain over droop-corrected pass-through = 10 log10(1 + alpha)' hold?
Script for sampled-data-hinf-and-wiener.md section 6.
(A) single cell with a correlation rho between the true content and the (conjugated) folded content:
      MMSE = Phi1 [S2 (1-rho^2) + N] / (S1 + S2 + 2 rho sqrt(S1 S2) + N);   the bound is the case rho = 0.
(B) gain over PLAIN pass-through (no droop correction), which the bound does not limit.
(C) a non-stationary Gaussian source: white noise that exists only during a burst of duration tau (known position), through
    the half-band ADC, 20-22.05 kHz target.  Best linear (time-varying) estimator from the exact covariances against
    the stationary Wiener filter, as a function of tau.  Shows that the bound needs cells long against 1/(transition width).
Run: python3 cell_bound_conditions.py   (about a minute; matrices below 1500 x 1500)
"""
import numpy as np
from scipy import signal
db = lambda x: 10 * np.log10(x)
print("(A) correlated alias: gain of the best linear estimate over droop-corrected pass-through, dB (N = -40 dB re S1)")
print("   alpha0 = S2/S1    bound(rho=0)   rho=0.3   0.6   0.9   0.99   1.0")
for a0 in (-20, -13, -6, 0):
    S1 = 1.0; S2 = 10 ** (a0 / 10); N = 1e-4
    row = []
    for rho in (0, 0.3, 0.6, 0.9, 0.99, 1.0):
        mm = (S2 * (1 - rho ** 2) + N) / (S1 + S2 + 2 * rho * np.sqrt(S1 * S2) + N)
        row.append(db((S2 + N) / S1 / mm))       # corrected MSE (rho-independent, Phi1 = 1 normalisation) / MMSE
    print(f"   {a0:5d} dB          {row[0]:6.2f}      " + "  ".join(f"{x:6.2f}" for x in row[1:]))
print("\n(B) gain of the Wiener estimate over PLAIN pass-through, one cell, dB (A = ADC gain, alpha = (S2+N)/S1)")
for A in (0.9, 0.5, 0.2):
    print(f"   A = {A}: " + "  ".join(f"alpha {a:4d} dB -> {db(((1-A)**2 + 10**(a/10)*A**2) * (1 + 10**(a/10)) / 10**(a/10)):5.1f}"
                                      for a in (-40, -20, -13, 0)))
fs = 44100.0
R = 4                                        # source grid 176.4 kHz
h2 = signal.firwin(243, 22050, window=("kaiser", 0.1102 * (115 - 8.7)), fs=2 * fs)
NO = 512                                     # output samples (11.6 ms), burst in the middle
nfft = NO * R
fr = np.fft.fftfreq(nfft, 1 / (R * fs))
mid = 121
A = np.where(np.abs(fr) < fs, np.cos(2 * np.pi * np.outer(fr, np.arange(-mid, mid + 1)) / (2 * fs)) @ h2, 0.0)
band = (np.abs(fr) >= 20000) & (np.abs(fr) < 22050)
col = np.fft.ifft(A).real; colT = np.fft.ifft(band.astype(float)).real
corr = np.where(band, 1 / np.maximum(A, 1e-3), 0)
n0 = nfft // 2
print("\n(C) burst of white Gaussian noise, known position; error in 20-22.05 kHz re target there (dB); noise floor -60 dB re in-band density")
print("   tau (ms)   pass    droop-corr   stationary Wiener   best linear (LTV, knows the envelope)   LTV gain over corr   bound (stationary)")
fpos = np.linspace(20000, 22050, 400)
Aq = np.cos(2 * np.pi * np.outer(fpos, np.arange(-mid, mid + 1)) / (2 * fs)) @ h2
Aal = np.cos(2 * np.pi * np.outer(fs - fpos, np.arange(-mid, mid + 1)) / (2 * fs)) @ h2
sigq = 1e-6
bound = db(np.mean((Aal ** 2 + sigq) / Aq ** 2) / np.mean((Aal ** 2 + sigq) / (Aq ** 2 + Aal ** 2 + sigq)))
i = np.arange(nfft)
for tau in (0.006, 0.05, 0.1, 0.25, 0.5, 1.0, 2.0, 5.0):
    nb = max(1, int(round(tau * 1e-3 * R * fs)))
    pos = n0 - nb // 2 + np.arange(nb)
    H = col[(i[::R][:, None] - pos[None, :]) % nfft] * R      # file samples from burst samples (sampled density 1)
    Tm = colT[(i[:, None] - pos[None, :]) % nfft]             # target on the fine grid
    # noise: white, density -60 dB re the source density in the 44.1k sample domain: PSD equivalents
    s2 = sigq * R                                              # sample variance giving density sigq re source after x R scaling
    G = H.T @ np.linalg.solve(H @ H.T + s2 * np.eye(NO), H)
    I = np.eye(nb)
    mm = np.trace(Tm @ (I - G) @ Tm.T)
    ref = np.sum(Tm ** 2)
    # LTI estimators applied to the file: interpolate band by zero-stuffing in frequency
    def lti(gain):                                             # error power of estimator with response gain(f) on |f| in band
        up = np.zeros((nfft, NO)); 
        k = np.fft.ifft(gain).real
        up = k[(i[:, None] - i[::R][None, :]) % nfft]
        return np.sum((Tm - up @ H) ** 2) + s2 * np.sum(up ** 2)
    af = np.abs(fr)
    Al = np.where(band, np.interp(fs - af, np.abs(fr)[:nfft // 2], A[:nfft // 2]), 0)
    W = np.where(band, A / (A ** 2 + Al ** 2 + sigq), 0)
    p, c, w = (db(lti(g) / ref) for g in (band.astype(float), corr, W))
    print(f"   {tau:6.3f}   {p:6.1f}   {c:7.1f}      {w:7.1f}               {db(mm/ref):7.1f}                       {c-db(mm/ref):6.1f}           {bound:5.2f}")
