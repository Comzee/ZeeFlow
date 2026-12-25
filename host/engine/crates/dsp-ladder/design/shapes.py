#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""The filters of `ladder-quiet` and `ladder-lifted`, one for each rate.

    python3 shapes.py            designs all twelve, prints how far each is from the limit and its figures beside the shaper it replaces (half a minute)
    python3 shapes.py write      the same, and writes ../src/shapes.rs
    python3 shapes.py 44100      only this rate
    python3 shapes.py ear        the limit for a filter of any order if only hearing counted, with no more noise in all than the older shaper
    python3 shapes.py check      figures of the filters in ../src/shapes.rs, on a grid the design never saw

**The question.** Let S(f) be the noise power at each frequency, L = ln S. A filter in a rounding loop can give any S whose mean of L over all
frequencies is that of the bare rounding error (Gerzon and Craven). All demands are sums of S with weights: noise of one hearing band
against the threshold, noise to 20 kHz, from 20 to 40 and to 100 kHz, noise in all. A sum of exp(L) is convex in L, so "meet all demands, by
the largest equal margin" has **one answer**, for a filter of any order. It is S = constant / (sum of the demands' weights, each times its
price), and the prices are found by raising those of the demands that are met worst.

**The filter.** With the prices fixed, the best filter of order N makes the mean of weight x |B/A|^2 least. For fixed poles that is linear least
squares in the zeros. The poles are searched from 12 random starts; the limit from above says how much is left to win.
Needs numpy and scipy."""
import os
import re
import sys
import time
import numpy as np
from scipy.optimize import minimize
from hearing import HERE, RATES, db, erb, figures, grid, keenest, power, present, threshold

ORDER, STARTS = 8, 12
VARIANCE = 1 / 6                          # of rounding with rectangular dither of one step, in step^2; triangular: 1/4
STEP2 = 2.0 ** -30 / 0.5                  # one 16-bit step^2 against a full-scale sine
# Full scale in dB SPL up to which each hearing band of the noise of 16-bit words shall be under the lower of two curves of the threshold.
# SOURCE: own | the ear first where it can hear the noise (to 96 kHz); from 176.4 kHz on enough for 130 dB SPL and a listener 15 dB keener
#         than the median, and what is left goes into less ultrasound. From 705.6 kHz on no less than the deepest shaper that was there
EAR = {44100: 117.5, 48000: 119, 88200: 129, 96000: 131, 176400: 146, 192000: 149, 352800: 155, 384000: 158, 705600: 184, 768000: 187, 1411200: 192.5, 1536000: 196}
OLD = lambda fs: [RATES[fs]] + ['clear-24-even'] * (500000 < fs < 1e6)
# How much better than the best old shaper at that rate each figure has to be at least, in dB, before the common margin is counted.
MORE = {'0-10k': 0, '0-20k': 0, 'ear sum': 0, '20-40k': 0, '20-100k': 0, 'all': 0, 'after 100k': 0, '20-25k': 0, '40-60k': 0, '60-100k': 0}


def nodes(fs):
    """Gauss points on strips from 0 to fs/2, none wider than 1/28 of it, and their weights; the weights sum to 1."""
    top = fs / 2
    marks = [0, 60, 200, 500, 1000, 2000, 3500, 5000, 7000, 9000, 11000, 13000, 14500, 16000, 17000, 18000, 19000, 20000]
    marks += [v for v in (20500, 21500, 24000, 30000, 45000, 70000, 110000, 180000, 300000, 450000) if v < 0.97 * top] + [top]
    marks = np.concatenate([np.linspace(a, b, int(np.ceil((b - a) / top * 28)) + 1)[:-1] for a, b in zip(marks, marks[1:])] + [[top]])
    x, g = np.polynomial.legendre.leggauss(12)
    return np.concatenate([a + (b - a) * (x + 1) / 2 for a, b in zip(marks, marks[1:])]), np.concatenate([g * (b - a) / 2 for a, b in zip(marks, marks[1:])]) / top


def prices(fs, ear=None):
    """The weight of each frequency in the one best answer, the noise there, and the margin all demands are met by. With `ear`, a level in dB SPL,
    only two things are asked for: the hearing bands are silent up to it, and the noise in all is that of the older shaper."""
    f, w = nodes(fs)
    strip = lambda lo, hi: ((f >= lo) & (f < hi)).astype(float)
    weights = {'0-10k': strip(0, 1e4), '0-20k': strip(0, 2e4), 'ear sum': strip(0, 2e4) * 10 ** (-threshold(f) / 10), '20-40k': strip(2e4, 4e4),
               '20-100k': strip(2e4, 1e5), 'all': np.ones_like(f), 'after 100k': 1 / (1 + (f / 1e5) ** 4)}
    weights.update({'%d-%dk' % (a, b): strip(a * 1e3, b * 1e3) for a, b in ((20, 25), (40, 60), (60, 100)) if b * 1e3 < fs / 2 and fs > 100000})
    before = [power(present(n, fs), f / fs) / 4 for n in OLD(fs)]
    if ear is not None:
        weights = {'all': weights['all']}
    demands = [u / (min((n * u * w).sum() for n in before) * 10 ** (-MORE[k] / 10)) for k, u in weights.items()]
    for c in np.geomspace(50, 17500, 70):
        demands.append(1 / (1 + ((f - c) / (erb(c) / 2)) ** 12) / (10 ** ((keenest(np.array(c)) - (EAR[fs] if ear is None else ear)) / 10) / STEP2))
    demands = np.array(demands)
    price = np.ones(len(demands)) / len(demands)
    for i in range(400):
        weight = price @ demands
        log = -np.log(weight)
        noise = np.exp(log - (log * w).sum()) * VARIANCE
        used = (demands * noise * w).sum(1)
        price = price * used ** (1.2 / (1 + i / 60))
        price /= price.sum()
    return f, w, weight, noise, -db(used.max())


def only_hearing(fs):
    """How loud full scale could be with silent noise if ultrasound did not count, for a filter of any order."""
    low, high = 90.0, 260.0
    while high - low > 0.1:
        middle = (low + high) / 2
        low, high = (middle, high) if prices(fs, middle)[4] > 0 else (low, middle)
    return low


class Fit:
    def __init__(self, fs, f, w, weight):
        self.root = np.sqrt(weight * w)
        self.back = np.exp(-2j * np.pi * f / fs)
        self.limit = np.exp((np.log(weight) * w).sum())
        columns = np.array([self.back * (1 - self.back) ** k for k in range(ORDER)]).T      # powers of 1 - 1/z stay apart at high rates
        self.scale = np.abs(columns).max(0)
        self.columns = columns / self.scale
        radius = max(0.94, 1 - 0.2 * 2 * np.pi * 20000 / fs)                                # a peak between the points would cheat
        self.bounds = [(-np.arctanh(2 * radius / (1 + radius ** 2)), np.arctanh(2 * radius / (1 + radius ** 2)))] * (ORDER // 2) + [(-1.2, np.arctanh(radius ** 2))] * (ORDER // 2)

    def zeros_for(self, p):
        """Best zeros for these poles; p holds two reflection coefficients for each pair, unbounded. So every filter is stable."""
        k1, k2 = np.tanh(p[:ORDER // 2]), np.tanh(p[ORDER // 2:])
        bottom = np.prod([1 + a * (1 + b) * self.back + b * self.back ** 2 for a, b in zip(k1, k2)], 0)
        m = self.columns * (self.root / bottom)[:, None]
        m, y = np.concatenate([m.real, m.imag]), -np.concatenate([(self.root / bottom).real, (self.root / bottom).imag])
        size = np.linalg.norm(m, axis=0)
        c = np.linalg.lstsq(m / size, y, rcond=1e-15)[0]
        return m / size @ c - y, c / size, k1, k2

    def cost(self, p):
        r, _, k1, k2 = self.zeros_for(p)
        value, r, slope = r @ r, r[:len(r) // 2] + 1j * r[len(r) // 2:], []
        for a, b in zip(k1, k2):                                                             # the zeros are best, so only the poles count
            slope.append((1 + b) * self.back * (1 - a * a) / (1 + a * (1 + b) * self.back + b * self.back ** 2))
        for a, b in zip(k1, k2):
            slope.append((a * self.back + self.back ** 2) * (1 - b * b) / (1 + a * (1 + b) * self.back + b * self.back ** 2))
        return np.log(value / self.limit), np.array([-2 * (np.conj(r) * s * r).real.sum() / value for s in slope])

    def search(self, seed):
        rng, found = np.random.default_rng(seed), []
        for _ in range(STARTS):
            r, t = rng.uniform(0.2, 0.9, ORDER // 2), rng.choice([1, 0.3, 0.1], ORDER // 2) * rng.uniform(0, np.pi, ORDER // 2)
            a, b = -2 * r * np.cos(t), r * r
            p = np.clip(np.concatenate([np.arctanh(a / (1 + b)), np.arctanh(b)]), *np.array(self.bounds).T)
            o = minimize(self.cost, p, jac=True, method='L-BFGS-B', bounds=self.bounds, options=dict(maxiter=800, maxfun=1200))
            found.append((o.fun, tuple(o.x)))
        found.sort()
        _, c, k1, k2 = self.zeros_for(np.array(found[0][1]))
        top, factor = np.zeros(ORDER + 1), np.ones(1)
        top[0] = 1
        for k in range(ORDER):
            top[1:k + 2] += c[k] / self.scale[k] * factor
            factor = np.convolve(factor, [1, -1])
        return np.roots(top), np.concatenate([np.roots([1, a * (1 + b), b]) for a, b in zip(k1, k2)]), [v[0] * 10 / np.log(10) for v in found]


def sections(roots):
    """Pairs of roots as (c1, c2) of 1 + c1/z + c2/z^2, the nearest to 1 first."""
    roots = np.asarray(roots, complex)
    pairs = [(abs(r - 1), -2 * r.real, abs(r) ** 2) for r in roots if r.imag > 1e-9]
    real = sorted(r.real for r in roots if abs(r.imag) <= 1e-9)[::-1]
    pairs += [(abs(a - 1), -(a + b), a * b) for a, b in zip(real[::2], real[1::2])]
    return [p[1:] for p in sorted(pairs)]


def response(b, a, turns):
    z = np.exp(-2j * np.pi * np.asarray(turns))
    return np.abs(np.prod([(1 + p[0] * z + p[1] * z * z) / (1 + q[0] * z + q[1] * z * z) for p, q in zip(b, a)], 0)) ** 2


def reach(b, a, n=200000):
    """Sum of the sizes of the impulse response: the farthest a word can be from the music, in steps, when no error is larger than one."""
    from scipy.signal import sosfilt
    x = np.zeros(n)
    x[0] = 1
    return np.abs(sosfilt([[1, *p, 1, *q] for p, q in zip(b, a)], x)).sum()


def compare(fs, b, a, bits=16):
    f, w = grid(fs, 7919)
    mine = figures(response(b, a, f / fs) * VARIANCE / (fs / 2), f, w, bits)
    rows = [(n, figures(power(present(n, fs), f / fs) / 4 / (fs / 2), f, w, bits)) for n in OLD(fs)]
    for name, r in rows + [('new', mine)]:
        print('  %-14s' % name + ''.join('%11.1f' % v for v in r.values()))
    lift, places = [], np.arange(20000, min(1e5, fs / 2) - 4999, 1000)
    for lo in places:                                                                        # strips of 5 kHz: single zeros of the old one are no measure
        x = np.linspace(lo, lo + 5000, 201)
        lift.append(db((response(b, a, x / fs) * VARIANCE).sum()) - db((power(present(RATES[fs], fs), x / fs) / 4).sum()))
    if lift:
        print('  in strips of 5 kHz from 20 to 100 kHz against %s: %+.1f to %+.1f dB, highest at %.0f kHz' % (RATES[fs], min(lift), max(lift), places[int(np.argmax(lift))] / 1e3 + 2.5))


HEAD = '%6d Hz        ' + ''.join('%11s' % n for n in ('silent to', 'Terhardt', 'ear sum', 'A', '0-10k', '0-20k', '20-40k', '20-100k', 'all', '100k LP', 'folded', 'peak'))


def table():
    text = open(os.path.join(HERE, '../src/shapes.rs')).read()
    for block in re.findall(r'Shape \{(.*?)\n    \}', text, re.S):
        numbers = [float(v) for v in re.findall(r'-?\d+\.\d+(?:e-?\d+)?|(?<=rate_hz: )\d+', block)]
        yield int(numbers[0]), np.array(numbers[1:1 + ORDER]).reshape(-1, 2), np.array(numbers[1 + ORDER:1 + 2 * ORDER]).reshape(-1, 2), numbers[1 + 2 * ORDER]


if __name__ == '__main__':
    print('Noise of 16-bit words. "silent to": full scale in dB SPL up to which every hearing band of the noise is under the threshold. Others: dB against one step^2')
    if sys.argv[1:] == ['check']:
        for fs, b, a, far in table():
            print(HEAD % fs)
            compare(fs, b, a)
            print('  farthest from the music: %.2f steps (table %.2f); largest pole %.4f, zero %.4f' % (reach(b, a), far, max(np.sqrt(np.maximum(a[:, 1], 0))), max(np.sqrt(np.abs(b[:, 1])))))
        sys.exit()
    if sys.argv[1:] == ['ear']:
        for fs in (44100, 48000, 88200, 96000, 176400, 352800):
            print('%6d Hz: silent to %.1f dB SPL by both curves of the threshold' % (fs, only_hearing(fs)), flush=True)
        sys.exit()
    out, only = [], [int(v) for v in sys.argv[1:] if v.isdigit()]
    for fs in only or RATES:
        began = time.time()
        f, w, weight, noise, margin = prices(fs)
        zeros, poles, found = Fit(fs, f, w, weight).search(1)
        b, a = sections(zeros), sections(poles)
        b, a = np.array(b), np.array(a)
        print(HEAD % fs)
        compare(fs, b, a)
        print('  any order could meet all demands by %.2f dB; order %d is %.2f dB from that. Starts: %s   %.1f s' % (margin, ORDER, found[0], ' '.join('%.2f' % v for v in found), time.time() - began), flush=True)
        row = lambda m: '[' + ', '.join('[%r, %r]' % (float(p), float(q)) for p, q in m) + ']'
        out.append('    Shape {\n        rate_hz: %d,\n        b: %s,\n        a: %s,\n        reach: %.3f,\n    },' % (fs, row(b), row(a), reach(b, a)))
    if sys.argv[1:] == ['write']:
        open(os.path.join(HERE, '../src/shapes.rs'), 'w').write('''// SPDX-License-Identifier: MIT
//! The filters, one for each rate. Written by design/shapes.py; do not change by hand.

/// Four sections (1 + b1/z + b2/z^2) / (1 + a1/z + a2/z^2) in a row, which shape the rounding error.
pub struct Shape {
    pub rate_hz: u32,
    pub b: [[f64; 2]; 4],
    pub a: [[f64; 2]; 4],
    /// Sum of the sizes of the impulse response: with errors of at most one step, no word is farther than this from the music.
    pub reach: f64,
}

// SOURCE: own | design/shapes.py
#[rustfmt::skip]
pub const SHAPES: [Shape; %d] = [
%s
];
''' % (len(out), '\n'.join(out)))
