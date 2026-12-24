#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""The numbers in src/design.rs that are not a plain formula, made again.   python3 constants.py   (needs mpmath and numpy; seconds)

1. `fir-4`: the least-squares shaper, its search, and its two sections.
2. `slope-5`: the poles of the factorial rule, and why five of the fifteen are enough.
3. `deep-5`, `deep-9`: how far to pull the zeros down.
"""
import mpmath as mp
import numpy as np

mp.mp.dps = 110                                             # the poles of part 2 crowd around 1
M = mp.mpf
F = np.linspace(0, 0.5, 65537)
Z = np.exp(2j * np.pi * F)
db = lambda p: 10 * np.log10(np.maximum(p, 1e-300))


def figures(label, rate, h):
    g = abs(h) ** 2
    mean = lambda top: db(g[F <= top / rate].mean())
    print(f'   {label:22} {db(g.max()):6.1f} {db(g.mean()):6.1f} {mean(10e3):7.1f} {mean(20e3):7.1f} {db(g[np.searchsorted(F, 20e3 / rate)]):7.1f}')


HEAD = '                            peak  total   0-10k   0-20k  at 20k     dB relative to flat triangular dither'

# ---------------------------------------------------------------------------------------------- 1. fir-4
# SOURCE: common | least squares: noise in the whole band plus `weight` times the noise up to `edge` (cycles per sample).
# The Fourier integrals give the normal equations; the leading tap stays 1.
def fir(edge, weight, order=4):
    r = lambda k: int(k == 0) + weight * 2 * M(edge) * mp.sincpi(2 * M(edge) * k)
    gram = mp.matrix([[r(i - j) for j in range(order)] for i in range(order)])
    return [M(1)] + list(mp.lu_solve(gram, mp.matrix([-r(i + 1) for i in range(order)])))


print('1. fir-4 at 88.2 kHz. Rule: peak at most +10 dB, still below the flat floor at 20 kHz, then least noise in 0-20 kHz.')
print(HEAD)
for edge in ('0.20', '0.23', '0.25'):
    for weight in (25, 50, 100):
        taps = [float(t) for t in fir(edge, weight)]
        figures(f'edge {edge} weight {weight}', 88200, sum(t * Z ** -k for k, t in enumerate(taps)))
roots = sorted(mp.polyroots(fir('0.23', 50), maxsteps=500, extraprec=200), key=lambda r: (mp.re(r), mp.im(r)))
print('   the choice, 0.23 and 50, as sections 1 + b1/z + b2/z^2:')
for r, q in ([r for r in roots if abs(mp.im(r)) < 1e-50], [r for r in roots if abs(mp.im(r)) > 1e-50]):
    print(f'      b = [{float(-mp.re(r + q))!r}, {float(mp.re(r * q))!r}]')

# ---------------------------------------------------------------------------------------------- 2. slope-5
# SOURCE: own | a chain of 15 integrators whose k-th gain is 2/k! times the one before. The published curve of a
# shaper described as fifteenth order (GoldenSound, head-fi post 17974612, 2024) lies within 0.9 dB of it at all 13 readings.
coefficient = [M(1)]
for k in range(1, 16):
    coefficient.append(coefficient[-1] * 2 / mp.factorial(k))
poles = [1 + r for r in mp.polyroots(coefficient, maxsteps=1500, extraprec=200)]
pair = [p for p in poles if mp.im(p) > 1e-50]
real = sorted((mp.re(p) for p in poles if abs(mp.im(p)) < 1e-50), key=lambda p: -abs(1 - p))
assert len(pair) == 1 and len(real) == 13
print('\n2. slope-5. Zeros all at 0 Hz. One pole pair and 13 real poles; the corner of each at 705.6 kHz:')
print(f'   pair {float(mp.re(pair[0]))!r} +- {float(mp.im(pair[0]))!r} i')
for p in real:
    print(f'   real {float(p)!r:24} {float((1 - p) * 705600 / (2 * mp.pi)):12.4g} Hz')


def slope(n):                                                # the pair and the n lowest real poles
    h = (Z - 1) ** 2 / ((Z - complex(pair[0])) * (Z - complex(pair[0]).conjugate()))
    for p in real[:n]:
        h = h * (Z - 1) / (Z - float(p))
    return h


f = F * 705600
whole = slope(13)
print(HEAD)
for n in (1, 2, 3, 5, 13):
    figures(f'order {n + 2}', 705600, slope(n))
    d = abs(db(abs(slope(n)) ** 2) - db(abs(whole) ** 2))
    print(f'      differs from order 15 by at most {d[f >= 20].max():.2g} dB from 20 Hz, {d[f >= 1000].max():.2g} dB from 1 kHz')
kHz = np.array([22, 30, 44.1, 60, 88.2, 100, 120, 145, 176, 200, 250, 300, 345])
published = np.array([-35.7, -28.6, -18.0, -11.1, -1.1, 3.0, 9.7, 16.3, 13.2, 10.8, 9.0, 8.1, 7.4])
ours = np.interp(kHz * 1e3, f, db(abs(slope(3)) ** 2))
print('   kHz      ' + ''.join(f'{k:7g}' for k in kHz))
print('   published' + ''.join(f'{v:7.1f}' for v in published))
print('   order 5  ' + ''.join(f'{v:7.1f}' for v in ours) + f'   largest difference {abs(ours - published).max():.2f} dB')


# ---------------------------------------------------------------------------------------------- 3. deep-5, deep-9
# SOURCE: common | Chebyshev type II high-pass, bilinear transform. SOURCE: own | the respaced zeros
def pulled(order, rate, ripple_db, pull):
    band = np.pi * 20e3 / rate
    mu = np.arcsinh(np.sqrt(10 ** (ripple_db / 10) - 1)) / order
    h = np.ones(len(Z), complex)
    for k in range(order):
        t = np.pi * (2 * k + 1) / (2 * order)
        s = np.tan(band) * (-np.sinh(mu) * np.sin(t) + 1j * np.cosh(mu) * np.cos(t))
        u = np.arctan(np.tan(band) * np.cos(t)) / band       # 0 at 0 Hz, 1 at the band edge
        h *= (Z - np.exp(2j * band * np.sign(u) * abs(u) ** pull)) / (Z - (1 + s) / (1 - s))
    return h


print('\n3. Pulling the zeros of a shelf towards 0 Hz: angle -> edge * (angle / edge)^pull. pull 1 is the plain Chebyshev filter.')
print('   deep-5: peak at most +7, total at most +6, 0-20 kHz at least -35, then least noise in 0-10 kHz.')
print('   deep-9: peak at most +12, total at most +10, 0-20 kHz at least -30, at most -20 at 20 kHz, then the same.')
print(HEAD)
for order, rate in ((5, 352800), (9, 176400)):
    for ripple in (34, 38, 40, 42):
        for pull in (1, 1.25, 1.5, 2):
            figures(f'order {order}, {ripple} dB, {pull}', rate, pulled(order, rate, ripple, pull))
