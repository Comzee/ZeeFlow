# SPDX-License-Identifier: MIT
"""Study 3. What "optimal time-frequency response" can mean for a sharp filter, measured.

A windowed sinc has the edge  H = box * G  (G = transform of the window g) and rings as  sin(.)/(pi t) g(t).
 A. Gabor's sense: rms spread of g in time x rms spread of G in frequency is never below 1/(4 pi) = 0.0796.
 B. Same edge points: every filter falls from -0.1 dB at 20.0 kHz to -A dB at one common frequency.
 C. Same steepness at the -6 dB point (20.5 kHz), as g(0)-normalised windows of equal area.
An edge's width is inversely proportional to the window's length, so each length follows from one measurement.
Run: python3 -I 03_time_frequency.py   (a few seconds)
"""
import numpy as np
from scipy.signal.windows import kaiser, dpss
up, fs, N = 8, 44100.0, 1 << 18
def win(kind, n, p):
    if kind == "gauss": return np.exp(-0.5 * (np.arange(-n, n + 1) / n * p) ** 2)
    if kind == "kaiser": return kaiser(2 * n + 1, p)
    if kind == "dpss": return dpss(2 * n + 1, p)
    return np.cos(np.pi * np.arange(-n, n + 1) / n / 2) ** 2
def filt(w, fc):
    n = len(w) // 2; c = fc / (fs / 2e3); return c * np.sinc(c * np.arange(-n, n + 1) / up) * w
def edges(h, A):
    H = np.abs(np.fft.rfft(h, N)); m = 20 * np.log10(H / H[0] + 1e-30); f = np.arange(len(H)) * fs * up / N / 1e3
    i = np.argmax(m < -.1); j = len(m) - 1 - np.argmax(m[::-1] > -A)
    if j > len(m) - 100: return 0.0, np.inf                              # never that deep
    return np.interp(-.1, [m[i], m[i-1]], [f[i], f[i-1]]), np.interp(-A, [m[j+1], m[j]], [f[j+1], f[j]])
def ring(h):
    k = len(h) // 2; a = np.abs(h[k:]) / h[k]; z = np.argmax(h[k:] <= 0)
    return " / ".join(f"{(np.nonzero(a > 10 ** (-d / 20))[0][-1] - z) / fs / up * 1e3:.2f}" for d in (40, 60, 80, 100, 140))
def spread(g):
    t = (np.arange(len(g)) - len(g) // 2) / (fs * up); G = np.abs(np.fft.rfft(g, N)) ** 2; G[0] /= 2
    f = np.arange(len(G)) * fs * up / N
    return np.sqrt((t**2 * g**2).sum() / (g**2).sum() * (f**2 * G).sum() / G.sum())
print("A. time spread x frequency spread of the window; the least possible is", round(1 / (4 * np.pi), 5))
for k, p in (("gauss", 7.75), ("gauss", 4), ("dpss", 4), ("kaiser", 12), ("raised cosine", 0)):
    print(f"   {k:14} {p:5}: {spread(win(k, 1000, p)):.5f}")
SH = {"gauss": np.arange(3.5, 7.6, .25), "kaiser": np.arange(8, 21, 1.), "dpss": np.arange(3, 7, .4)}
for A, f2 in ((100, 21.43), (140, 21.63)):
    print(f"\nB. -0.1 dB at 20.00 kHz, down {A} dB for good from {f2} kHz: the shortest filter of each window")
    print("   window         length ms   ringing on each side, ms, above -40 / -60 / -80 / -100 / -140 dB")
    for kind, ps in SH.items():
        best = None
        for p in ps:
            n = 900; ok = False
            for _ in range(4):
                h = filt(win(kind, n, p), 20.7); a, b = edges(h, A)
                if b - a > 8: break
                n = int(round(n * (b - a) / (f2 - 20.0))); ok = True
            if ok and n < 3000 and (best is None or n < best[0]):
                h = filt(win(kind, n, p), 20.7); a, b = edges(h, A)
                if abs((b - a) / (f2 - 20) - 1) < .03: best = (n, p, 20.7 + 20.0 - a)
        n, p, fc = best; h = filt(win(kind, n, p), fc); a, b = edges(h, A)
        print(f"   {kind:7} {p:5.4g} {len(h)/fs/up*1e3:9.2f}   {ring(h)}      (edges {a:.2f}, {b:.2f} kHz)")
print("\nC. same steepness at the -6 dB point, 20.5 kHz (equal area under the window)")
area = win("gauss", 1984, 7.75).sum()                                   # sigma_t = 32 source samples at 8x
for kind, p in (("gauss", 7.75), ("kaiser", 15.), ("kaiser", 20.), ("dpss", 5.), ("raised cosine", 0)):
    n = int(round(1000 * area / win(kind, 1000, p).sum())); h = filt(win(kind, n, p), 20.5); a, b = edges(h, 100)
    print(f"   {kind:13} {p:5.4g} {len(h)/fs/up*1e3:9.2f}   {ring(h)}      (-0.1 dB {a:.2f}, -100 dB {b:.2f} kHz)")
