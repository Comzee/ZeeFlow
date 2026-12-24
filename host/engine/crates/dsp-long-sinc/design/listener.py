#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""What the filters do to a click that was recorded at 44.1 kHz.   python3 listener.py   (needs numpy and scipy)

The click goes through one of three made-up recording filters down to 44.1 kHz, then through each upsampler at 16x. It
stands a quarter of a sample off the grid, so that no lucky alignment hides anything."""
import numpy as np
from scipy.signal import fftconvolve, firwin, kaiserord
from windows import EARLY, HFT248D, LATE, MIDDLE, cosines, gauss, half_filter

FS, UP = 44100, 16
db = lambda x: 20 * np.log10(np.maximum(np.abs(x), 1e-20))


def lowpass(lo, hi):                                        # Kaiser window, 110 dB
    n, beta = kaiserord(110, (hi - lo) / (FS * UP / 2))
    return firwin(n | 1, (lo + hi) / 2, window=('kaiser', beta), fs=FS * UP)


def whole(*a):
    h = half_filter(*a).astype(float)
    return np.concatenate([h[:0:-1], h])


def before(y, level):                                       # ms before the peak during which something is above `level`
    a = db(y) - db(y).max()
    return (a.argmax() - np.nonzero(a >= level)[0][0]) / (FS * UP) * 1e3


filters = {'flattop-short': whole(MIDDLE, cosines(HFT248D), UP, 4096), 'flattop-long': whole(MIDDLE, cosines(HFT248D), UP, 65536),
           'gauss-late': whole(LATE, gauss(8), UP, 65536), 'gauss-early': whole(EARLY, gauss(8), UP, 65536),
           'half-band chip': lowpass(20000, 24100) * UP}    # for comparison: an ordinary filter of a converter chip
recordings = {'half-band converter, 20 to 24.1 kHz': (20000, 24100), 'sharp converter, 21.5 to 22.05 kHz': (21500, 22050),
              'early converter, 19 to 20.5 kHz': (19000, 20500)}
print('Time before the click during which ringing is above -60 / -100 dB of its peak, ms\n')
print(f'{"recorded with":36s}' + ''.join(f'{n:>16s}' for n in filters))
for label, band in recordings.items():
    x = np.zeros(4096 * UP)
    x[2048 * UP + UP // 4] = 1.0
    x = fftconvolve(x, lowpass(*band), 'same')[::UP]
    stuffed = np.zeros(len(x) * UP)
    stuffed[::UP] = x
    y = [fftconvolve(stuffed, h) for h in filters.values()]
    print(f'{label:36s}' + ''.join(f'{before(v, -60):9.1f}{before(v, -100):7.1f}' for v in y))
