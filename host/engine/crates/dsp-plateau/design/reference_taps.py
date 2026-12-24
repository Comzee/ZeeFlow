#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Reference values for tests/taps.rs: taps to 40 digits, straight from the formula.   python3 reference_taps.py > ../tests/reference_taps.csv   (needs mpmath)"""
from math import gcd

import mpmath as mp

mp.mp.dps = 40
#            name: length, beta, spread (None: the parabola), cut
FILTERS = {'plateau-sharp': (559, '32.61755', '3.74496', '0.95349'), 'plateau-gentle': (134, '24.44998', '3.26849', '0.95349'), 'tidy-steep': (173, '24.33432', '1.02549', '0.88003'), 'ramp-gentle': (144, '32', None, '0.9535')}

print('filter,source,output,distance,tap')
for name, (length, *numbers) in FILTERS.items():
    beta, spread, cut = (None if v is None else mp.mpf(v) for v in numbers)
    # The parabola 1 - c u^2 with c = M2 / M4, the window's moments, here by plain integration.
    moment = lambda k: mp.quad(lambda u: u ** k * mp.besseli(0, beta * mp.sqrt(1 - u * u)), [0, 0.1, 0.25, 0.5, 1])
    c = None if spread is not None else moment(2) / moment(4)
    top = lambda u: mp.cos(mp.pi * spread * u / 2) if c is None else 1 - c * u * u
    for source, output in ((44100, 352800), (44100, 88200)):
        g = gcd(source, output)
        up, down = output // g, source // g
        steps = max(up, down)
        taps = length * steps
        last, middle = taps - 1, taps // 2

        def window(n):
            if not 0 <= n <= last:
                return mp.mpf(0)
            return top(mp.mpf(2 * n - last) / last) * mp.besseli(0, beta * 2 * mp.sqrt(mp.mpf(n) * (last - n)) / last)

        def tap(n):
            return mp.sincpi(cut * n / steps) * (window(middle + n) + window(middle - n)) / 2

        total = tap(0) + 2 * mp.fsum(tap(n) for n in range(1, middle + 1))
        for i in range(12):
            n = middle * i // 13 + (i % 3)
            print(f'{name},{source},{output},{n},{mp.nstr(tap(n) * up / total, 25)}')
