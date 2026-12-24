#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""The leaning filter: how much of the minimum phase to take.   python3 phase_study.py   (needs numpy and scipy)

The 2x filter of src/plain.rs in other phases, run at every doubling from 44.1 to 705.6 kHz. For each share: ringing before and after the main
lobe, when 20 kHz arrives against 1 kHz, and the miss of the published decay behind the peak (published.csv, see there)."""
import csv, os, sys
import numpy as np
FIT = os.path.join(os.path.dirname(os.path.abspath(__file__)), '../../dsp-classic-sinc/design')
sys.path.insert(0, FIT)
from fit import even, read, W24

TAPS, CUT = 255, .95352  # as in src/plain.rs
low = CUT * np.sinc(CUT * (np.arange(TAPS) - TAPS // 2) / 2) * even(TAPS, W24)


def turned(share, room=(15 / 16, 21 / 16), per_tap=128):
    """SOURCE: common | minimum phase from the folded cepstrum; the phase of a mixture is the mixture of the phases"""
    n = 1 << int(np.ceil(np.log2(TAPS * per_tap)))
    H = np.abs(np.fft.fft(low, n))
    c = np.fft.ifft(.5 * np.log((H / H[0]) ** 2 + 1e-30)).real
    c[1:n // 2] *= 2
    c[n // 2 + 1:] = 0
    y = np.fft.ifft(H * np.exp(1j * share * np.fft.fft(c).imag)).real
    return y[:TAPS] if share == 1 else np.r_[y[-int(room[0] * TAPS):], y[:int(room[1] * TAPS)]]


def repeated(h, times=4):
    out = h
    for _ in range(times - 1):
        wide = np.zeros(2 * len(out) - 1)
        wide[::2] = out
        out = np.convolve(wide, h)
    return out


def ringing(h):
    p = np.argmax(np.abs(h))
    turn = np.flatnonzero(h * h[p] <= 0)
    a, b = max(turn[turn < p], default=-1) + 1, min(turn[turn > p]) - 1
    loud = [np.flatnonzero(np.abs(h) > h[p] * 10 ** (-level / 20)) for level in (60, 100, 140)]
    return ' '.join(f'{max(0, a - k[0]) / 705.6:.2f}/{(k[-1] - b) / 705.6:.2f}' for k in loud)


def late(h):
    n = np.arange(len(h))
    w = [np.exp(-2j * np.pi * f / 705600 * n) for f in (1000, 20000)]
    d = [((h * n) @ v / (h @ v)).real for v in w]
    return (d[1] - d[0]) / .7056


with open(os.path.join(FIT, 'published.csv')) as f:
    row = next(r for r in csv.reader(line for line in f if line[0] != '#') if r[0] == 'plain-leaning')
row = dict(source=44100, edges=[float(x) for x in row[2:5]], decay=[(k, float(x)) for k, x in enumerate(row[5:]) if x])
print('published: ringing above -60, -100, -140 dB, before/after, ms: 0.6/0.9 1.0/1.3 1.4/1.6 | 20 kHz late by 84.0 us against 1 kHz')
for share in (0, .1, .15, .2, .25, .3, .5, .7, 1):
    h = repeated(turned(share))
    print(f'share {share:4.2f}: {ringing(h)} | {late(h):6.1f} us | decay after the peak misses by {np.sqrt((np.clip(read(h, row, 16)[1], -40, 40) ** 2).mean()):.2f} dB rms')
