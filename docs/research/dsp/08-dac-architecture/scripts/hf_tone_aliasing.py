#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Static ladder mismatch on a HIGH-frequency tone: a nonlinearity applied to samples makes harmonics that alias.
At 48k NOS the harmonics of a 19 kHz tone fold into the audio band (38k -> 10k, 57k -> 9k, ...); at 705.6k they stay
between 38 kHz and ~350 kHz.  24-bit offset-binary ladder, Gaussian weight errors, TPDF, 19 kHz and 1 kHz at -1 dBFS.
Reports in-band (20 Hz-20 kHz) distortion+noise re full scale with the tone removed (LS fit).  Computed here; model."""
import numpy as np
rng = np.random.default_rng(5)
NB = 24; HALF = 2**(NB-1)

def ladder(codes_u, e):
    out = np.zeros(len(codes_u))
    for k in range(NB):
        out += ((codes_u >> k) & 1) * (2.0**k) * (1 + e[k])
    return out - HALF

def inband(y, fs, f0, n):
    t = np.arange(n)/fs
    M = np.stack([np.sin(2*np.pi*f0*t), np.cos(2*np.pi*f0*t), np.ones(n)], 1)
    r = y - M @ np.linalg.lstsq(M, y, rcond=None)[0]
    w = np.blackman(n); P = np.abs(np.fft.rfft(r*w))**2/np.sum(w**2)*2/n
    f = np.fft.rfftfreq(n, 1/fs)
    return 10*np.log10(P[(f > 20) & (f < 20000)].sum()/(0.5*(HALF-1)**2))

print("sigma_w  tone_Hz   fs=48000   fs=705600   (in-band dist+noise re FS, dB)")
for sigma in (1e-5, 1e-4):
    e = rng.normal(0, sigma, NB)
    for f0 in (1000.0, 19000.0):
        row = []
        for fs, n in ((48000.0, 1 << 16), (705600.0, 1 << 20)):
            t = np.arange(n)/fs
            x = 10**(-1/20)*(HALF-1)*np.sin(2*np.pi*f0*t)
            c = np.floor(x + rng.random(n) - rng.random(n) + 0.5).astype(np.int64)
            c = np.clip(c, -HALF, HALF-1)
            row.append(inband(ladder(c + HALF, e), fs, f0, n))
        print(f"{sigma:7.0e}  {f0:7.0f}   {row[0]:8.1f}   {row[1]:8.1f}", flush=True)
