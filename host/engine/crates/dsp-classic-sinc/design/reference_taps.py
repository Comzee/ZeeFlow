#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Reference values for tests/taps.rs: taps to 25 digits, straight from the definitions.   python3 reference_taps.py > ../tests/reference_taps.csv   (needs mpmath)

The Dolph-Chebyshev window is made here by its definition, the inverse transform of a Chebyshev polynomial, in 60 digits: at the bottom of the
window almost all of them cancel. src/low_pass.rs has it as a sum of positive terms instead, and this file is the check of that sum."""
from math import gcd

import mpmath as mp

mp.mp.dps = 60
#            name: cut, length, window
FILTERS = {'quick-linear': ('0.930275', 71, ('even', 32)), 'gentle-linear': ('0.86169', 47, ('cosines',)), 'deep-linear': ('0.93986', 255, ('kaiser', '27.46')), 'balanced-linear': ('0.953515', 117, ('even', 32))}
COSINES = ('0.355768', '0.487396', '0.144232', '0.012604')  # Nuttall 1981


def window(kind, taps):
    last = taps - 1
    if kind[0] == 'kaiser':
        beta = mp.mpf(kind[1])
        return [mp.besseli(0, beta * 2 * mp.sqrt(mp.mpf(n) * (last - n)) / last) for n in range(taps)]
    if kind[0] == 'cosines':
        return [mp.fsum(mp.mpf(a) * mp.cospi(k * (2 * mp.mpf(n) / last - 1)) for k, a in enumerate(COSINES)) for n in range(taps)]
    ratio = mp.mpf(2) ** kind[1]
    x0 = mp.cosh(mp.acosh(ratio) / last)
    spectrum = [mp.chebyt(last, x0 * mp.cospi(mp.mpf(k) / taps)) for k in range(taps)]
    # e^(2 pi i k (n - last / 2) / taps) in steps of a 2 taps-th of a turn
    cosine = [mp.cospi(mp.mpf(i) / taps) for i in range(2 * taps)]
    half = [mp.fsum(w * cosine[k * (2 * n - last) % (2 * taps)] for k, w in enumerate(spectrum)) for n in range((taps + 1) // 2)]
    return half + half[::-1][taps % 2:]


print('filter,source,output,distance,tap')
for name, (cut, length, kind) in FILTERS.items():
    cut = mp.mpf(cut)
    for source, output in ((44100, 176400), (44100, 132300), (44100, 705600)):
        g = gcd(source, output)
        up, down = output // g, source // g
        steps = max(up, down)
        taps = length * steps
        if taps > 1200:  # slow, and the shorter ones say the same
            continue
        w, middle = window(kind, taps), taps // 2
        at = lambda n: w[n] if 0 <= n < taps else mp.mpf(0)
        half = [mp.sincpi(cut * k / steps) * (at(middle + k) + at(middle - k)) / 2 for k in range(middle + 1)]
        total = half[0] + 2 * mp.fsum(half[1:])
        for i in range(12):
            n = middle * i // 11
            print(f'{name},{source},{output},{n},{mp.nstr(half[n] * up / total, 25)}')
