# SPDX-License-Identifier: MIT
"""Reference model of the spread-zero comb interpolator (design study, not the product).

One step takes a signal at rate Fi, whose content ends at b*Fi, to Fi*up/down.
Kernel: N boxes of `up` samples convolved, each modulated so that its zeros move from k*Fi to k*Fi +- w_j,
with w_j the Chebyshev nodes of [-b*Fi, b*Fi].  A short symmetric FIR at Fi undoes the droop.
"""
import numpy as np

def nodes(order, band):
    """Zero offsets in cycles per input sample. Chebyshev nodes: the monic polynomial of least maximum on [-band, band]."""
    j = np.arange(1, order + 1)
    return band * np.cos((2 * j - 1) * np.pi / (2 * order))

def box_gain(f, up, w):
    """|response| at f (cycles per input sample) of one box of `up` samples whose pass centre is shifted by w; 1 at f = w."""
    a = np.pi * (np.asarray(f, float) - w)
    d = np.sin(a / up)
    small = np.abs(d) < 1e-14
    k = np.round((np.asarray(f, float) - w) / up)
    sign = np.where((k * (up - 1)) % 2 == 0, 1.0, -1.0)
    return np.where(small, sign, np.sin(a) / np.where(small, 1, up * d))

def comb_gain(f, up, order, band):
    """Zero-phase gain of the whole comb, 1 at f = 0."""
    g = np.ones_like(np.asarray(f, float)); g0 = 1.0
    for w in nodes(order, band):
        g = g * box_gain(f, up, w); g0 *= box_gain(0.0, up, w)
    return g / g0

def droop_fir(half, up, order, band, extra=lambda f: 1.0):
    """Symmetric FIR p[-half..half] at Fi with p*comb = 1 at half+1 Chebyshev points (in cos w) of the band, then DC gain 1."""
    lo = np.cos(2 * np.pi * band)
    i = np.arange(half + 1)
    x = (1 + lo) / 2 + (1 - lo) / 2 * np.cos((2 * i + 1) * np.pi / (2 * half + 2))
    f = np.arccos(x) / (2 * np.pi)
    return x, f, 1 / (comb_gain(f, up, order, band) * extra(f))

def db(x): return 20 * np.log10(np.maximum(np.abs(x), 1e-300))
