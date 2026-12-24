# SPDX-License-Identifier: MIT
"""Edges of the 'matched' noise filter: least ringing against noise left (5th/7th-order DSD64 modulators, linear model).
Run: python3 design/study_matched.py"""
import numpy as np, contextlib, io
with contextlib.redirect_stdout(io.StringIO()): from study_params import ntf, f, FS, conv
from scipy.special import erfcinv
R = 352.8
N = [ntf(5, 1.5)[0], ntf(7, 1.4)[0]]
N = [n * 0.36 / (FS / 2) / 0.5 for n in N]
def gauss(p, s, A):
    x = erfcinv(2 * 10 ** (-A / 20)) * np.sqrt(2); half = int(np.ceil(x / (np.pi * (s - p) / R) * np.sqrt(A / 10 * np.log(10))))
    n = np.arange(-half, half + 1); u = n / (half + 1); c = (p + s) / 2 / R
    h = 2 * c * np.sinc(2 * c * n) * np.exp(-u * u * A / 20 * np.log(10)); return h / h.sum()
def butter(order, fc):
    n = 4096; k = np.fft.rfftfreq(n) ; M = 1 / np.sqrt(1 + (np.tan(np.pi * np.minimum(k, .49999)) / np.tan(np.pi * fc / R)) ** (2 * order))
    h = np.fft.fftshift(np.fft.irfft(M, n)); return h[n // 2 - 300:n // 2 + 301]
def report(name, h):
    H = np.zeros_like(f); m = len(h) // 2; w = 2 * np.pi * f / 1e3 / R; low = f < 1.0e5
    H[low] = h[m] + 2 * np.cos(np.outer(w[low], np.arange(1, m + 1))) @ h[m + 1:]
    big = 1 << 16; g = np.zeros(big); g[:len(h)] = h; g = np.fft.irfft(np.r_[np.fft.rfft(g), np.zeros(7 * big // 2)], 8 * big)
    e = np.abs(g) / np.abs(g).max(); p = np.argmax(e); t = [(np.nonzero(e > d)[0][-1] - p) / 8 / R * 1e3 for d in (1e-2, 1e-3, 1e-5)]
    db = lambda x: 20 * np.log10(abs(np.interp(x, f / 1e3, H))); out = []
    for d in N:
        q = d * (H * conv) ** 2; b = (f > 2e4) & (f < 8.8e4); out.append(f"{10*np.log10(q[b].sum()*f[1]):6.1f} (peak {10*np.log10(q[b].max()):5.0f} at {f[b][q[b].argmax()]/1e3:3.0f} kHz)")
    print(f"{name:26s} 20k {db(20):6.2f} 30k {db(30):6.1f} | -40/-60/-100 dB after {t[0]:4.0f} {t[1]:4.0f} {t[2]:4.0f} us | left {out[0]} {out[1]}")
report("butterworth 5, 30", butter(5, 30)); report("butterworth 8, 30", butter(8, 30))
for A in (100, 120):
    for p, s in ((20, 64), (18, 60), (16, 56), (16, 52), (14, 54), (14, 50), (12, 52), (10, 52), (18, 50)): report(f"gauss {p}-{s}, {A} dB", gauss(p, s, A))
