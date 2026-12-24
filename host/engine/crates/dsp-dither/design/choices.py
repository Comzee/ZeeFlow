#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""How the heights and edges of the shelves were chosen.   python3 choices.py   (needs numpy; one minute)

1. `shelf-5`, `shelf-9`: how high, and how close they come to the limit of any filter.
2. `slope-4`: split in two steps that follow the ear.
3. `slope-15`: the split of fifteen orders into a slope and a shelf.
Levels are in dB relative to flat triangular dither at the same word length, unless a line says dBFS.
"""
import numpy as np

db = lambda p: 10 * np.log10(p)
z_of = lambda s: (1 + s) / (1 - s)


def gain(zeros, poles, f):
    z = np.exp(2j * np.pi * np.asarray(f, float))
    g = np.ones(len(z))
    for a, b in zip(zeros, poles):
        g = g * np.abs((z - a) / (z - b))
    return g


# SOURCE: common | Chebyshev type II high-pass, bilinear transform; bisection for the height of the shelf
def shelf(order, edge, height, fs):
    w = np.tan(np.pi * edge / fs)
    th = np.pi * (2 * np.arange(1, order + 1) - 1) / (2 * order)
    zeros, lo, hi = z_of(1j * w * np.cos(th)), 0.0, 50.0
    for _ in range(200):
        mu = (lo + hi) / 2
        poles = z_of(w * (-np.sinh(mu) * np.sin(th) + 1j * np.cosh(mu) * np.cos(th)))
        lo, hi = (mu, hi) if gain(zeros, poles, [0.5])[0] < 10 ** (height / 20) else (lo, mu)
    return zeros, poles


# SOURCE: common | Butterworth poles; zeros at 0 Hz, or at the roots of the Legendre polynomial (least mean power over the band)
def butterworth(order, height, fs, zeros):
    th, lo, hi = np.pi * (2 * np.arange(1, order + 1) - 1) / (2 * order), 1e-6, 1e6
    for _ in range(200):
        w = np.sqrt(lo * hi)
        poles = z_of(w * (-np.sin(th) + 1j * np.cos(th)))
        lo, hi = (w, hi) if gain(np.ones(order), poles, [0.5])[0] < 10 ** (height / 20) else (lo, w)
    return zeros, poles


FINE = (np.arange(100000) + 0.5) / 200000
in_band = lambda zp, fs, top=20e3: db((gain(*zp, FINE) ** 2)[FINE * fs < top].mean())
total = lambda zp: db((gain(*zp, FINE) ** 2).mean())

print('1. Noise in 0-20 kHz of four ways to make a shaper with the same height. No filter of any order gets below the limit.')
# SOURCE: research | docs/research/dsp/06-dither-noise-shaping/noise-shaping-theory-and-limits.md section 4
print('   order  height   kHz    limit   Chebyshev  zeros at 0 Hz  Legendre zeros')
for n, g in ((5, 5), (9, 8)):
    for fs in (176400, 352800, 705600):
        legendre = np.exp(2j * np.pi * 20e3 / fs * np.polynomial.legendre.leggauss(n)[0])
        print('   %5d %5d dB %6.1f  %6.1f  %10.1f  %13.1f  %14.1f' % (n, g, fs / 1e3, -(fs / 2 - 20e3) / 20e3 * g, in_band(shelf(n, 20e3, g, fs), fs),
              in_band(butterworth(n, g, fs, np.ones(n)), fs), in_band(butterworth(n, g, fs, legendre), fs)))
print('\n   Height against depth: noise in 0-20 kHz / total')
print('   order   kHz ' + ''.join('%14s' % ('+%d dB' % g) for g in (4, 5, 6, 7, 8, 10)))
for n, rates in ((5, (192000, 352800, 705600)), (9, (176400, 352800))):
    for fs in rates:
        row = [shelf(n, 20e3, g, fs) for g in (4, 5, 6, 7, 8, 10)]
        print('   %5d %6.1f' % (n, fs / 1e3) + ''.join('%7.1f/%5.1f ' % (in_band(r, fs), total(r)) for r in row))
floor = lambda bits, fs: db(2.0 ** (2 - 2 * bits) / 4 / 0.5 * 2 * 20e3 / fs)
print('   Flat dither in 0-20 kHz: 16 bits at 176.4 kHz %.1f dBFS, 20 bits at 352.8 kHz %.1f dBFS' % (floor(16, 176400), floor(20, 352800)))
# SOURCE: public | Philips TDA1541A (1991) and Burr-Brown PCM1704 (1999) datasheets
print('   Noise of the chips these are for: TDA1541A 110 dB, PCM1704 120 dB below full scale')

print('\n2. slope-4 at 88.2 kHz. Rule: 0-20 kHz at most -5.1, peak at most +8.1 dB (a published fourth-order shaper has -4.9 and +9.1),')
print('   then the least noise weighted by the threshold of hearing.')
# SOURCE: public | ISO 389-7:2005, Table 1, as printed in docs/research/dsp/05-psychoacoustics-audibility/hearing-limits-and-ultrasound.md
# SOURCE: own | 90 dB SPL from 20 kHz up
HZ = [20, 50, 100, 200, 500, 1000, 2000, 3000, 4000, 6000, 8000, 10000, 12500, 14000, 16000, 18000, 20000]
SPL = [78.5, 44.0, 26.5, 14.4, 4.4, 2.4, -1.3, -5.8, -5.4, 4.3, 12.6, 13.9, 12.3, 18.4, 40.2, 73.2, 90]
FS = 88200
f = (np.arange(4000) + 0.5) / 8000
ear = 10 ** (-np.interp(np.log(np.maximum(f * FS, 20)), np.log(HZ), SPL) / 10)
figures = lambda p: (db((ear * p).sum() / ear.sum()), db(p[f * FS < 20e3].mean()), db(p.mean()), db(p.max()))
print('                                               ear   0-20k  total   peak')
print('   one fourth-order shelf, +7 dB            ' + '%7.1f' * 4 % figures(gain(*shelf(4, 20e3, 7, FS), f) ** 2))
found = []
steps = np.arange(1, 7.1, 0.5)
upper = {g: gain(*shelf(2, 20e3, g, FS), f) ** 2 for g in steps}
for edge in (5e3, 20e3 / 3, 8e3):
    for g1 in steps:
        lower = gain(*shelf(2, edge, g1, FS), f) ** 2
        for g2 in steps:
            j = figures(lower * upper[g2])
            if j[1] <= -5.1 and j[3] <= 8.1:
                found.append((j, edge, g1, g2))
for j, edge, g1, g2 in sorted(found)[:5]:
    print('   %.1f kHz +%.1f dB, then 20 kHz +%.1f dB     ' % (edge / 1e3, g1, g2) + '%7.1f' * 4 % j)

print('\n3. slope-15 at 705.6 kHz. Rule: in 0-20 kHz, in total and at the peak no worse than the published curve (four zeros and four')
print('   poles fit it), nowhere from 20 to 90 kHz more than 2 dB above it, then the least total noise.')
FS = 705600
f = (np.arange(6000) + 0.5) / 12000
k = f * FS
# SOURCE: own | four poles fitted in an earlier study to three published plots (GoldenSound 2022 to 2024), within 0.12 dB rms
PUBLISHED = np.ones(4, complex), np.roots([1, -2.01751, 2.01822, -1.35158, 0.39527])
ref = gain(*PUBLISHED, f) ** 2
bands = lambda p: (db(p[k < 20e3].mean()), db(p[(k > 20e3) & (k < 50e3)].mean()), db(p.mean()), db(p.max()))
goal = bands(ref)
print('                                             0-20k  20-50k  total   peak')
print('   the published curve                    ' + '%7.1f' * 4 % goal)
cache = {}


def part(n, edge, g):
    if (n, edge, g) not in cache:
        cache[n, edge, g] = gain(*shelf(n, edge, g, FS), f) ** 2
    return cache[n, edge, g]


slope, cliff, there = [], [], (k > 20e3) & (k < 90e3)
for n in (2, 3, 4, 5):
    for edge in np.arange(0.035, 0.0901, 0.0025):
        for g in np.arange(6, 10.1, 0.5):
            for inner in np.arange(0.5, 2.6, 0.25):
                p = part(n, edge * FS, g) * part(15 - n, 20e3, inner)
                b = bands(p)
                if b[0] <= goal[0] and b[2] <= goal[2] and b[3] <= goal[3]:
                    (slope if db((p / ref)[there].max()) <= 2 else cliff).append((b[2], b, n, edge, g, inner))
show = lambda r: print('   order %d at %.4f fs +%.1f, %d at 20 kHz +%.2f' % (r[2], r[3], r[4], 15 - r[2], r[5]) + '%7.1f' * 4 % r[1])
for r in sorted(slope)[:4]:
    show(r)
print('   without the 2 dB limit: a cliff at 20 kHz')
show(min(cliff))
