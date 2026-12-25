# SPDX-License-Identifier: MIT
"""How still the noise stands when the music is a constant at or near a whole step, for several widths of the second dither.

    python3 rest.py [RATE ...]                    about 20 s for each rate; no rate: 44100 88200 176400 705600

Prints the power of the noise against 1/6 step^2 times the filter, in dB, for constants 0 to 1/2 step from a whole step.
Many loops run side by side in numpy, each from its own random start, so that a loop that comes to rest by chance is seen.
"""
# SOURCE: own | everything here, unless a line says otherwise
import re
import sys
from pathlib import Path

import numpy as np

SHAPES = (Path(__file__).parent.parent / 'src' / 'shapes.rs').read_text()


def shape(rate):
    number = r'[-+]?\d[\d_.]*(?:e[-+]?\d+)?'
    for m in re.finditer(r'rate_hz:\s*([\d_]+),\s*b:\s*(\[\[.*?\]\]),\s*a:\s*(\[\[.*?\]\])', SHAPES, re.S):
        if int(m[1].replace('_', '')) == rate:
            return [np.array([float(v.replace('_', '')) for v in re.findall(number, m[k])]).reshape(4, 2) for k in (2, 3)]
    raise SystemExit('no filter for %d Hz' % rate)


def power(b, a, far, second, loops=800, start=3000, n=9000, rng=None):
    m, sums = np.zeros((4, 2, loops)), np.zeros(loops)
    for i in range(start + n):
        wanted = far + (0.007 * i if i < start // 2 else 0) + m[:, 0].sum(0)
        dither = rng.random(loops) - 0.5 + second * (rng.random(loops) - 0.5)
        v = np.rint(wanted + dither) - wanted
        if i >= start:
            sums += v * v
        for k in range(4):
            out = v + m[k, 0]
            m[k, 0] = b[k, 0] * v - a[k, 0] * out + m[k, 1]
            m[k, 1] = b[k, 1] * v - a[k, 1] * out
            v = out
    return sums.mean() / n * 6


if __name__ == '__main__':
    places = (0, 0.001, 0.01, 0.03, 0.1, 0.25, 0.5)
    print('  rate  second dither    ' + ''.join('%7.3f' % p for p in places) + '   steps from a whole step')
    for rate in [int(v) for v in sys.argv[1:]] or [44100, 88200, 176400, 705600]:
        b, a = shape(rate)
        rng = np.random.default_rng(1)
        for second in (0, 0.0625, 0.125, 0.25, 0.5):
            row = [10 * np.log10(power(b, a, p, second, rng=rng) + 1e-9) for p in places]
            print('%7d  %6.4f            ' % (rate, second) + ''.join('%7.2f' % v for v in row), flush=True)
