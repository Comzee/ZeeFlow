#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Taps to 40 digits, written from the definition; shares no code with the crate.   python3 reference_taps.py > ../tests/reference_taps.csv   (needs mpmath)"""
import random
from mpmath import mp, mpf, cos, exp, pi, sin

mp.dps = 40
# Heinzel, Ruediger, Schilling 2002, eq. (194)
HFT248D = [mpf(t) for t in '''1 1.985844164102 1.791176438506 1.282075284005 0.667777530266 0.240160796576 0.056656381764 0.008134974479
0.000624544650 0.000019808998 0.000000132974'''.split()]
FLAT = lambda u: sum(a * cos(k * pi * u) for k, a in enumerate(HFT248D)) / sum(HFT248D)
BELL = lambda u: exp(-32 * u * u)
#         window, edge at 44.1 kHz in Hz, taps for (source, output, base)
DESIGNS = {'flattop-short': (FLAT, 21025, lambda s, o, b: 4096 * o // s), 'flattop-fixed': (FLAT, 21025, lambda s, o, b: 2 ** 20),
           'flattop-long': (FLAT, 21025, lambda s, o, b: 65536 * o // b), 'gauss-late': (BELL, mpf('21793.75'), lambda s, o, b: 65536 * o // b),
           'gauss-early': (BELL, mpf('20512.5'), lambda s, o, b: 65536 * o // b)}
PAIRS = [(44100, 705600, 44100), (96000, 768000, 48000), (48000, 48000, 48000), (352800, 705600, 44100), (44100, 90316800, 44100)]

random.seed(1)
print('design,source_hz,output_hz,index,tap')
for name, (window, hz, taps) in DESIGNS.items():
    for s, o, b in PAIRS:
        n, up = taps(s, o, b), o // s
        near = [n // 2 + k for k in (0, 1, up, 5 * up + 1)] + [0, up // 2]
        for i in near + [random.randrange(n) for _ in range(5)] + [n // 2 + random.randrange(-n // 8, n // 8) for _ in range(5)]:
            t = mpf(i - n // 2) / up                                # source samples from the peak
            half = mpf(n // up - 1) / 2
            k = mpf(hz) / 22050
            h = mpf(0) if abs(t) > half else k * (1 if t == 0 else sin(pi * k * t) / (pi * k * t)) * window(t / half)
            print(f'{name},{s},{o},{i},{mp.nstr(h, 18)}')
