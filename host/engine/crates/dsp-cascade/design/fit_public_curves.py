#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Which textbook design is behind the published recursive filters, and does the feedback run once or at every doubling?
    python3 fit_public_curves.py     (needs numpy and scipy; half a minute)

For every try: misses of the published -0.1, -3 and -100 dB points in Hz, of the published decay in dB (rms, largest), and the sum of the
images of a click, from 44.1 to 705.6 kHz. The other filters of this crate are in ../../dsp-classic-sinc/design/fit.py, which also has the
reading rules and the source of the figures, published.csv: Sautium, HQPlayer atlas v1 (2026), CC BY 4.0, https://sautium.net/hqplayer/atlas/"""
import csv, os, sys
import numpy as np
from scipy import signal
from scipy.optimize import least_squares

FIT = os.path.join(os.path.dirname(os.path.abspath(__file__)), '../../dsp-classic-sinc/design')
sys.path.insert(0, FIT)
from fit import read


def answer(sos, up, throughout):
    """The filter's answer to a single 1. SOURCE: common | elliptic and inverse Chebyshev design by scipy.signal.ellip and cheby2"""
    h = np.ones(1)
    while up > 1 and (throughout or len(h) == 1):
        wide = np.zeros(2 * len(h) + 9000)
        wide[:2 * len(h):2] = 2 * h
        h, up = signal.sosfilt(sos, wide), up // 2
        h = h[:np.flatnonzero(np.abs(h) > 1e-13)[-1] + 1]
    if up > 1:  # the rest by a sum that changes nothing in the band: a long sinc
        t = np.arange(-40 * up, 40 * up + 1) / up
        wide = np.zeros(up * len(h))
        wide[::up] = h
        h = np.convolve(wide, .5 * np.sinc(.5 * t) * 2 * np.kaiser(len(t), 14))
    return h


with open(os.path.join(FIT, 'published.csv')) as f:
    rows = {r[0]: dict(source=44100, edges=[float(x) for x in r[2:5]], decay=[(k, float(x)) for k, x in enumerate(r[5:]) if x])
            for r in csv.reader(line for line in f if line[0] != '#') if r[1] == '44100'}
shapes = {
    'recursive-steep-throughout': (lambda n, x: signal.ellip(n, x[1] * 1e-3, 120.1, x[0] / 2, output='sos'), [.907, 1.], (15, 16, 17), 'elliptic: pass band edge, ripple in 0.001 dB'),
    'recursive-smooth-throughout': (lambda n, x: signal.cheby2(n, 120.05, x[0] / 2, output='sos'), [1.], (28, 30, 32), 'inverse Chebyshev: stop band edge'),
}
for name, (make, start, orders, what) in shapes.items():
    print(f'{name}, {what}, shares of Nyquist')
    for throughout in (True, False):
        for order in orders:
            def miss(x):
                try:
                    e, d = read(answer(make(order, x), 16, throughout), rows[name], 16)
                except (ValueError, IndexError):
                    return np.full(3 + len(rows[name]['decay']), 1e3)
                return np.r_[np.clip(e, -900, 900) / 2, np.clip(d, -30, 30)]
            x = least_squares(miss, start, diff_step=1e-3, x_scale=[1e-3, .1][:len(start)], max_nfev=8).x
            m = miss(x)
            print(f'  order {order}, {"every doubling" if throughout else "first doubling"}: {np.round(x, 5)}  edges {np.round(2 * m[:3], 1)} Hz | decay {np.sqrt((m[3:] ** 2).mean()):.2f} dB rms, {np.abs(m[3:]).max():.1f} largest', flush=True)
