#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""What each window and each edge buys at equal length.   python3 windows.py   (needs numpy and scipy)

Long-filter limit; frequencies in bins (lower rate / span) from Nyquist, so one table serves every length."""
import numpy as np
from scipy.special import sici

x, W = np.polynomial.legendre.leggauss(1200)                # exact enough for the 400 bins looked at
u, W = (x + 1) / 2, W / 2
WINDOWS = {'lobe of a sinc': np.sinc(u), 'Hann': np.cos(np.pi * u / 2) ** 2, 'Kaiser, beta 6': np.i0(6 * np.sqrt(1 - u * u)) / np.i0(6),
           'Kaiser, beta 10': np.i0(10 * np.sqrt(1 - u * u)) / np.i0(10), 'none': np.ones_like(u)}


def response(win, b):
    """At b bins above the edge: 1/2 - (1/pi) Int sin(pi b u) w(u)/u du, with w-1 integrated numerically and 1 in closed form."""
    g = (win - 1) / u * W
    return np.concatenate([.5 - (sici(np.pi * p)[0] + np.sin(np.pi * np.outer(p, u)) @ g) / np.pi for p in np.array_split(b, 8)])


first = lambda level, b, L: b[np.nonzero(L < level)[0][0]]
db = lambda v: 20 * np.log10(np.maximum(np.abs(v), 1e-15))
b = np.arange(-8, 400, .05)
print('Distances in bins from Nyquist, negative = below. "stays" = under that level from there on.\n')
print(f'{"window":16s}{"edge":>6s}{"-0.1 dB":>9s}{"-3 dB":>8s}{"at Nyq":>8s}{"stays -60":>11s}{"-100":>8s}{"-120":>8s}')
for name, win in WINDOWS.items():
    for half in (0, 1):
        L = db(response(win, b + half / 2))
        stays = [b[np.nonzero(L > v)[0][-1]] if L[-1] < v else np.inf for v in (-60, -100, -120)]
        print(f'{name:16s}{-half / 2:6.1f}{first(-.1, b, L):9.2f}{first(-3.0103, b, L):8.2f}{np.interp(0, b, L):8.2f}' + ''.join(f'{v:{n}.1f}' for v, n in zip(stays, (11, 8, 8))))
print('\nHow far past Nyquist the images stay above -100 dB, Hz at 44.1 kHz, if every length came in both windows')
for span in (1023, 4095, 16383, 65535, 131071):
    B = np.arange(0, 400, .05)
    row = [B[np.nonzero(db(response(WINDOWS[n], B + h / 2)) > -100)[0][-1]] * 44100 / span for n, h in (('lobe of a sinc', 1), ('Hann', 0))]
    print(f'  span {span:7d}: lobe {row[0]:8.1f}   Hann {row[1]:8.1f}')
