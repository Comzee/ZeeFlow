#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""The parabola of the ramp filters, and three windows at equal edges.   python3 windows.py   (needs numpy, scipy)

Part 1: c of 1 - c u^2 by the closed form in dsp-fir-tools' window.rs and by integration. Part 2: depth against beta. Part 3: filters with
the -0.1 and -100 dB points of ramp-sharp at 44.1 kHz and 250 dB of depth; how long each window must be, and how it rings."""
import numpy as np
from scipy.fft import rfft
from scipy.integrate import quad
from scipy.special import ive

kaiser = lambda beta: lambda u: ive(0, beta * np.sqrt(np.clip(1 - u * u, 0, 1))) * np.exp(beta * (np.sqrt(np.clip(1 - u * u, 0, 1)) - 1)) / ive(0, beta)


def closed(beta):
    i1 = 1 - 1 / beta
    return beta * i1 / (3 * (1 - 3 * i1 / beta))


def ramp(beta):
    return lambda u, k=kaiser(beta), c=closed(beta): (1 - c * u * u) * k(u)


def twin(beta, spread):
    return lambda u, k=kaiser(beta): np.cos(np.pi * spread * u / 2) * k(u)


def curve(window, length, cut, grid=16, n=2 ** 21):
    x = np.arange(-grid * length // 2, grid * length // 2 + 1) / grid
    h = cut * np.sinc(cut * x) * window(2 * x / length)
    return x, h, 20 * np.log10(np.abs(rfft(h, n)) / grid + 1e-30), grid * 44.1 / n


def edges(window, length, cut):
    x, h, a, step = curve(window, length, cut)
    last = [np.nonzero(a > level)[0][-1] * step for level in (-.1, -100)]
    null = int(last[1] / step) + np.nonzero(np.diff(a[int(last[1] / step) + 1:]) > 0)[0][0]
    ring = [(x[np.abs(h) > cut * 10. ** (-level / 20)][-1] - 1 / cut) / 44.1 for level in (60, 100, 140)]
    return last, a[null + 1:].max(), ring


print('1. c for beta 32: closed form %.6f, by integration %.6f; the window changes sign at u = %.3f' % (
    closed(32), quad(lambda u: u ** 2 * kaiser(32)(u), 0, 1, epsabs=0, epsrel=1e-11, points=[.2, .4])[0] / quad(lambda u: u ** 4 * kaiser(32)(u), 0, 1, epsabs=0, epsrel=1e-11, points=[.2, .4])[0], closed(32) ** -.5))
print('2. beta: highest lobe, dB | width from -0.1 to -100 dB, in bins (one bin = lower rate / length)')
for beta in (22, 28, 32, 36):
    (a, b), lobe, _ = edges(ramp(beta), 512, .9535)
    print(f'   {beta}: {lobe:7.1f} | {(b - a) * 512 / 44.1:5.1f}')
(low, high), _, _ = edges(ramp(32), 512, .9535)
print(f'3. -0.1 dB at {low:.3f}, -100 dB from {high:.3f} kHz: length, highest lobe, ringing above -60 / -100 / -140 dB in ms')
for name, window in (('Kaiser, beta 27.2', kaiser(27.2)), ('parabola, beta 32', ramp(32)), ('cosine, beta 32.6', twin(32.61755, 3.74496))):
    (a, b), _, _ = edges(window, 512, .9535)
    length = 2 * round(512 * (b - a) / (high - low) / 2)
    cut = .9535 + (low + high - sum(edges(window, length, .9535)[0])) / 44.1
    _, lobe, ring = edges(window, length, cut)
    print(f'   {name}: {length}, {lobe:.0f} dB, ' + ' / '.join(f'{r:.2f}' for r in ring))
