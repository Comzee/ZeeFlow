#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""giant_fft.py: whole-signal FFT conversion (Valimaki & Bilbao 2023) checked on signals whose exact answer is known.
 1 a tone with a Gaussian envelope: exact to rounding
 2 a tone switched on and off (rectangular, 4 s): error against the ideal tone inside the signal, for a brick-wall spectrum at
   22.05 kHz, a half-cosine taper 20-22.05 kHz and a Kaiser-integral taper 20-22.05 kHz (180 dB): i.e. the giant FFT is a windowed sinc
   whose window is the transform of the taper
 3 wrap-around: a click at the end of the block seen at its start, without padding
Run: python3 giant_fft.py > giant_fft.out
"""
import numpy as np
FI, P, Q = 44100, 160, 147
def taper(kind, k, N):
    f = k * FI / N; W = np.ones_like(f)
    if kind == "brick": return W
    a, b = 20000., 22050.; u = np.clip((f - a) / (b - a), 0, 1)
    if kind == "cosine": return .5 * (1 + np.cos(np.pi * u))
    m = 20001; w = np.kaiser(m, 0.1102 * (180 - 8.7)); c = np.r_[0, np.cumsum((w[1:] + w[:-1]) / 2)]; return 1 - np.interp(u, np.linspace(0, 1, m), c / c[-1])
def conv(x, kind):
    N = len(x); M = N * P // Q; X = np.fft.rfft(x) * taper(kind, np.arange(N // 2 + 1), N); Y = np.zeros(M // 2 + 1, complex); Y[:N // 2 + 1] = X; Y[N // 2] *= .5
    return np.fft.irfft(Y, M) * M / N
db = lambda v: 20 * np.log10(np.max(np.abs(v)) + 1e-300)
N = Q * 4096; T = N / FI; n = np.arange(N) / FI; m = np.arange(N * P // Q) / (FI * P / Q)
print(f"44.1k -> 48k, N = {N} ({T:.2f} s), M = {len(m)}")
for f in (997., 15000., 19990.):
    g = lambda t: np.exp(-((t - T / 2) / 1.0) ** 2) * np.sin(2 * np.pi * f * t)
    print(f"  Gaussian-envelope tone {f:7.0f} Hz: peak error " + ", ".join(f"{k} {db(conv(g(n), k) - g(m)):.1f} dB" for k in ("brick", "cosine", "kaiser")))
for f in (997., 15000., 19990.):
    s = lambda t: np.sin(2 * np.pi * f * t) * ((t >= 2) & (t < 6)); x = s(n); r = {}
    for k in ("brick", "cosine", "kaiser"):
        e = conv(x, k) - np.sin(2 * np.pi * f * m); r[k] = [db(e[(m > 2 + d) & (m < 6 - d)]) for d in (.001, .005, .02, .1, .5)]
    print(f"  switched tone {f:7.0f} Hz, peak error at least 1, 5, 20, 100, 500 ms inside: " + " | ".join(f"{k} " + " ".join(f"{v:.1f}" for v in r[k]) for k in r))
x = np.zeros(N); x[-1] = 1.
for k in ("brick", "cosine", "kaiser"):
    y = conv(x, k); print(f"  click on the last sample, {k}: level in the first 1 ms {db(y[:48]):.1f} dB, first 10-20 ms {db(y[480:960]):.1f} dB re the click")
