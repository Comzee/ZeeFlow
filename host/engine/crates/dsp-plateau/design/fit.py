#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Solves for beta, spread and cut of the filters in src/lib.rs from three published band edges, for several lengths.   python3 fit.py   (needs numpy, scipy)

Published: Sautium, HQPlayer atlas v1 (2026), CC BY 4.0, https://sautium.net/hqplayer/atlas/ . Each line gives the ringing above -60, -100 and
-140 dB, by which the length is chosen, and the depth at and beyond Nyquist. The two filters of 4608 are eight times plateau-long: their falls are
too steep to solve for from edges printed to 1 Hz, so they take its beta and spread, and their cut from the published -3 dB point."""
import numpy as np
from scipy.fft import rfft
from scipy.optimize import least_squares

#          lengths to try, start for cut and spread, last kHz above -0.1, -3 and -100 dB, published ringing in ms
TRIALS = [
    ('sharp', (512, 544, 576, 608), .9535, 3.7, (20.593, 20.898, 21.724), (1.3, 3.5, 4.4)),
    ('gentle', (128, 136, 144), .9535, 3.4, (19.467, 20.564, 23.508), (0.4, 1.0, 1.2)),
    ('medium', (256, 272, 288), .930, 3.4, (19.737, 20.283, 21.749), (0.8, 2.0, 2.4)),
    ('long', (544, 576, 608), .930, 3.7, (20.081, 20.385, 21.211), (1.3, 3.5, 4.4)),
    ('early', (280, 288, 296), .8435, 3.7, (17.740, 18.350, 20.005), (0.7, 1.8, 2.2)),
    ('tidy-plateau', (176, 180, 184), .880, 3.5, (18.149, 19.034, 21.422), (0.5, 1.3, 1.5)),
    ('tidy-steep', (176, 180, 184), .880, 1.3, (18.466, 19.173, 21.038), (0.8, 1.3, 1.5)),
    ('tidy-plateau 88.2', (88, 90, 92), .725, 3.5, (26.924, 30.482, 40.093), (0.2, 0.3, 0.4)),
    ('tidy-steep 88.2', (88, 90, 92), .725, 1.3, (28.196, 31.041, 38.547), (0.2, 0.3, 0.4)),
]


def figures(length, rate, beta, spread, cut):
    x = np.arange(-8 * length, 8 * length + 1) / 16
    h = cut * np.sinc(cut * x) * np.kaiser(x.size, beta) * np.cos(np.pi * spread * x / length)
    n = 2 ** 19
    a = np.abs(rfft(h, n)) / 16
    t = 10. ** (-np.array([.1, 3, 100]) / 20)
    i = np.searchsorted(-a[:np.argmax(a < 1e-9)], -t)
    edges = (i - 1 + (a[i - 1] - t) / (a[i - 1] - a[i])) * (16 * rate / n)
    ring = [(x[np.abs(h) > cut * 10. ** (-level / 20)][-1] - 1 / cut) / rate for level in (60, 100, 140)]
    return edges, -20 * np.log10(a[n // 32:].max()), ring


print('filter, length: beta, spread, cut | misses, Hz | depth from Nyquist on, dB | ringing, ms (published)')
for name, lengths, cut, spread, goal, published in TRIALS:
    rate = 88.2 if name.endswith('88.2') else 44.1
    for length in lengths:
        fit = least_squares(lambda p: figures(length, rate, *p)[0] - goal, [30, spread, cut], bounds=([8, 0, .6], [70, 6, 1]))
        edges, depth, ring = figures(length, rate, *fit.x)
        print(f'{name:18s} {length:4d}: {fit.x[0]:7.4f} {fit.x[1]:.5f} {fit.x[2]:.7f} | {np.round(1000 * (edges - goal), 1)} | {depth:5.1f} | {np.round(ring, 2)} {published}')
