#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Taps to 40 digits, written from the definition; shares no code with the crate.   python3 reference_taps.py > ../tests/reference_taps.csv   (needs mpmath)"""
from mpmath import cos, mp, mpf, pi, sin

mp.dps = 40
sinc = lambda x: mpf(1) if x == 0 else sin(pi * x) / (pi * x)
print('design,source_hz,output_hz,offset from the centre,tap')
for name, span, hann, source, output, up, down in [('lobe-1k', 1023, False, 44100, 88200, 2, 1), ('lobe-1k', 1023, False, 48000, 44100, 147, 160),
                                                   ('lobe-4k', 4095, False, 44100, 176400, 4, 1), ('hann-16k', 16383, True, 96000, 48000, 1, 2)]:
    steps, half = max(up, down), mpf(span) / 2
    cut = 1 - (0 if hann else mpf(1) / span)

    def shape(n):
        t = mpf(n) / steps
        return sinc(cut * t) * (cos(pi * t / span) ** 2 if hann else sinc(t / half))

    last = (span * steps - 1) // 2
    gain = up / (shape(0) + 2 * sum(shape(n) for n in range(1, last + 1)))
    for n in [0, 1, 2, steps, steps + 1, 7 * steps + 1] + [last * k // 23 for k in range(1, 24)]:
        print(f'{name},{source},{output},{n},{mp.nstr(gain * shape(n), 18)}')
