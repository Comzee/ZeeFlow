# SPDX-License-Identifier: MIT
"""dsp-15: how close a finite filter gets to the ideal interpolation OF THE GIVEN WORDS (computed here, binary64).
A 16- or 24-bit file carries rounding noise up to Nyquist.  Even if the words are taken as exact numbers, the part of that
noise inside the filter's transition band is passed wrongly, and no arithmetic changes that.
Reference: periodic band-limited interpolation (DFT) of the quantised samples.  Filter: Nyquist-centred Kaiser sinc, x16.
Usage: python3 words_as_given.py"""
import numpy as np
M, L = 4096, 16
rng = np.random.default_rng(17)
n = np.arange(M)
bins = [85, 601, 1201, 1733, 1999]                       # to 1999/2048 = 97.6 % of Nyquist, inside a 98.09 % edge
x0 = sum(0.19 * np.cos(2 * np.pi * b * n / M + i) for i, b in enumerate(bins))
def kernel(N, D):
    beta = np.pi * D / 2
    t = np.arange(N) - (N - 1) // 2
    return np.sinc(t / L) * np.i0(beta * np.sqrt(np.clip(1 - (2 * t / (N - 1)) ** 2, 0, 1))) / np.i0(beta)
def up(x, h):
    """circular interpolation with h, one phase at a time"""
    N = len(h); c = (N - 1) // 2; out = np.zeros(M * L); X = np.fft.rfft(x)
    for p in range(L):
        t = np.arange(-(c // L) - 1, c // L + 2) * L + p
        ok = np.abs(t) <= c
        hp = np.zeros(M); np.add.at(hp, (t[ok] // L) % M, h[t[ok] + c])
        out[p::L] = np.fft.irfft(X * np.fft.rfft(hp), M)
    return out
def ideal(x):
    X = np.fft.rfft(x); Y = np.zeros(M * L // 2 + 1, complex); Y[:M // 2] = X[:M // 2]
    return np.fft.irfft(Y, M * L) * L                     # the bin at Nyquist itself is left out on both sides
def notch(x):
    X = np.fft.rfft(x); X[M // 2] = 0; return np.fft.irfft(X, M)
dB = lambda e: 20 * np.log10(np.sqrt(np.mean(e ** 2)))
print("error rms, dBFS, against (a) the analytic waveform (b) the ideal interpolation of the words as given")
for N, D, name in ((19777, 23.61, "FP64 class, 19,777 taps"), (60019, 71.65, "-990 class, 60,019 taps")):
    h = kernel(N, D)
    for bits in (16, 24, 32, None):
        x = x0 if bits is None else np.round(x0 * 2 ** (bits - 1) + (rng.random(M) - rng.random(M))) / 2 ** (bits - 1)
        a = up(x, h); r = up(x0, h)
        print("  %-26s %-14s (a) %7.1f   (b) %7.1f" % (name, "unrounded" if bits is None else "%d-bit, TPDF" % bits,
              dB(a - ideal(x0)), dB(up(notch(x), h) - ideal(notch(x)))))
