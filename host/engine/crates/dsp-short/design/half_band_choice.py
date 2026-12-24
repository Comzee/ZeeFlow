# SPDX-License-Identifier: MIT
"""Three ways to finish a half-band, and what each does to its images.   python3 half_band_choice.py   (needs numpy and scipy)

Length and taper come from ../../dsp-classic-sinc/design/fit.py, which holds them against published measurements. Here: the taps as they are;
each output phase divided by its own sum, which takes away the images of a constant input; one common gain for all but the taps that return
the source samples, which is what src/half_band.rs does. From 44.1 to 705.6 kHz."""
import os, sys
import numpy as np
sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), '../../dsp-classic-sinc/design'))
from fit import CODE, taps

UP, RATE = 16, 44100
print(f'{"":14s} images of tones up to 20 kHz, strongest | of a constant, strongest | level error of a constant | -0.1 dB at')
for name, (kind, length, cut, *shape) in CODE.items():
    if not name.startswith('half'):
        continue
    raw = taps(kind, length, cut, *shape, up=UP)
    middle = len(raw) // 2
    phase = (np.arange(len(raw)) - middle) % UP
    each, common = raw.copy(), raw.copy()
    for p in range(UP):
        each[phase == p] /= each[phase == p].sum()
    common[phase == 0] = 0
    common[middle] = 1
    common[phase != 0] *= (UP - 1) / common[phase != 0].sum()
    for label, h in (('as they are', raw * UP / raw.sum()), ('phase by phase', each), ('common gain', common)):
        n = 1 << 20
        H = 20 * np.log10(np.abs(np.fft.rfft(h, n)) / UP + 1e-20)
        f = np.arange(len(H)) * RATE * UP / n
        near = np.min([np.abs(f - k * RATE) for k in range(1, UP // 2 + 1)], axis=0)
        print(f'{name:14s} {label:15s} {H[near <= 20000].max():7.1f} dB | {H[near < 1].max():7.1f} dB | {H[0]:.1e} dB | {np.interp(0.1, -H[:np.argmax(H < -1)], f[:np.argmax(H < -1)]):.1f} Hz')
