#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Reference values for tests/taps.rs: taps to 40 digits, straight from the formula.   python3 reference_taps.py > ../tests/reference_taps.csv   (needs mpmath)"""
from math import gcd

import mpmath as mp

mp.mp.dps = 40
#            name: length, beta, spread (None: the parabola), cut
FILTERS = {'plateau-sharp': (576, '35.1963', '3.73925', '0.9533719'), 'plateau-gentle': (136, '25.3292', '3.27635', '0.9532969'), 'tidy-steep': (180, '25.4533', '1.22736', '0.8800381'), 'ramp-gentle': (144, '32', None, '0.9535')}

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
        last = length * steps // 2

        def tap(n):
            t = mp.mpf(n) / steps
            return mp.sincpi(cut * t) * top(2 * t / length) * mp.besseli(0, beta * mp.sqrt(max(0, 1 - (2 * t / length) ** 2)))

        total = tap(0) + 2 * mp.fsum(tap(n) for n in range(1, last + 1))
        for i in range(12):
            n = last * i // 13 + (i % 3)
            print(f'{name},{source},{output},{n},{mp.nstr(tap(n) * up / total, 25)}')
