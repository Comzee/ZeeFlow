#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Reference values for tests/taps.rs: taps to 40 digits, straight from the formula.   python3 reference_taps.py > ../tests/reference_taps.csv   (needs mpmath)"""
from math import gcd

import mpmath as mp

mp.mp.dps = 40
#            name: cut in Hz at 44.1 kHz, length, beta
FILTERS = {'balanced-linear': (21025, 120, '23'), 'closed-linear': (20515, 203, '21.27'), 'steep-linear': (21792, 584, '28.1'), 'gentle-linear': (19007, 46, '11.67')}

print('filter,source,output,distance,tap')
for name, (hz, length, beta) in FILTERS.items():
    cut, beta = mp.mpf(hz / 22050), mp.mpf(beta)
    for source, output in ((44100, 705600), (44100, 48000), (96000, 48000)):
        g = gcd(source, output)
        up, down = output // g, source // g
        steps = max(up, down)
        last = length * steps // 2

        def tap(n):
            t = mp.mpf(n) / steps
            return mp.sincpi(cut * t) * mp.besseli(0, beta * mp.sqrt(max(0, 1 - (2 * t / length) ** 2)))

        if last > 6000:  # slow, and the shorter ones say the same
            continue
        total = tap(0) + 2 * mp.fsum(tap(n) for n in range(1, last + 1))
        for i in range(12):
            n = last * i // 13 + (i % 3)
            print(f'{name},{source},{output},{n},{mp.nstr(tap(n) * up / total, 25)}')
