#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""How long must a Kaiser-windowed sinc be for a given stopband, and with which beta? For src/stages.rs.   python3 second_stage.py   (needs numpy)

D = taps * transition / table rate. Long-filter limit: the response near the edge is the window's integral."""
import numpy as np

u, w = np.polynomial.legendre.leggauss(400)
u, w = (u + 1) / 2, w / 2


def edge_level(D, beta):
    """Highest level from the stopband edge on, dB; b = distance from the cutoff in bins of 1/length."""
    win = np.i0(beta * np.sqrt(1 - u * u)) / np.i0(beta)
    b = np.concatenate((np.linspace(D / 2, D / 2 + 3, 121), np.linspace(D / 2 + 3, D / 2 + 25, 100)))
    a = np.pi * b[:, None] * u[None, :].astype(np.longdouble)
    s = 0.5 - (np.sin(a) * (win / u)[None, :] * w[None, :]).sum(1) / np.longdouble(np.pi)
    return 20 * np.log10(float(np.abs(s).max()))


for A in (140, 200, 240):                                   # J. F. Kaiser's formulas, 1974
    D, beta = (A - 7.95) / 14.36, .1102 * (A - 8.7)
    print(f'Kaiser formulas for {A} dB: D {D:.2f}, beta {beta:.2f} -> {edge_level(D, beta):.1f} dB')
print('best beta for each length:')
for D in np.arange(16.0, 17.26, .25):
    best = min((edge_level(D, b), b) for b in np.arange(24, 28.51, .1))
    print(f'  D {D:.2f}: {best[0]:.1f} dB at beta {best[1]:.1f}')
