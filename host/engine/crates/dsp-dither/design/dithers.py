#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""The dithers: exact error moments of each candidate, and the width of the Gaussian.  python3 dithers.py   (needs numpy)

A dither d with characteristic function G leaves (Fourier series of the rounding error, step = 1)
    E[err | x]   = sum over k != 0 of (-1)^k G(k) e^(j2pi k x) / (j2pi k)
    E[err^2 | x] = var d + 1/12 + sum over k != 0 of (-1)^k e^(j2pi k x) (G(k)/(2 pi^2 k^2) - G'(k)/(2 pi^2 k))
SOURCE: research | docs/research/dsp/06-dither-noise-shaping/quantisation-and-dither-theory.md eq. 4.1 and 4.2, after Wannamaker,
        "The Theory of Dithered Quantization", PhD thesis, Waterloo, 1997, Theorems 4.7 and 4.8
"""
import numpy as np
from math import comb, erf, pi, sqrt

db = lambda p: 10 * np.log10(p)
rect = lambda u, w=1.0: np.sinc(w * u)
gauss = lambda u, s: np.exp(-2 * (pi * s * u) ** 2)
COIN = 1 / sqrt(192)                          # 64 tosses of +-COIN/2 have variance 64/4/192 = 1/12
CANDIDATES = {                                # name: (characteristic function, variance)
    'none': (lambda u: np.ones_like(u), 0.0),
    'rect: 1 step wide': (lambda u: rect(u), 1 / 12),
    'tri: 2 steps wide': (lambda u: rect(u) ** 2, 1 / 6),
    'three rect': (lambda u: rect(u) ** 3, 1 / 4),
    'gaussian, sigma 0.31': (lambda u: gauss(u, 0.306), 0.306 ** 2),
    'gaussian, sigma 1/2 (textbook)': (lambda u: gauss(u, 0.5), 0.25),
    'BELL: tri + 64 coin tosses': (lambda u: rect(u) ** 2 * np.cos(pi * COIN * u) ** 64, 1 / 4),
    'rect, 2 steps wide': (lambda u: rect(u, 2.0), 1 / 3),
    'rect, 1.5 steps wide': (lambda u: rect(u, 1.5), 1.5 ** 2 / 12),
    'tri, 1.4 steps wide': (lambda u: rect(u, 0.7) ** 2, 0.7 ** 2 / 6),
}


def moments(G, var, kmax=2000):
    k = np.arange(1, kmax + 1.0)
    h = 1e-5
    slope = (G(k + h) - G(k - h)) / (2 * h)
    x = np.arange(200) / 200
    c, s = np.cos(2 * pi * np.outer(x, k)), np.sin(2 * pi * np.outer(x, k))
    sign = (-1.0) ** k
    mean = s @ (sign * G(k) / (pi * k))
    power = var + 1 / 12 + c @ (sign * (G(k) / (pi * k) ** 2 - slope / (pi ** 2 * k)))
    return np.abs(mean).max(), np.sqrt((mean ** 2).mean()), power - mean ** 2, var + 1 / 12


print('Error of a rounding quantiser with each dither; step = 1. "mod" = how far the noise power swings with the signal.\n')
print('%-33s %10s %12s %9s %10s' % ('dither', 'max mean', 'dist. 16bit', 'mod, dB', 're TPDF'))
for name, (G, var) in CANDIDATES.items():
    top, rms, noise, total = moments(G, var)
    mod = db(noise.max() / noise.min()) if noise.min() > 1e-3 else np.inf
    dist = 20 * np.log10(rms * 2 ** -15 * sqrt(2)) if rms > 1e-7 else -np.inf
    print('%-33s %10.5f %7.1f dBFS %9.2f %+7.2f dB' % (name, top, dist, mod, db(total * 4)))

print('\nHow Gaussian is BELL? Largest gap between its distribution function and that of a Gaussian of sigma 1/2:')
pts = np.linspace(-4, 4, 1601)
tri_cdf = lambda v: np.where(v < 0, np.clip(1 + v, 0, 1) ** 2 / 2, 1 - np.clip(1 - v, 0, 1) ** 2 / 2)
cdf = sum(comb(64, j) / 2 ** 64 * tri_cdf(pts - (j - 32) * COIN) for j in range(65))
norm = np.array([(1 + erf(v / 0.5 / sqrt(2))) / 2 for v in pts])
print('  BELL %.4f   three rect %.4f   tri scaled to the same variance %.4f' % (
    np.abs(cdf - norm).max(),
    np.abs(np.convolve(np.ones(200) / 200, np.r_[np.zeros(100), tri_cdf(pts), np.ones(100)], 'same')[100:-100] - norm)[200:-200].max(),
    np.abs(tri_cdf(pts / sqrt(1.5)) - norm).max()))
print('  excess kurtosis of BELL: %.3f (Gaussian 0, tri -0.6)' % ((-0.6 / 36 - 2 / 64 / 144) * 16))

print('\nDifferenced dither d[n] = r[n] - r[n-1], r rectangular, 1 step wide: total error (1 + |1 - 1/z|^2)/12, re TPDF:')
for fs in (44100, 88200, 176400, 352800, 705600):
    f = (np.arange(20000) + 0.5) / 40000
    p = (1 + 4 * np.sin(pi * f) ** 2) / 3
    print('  %6.1f kHz: 0-20 kHz %+.2f dB, over the whole band %+.2f dB' % (fs / 1e3, db(p[f * fs < 20e3].mean()), db(p.mean())))

print('\nA true Gaussian of sigma s: largest mean error in steps, swing of the noise power, total error re TPDF')
for s in (0.4, 0.5, 0.55, 0.6, 0.65, 0.7):
    top, _, noise, total = moments(lambda u: gauss(u, s), s * s)
    print('  %.2f  %.6f  %.4f dB  %+.2f dB' % (s, top, db(noise.max() / noise.min()), db(total * 4)))
