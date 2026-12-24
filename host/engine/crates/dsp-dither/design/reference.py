#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""The whole quantiser in 60-digit arithmetic, written from the formulas and not from the Rust code.
python3 reference.py > ../tests/reference.txt    (needs mpmath; half a minute)     Each line: mode rate bits seed channel, a checksum of 1500 words, the first four words."""
import mpmath as mp
import generator

mp.mp.dps = 60
SAMPLES = 1500
test_input = lambda n: ((n * 40503 + 12345) % 65536 - 32768) / 40000      # one rounding, the same in every IEEE language


# SOURCE: common | Chebyshev type II high-pass and bilinear transform
def shelf(order, edge, gain):
    """Poles and zeros by the textbook formulas; the recursion below runs on their polynomials, not on sections."""
    w = mp.tan(mp.pi * edge)
    angle = [mp.pi * (2 * k + 1) / (2 * order) for k in range(order)]
    z = lambda s: (1 + s) / (1 - s)
    zeros = [z(mp.mpc(0, w * mp.cos(a))) for a in angle]
    poles = lambda mu: [z(mp.mpc(-w * mp.sinh(mu) * mp.sin(a), w * mp.cosh(mu) * mp.cos(a))) for a in angle]
    reached = lambda mu: mp.fprod(abs(-1 - a) / abs(-1 - b) for a, b in zip(zeros, poles(mu)))
    lo, hi = mp.mpf(0), mp.mpf(50)
    for _ in range(190):
        mu = (lo + hi) / 2
        lo, hi = (mu, hi) if reached(mu) < gain else (lo, mu)
    return zeros, poles(lo)


def pulled(order, edge, ripple_db, pull):
    w = mp.tan(mp.pi * edge)
    mu = mp.asinh(mp.sqrt(mp.mpf(10) ** (mp.mpf(ripple_db) / 10) - 1)) / order
    zeros, poles = [], []
    for k in range(order):
        a = mp.pi * (2 * k + 1) / (2 * order)
        s = w * mp.mpc(-mp.sinh(mu) * mp.sin(a), mp.cosh(mu) * mp.cos(a))
        u = mp.atan(w * mp.cos(a)) / (mp.pi * edge)
        zeros.append(mp.expjpi(2 * edge * mp.sign(u) * abs(u) ** pull))
        poles.append((1 + s) / (1 - s))
    return zeros, poles


def fir():
    r = lambda k: int(k == 0) + 100 * mp.mpf('0.23') * mp.sincpi(2 * mp.mpf('0.23') * k)
    gram = mp.matrix([[r(i - j) for j in range(4)] for i in range(4)])
    return [mp.mpf(1)] + list(mp.lu_solve(gram, mp.matrix([-r(i + 1) for i in range(4)])))


def slope_poles():
    c = [mp.mpf(1)]
    for k in range(1, 16):
        c.append(c[-1] * 2 / mp.factorial(k))
    with mp.workdps(110):
        roots = mp.polyroots(c, maxsteps=1500, extraprec=200)
    return [1 + r for r in sorted(roots, key=lambda r: -abs(r))[:5]]      # the pair and the three lowest real poles


def polynomial(roots):
    c = [mp.mpc(1)]
    for r in roots:
        c = [a - r * b for a, b in zip(c + [0], [0] + c)]
    return [mp.re(v) for v in c]


# SOURCE: own | the sections printed by published.py: b1 b2 a1 a2 of (1 + b1/z + b2/z^2) / (1 + a1/z + a2/z^2)
PUBLISHED = {
    'tilt-4': ['-1.0618 0.325 0 0', '0.0697 0.2346 0 0'],
    'step-5': ['-2 1 -1.5008 0.5971', '-1.9363 0.9659 -1.5771 0.7444', '-1 0 -0.9625 0'],
    'step-9': ['-1.8458 0.9227 -1.4864 0.8093', '0.706 0.3577 0 0', '-0.5087 0.3379 0 0', '0.4868 -0.1694 0 0', '-1 0 0 0'],
}


def times(p, q):
    out = [mp.mpf(0)] * (len(p) + len(q) - 1)
    for i, a in enumerate(p):
        for j, b in enumerate(q): out[i + j] += a * b
    return out


def error_filter(mode, rate):
    if mode in PUBLISHED:
        top, bottom = [mp.mpf(1)], [mp.mpf(1)]
        for section in PUBLISHED[mode]:
            b1, b2, a1, a2 = map(mp.mpf, section.split())
            top, bottom = times(top, [mp.mpf(1), b1, b2]), times(bottom, [mp.mpf(1), a1, a2])
        return top, bottom
    band = min(mp.mpf(20000), rate * mp.mpf(20) / mp.mpf('88.2')) / rate
    level = lambda text: mp.mpf(10) ** (mp.mpf(text) / 20)
    if mode == 'peak-1':
        return [mp.mpf(1), -mp.mpf('0.65')], [mp.mpf(1), mp.mpf('0.65')]
    if mode == 'fir-4':
        return fir(), [mp.mpf(1)] + [mp.mpf(0)] * 4
    if mode == 'deep-5':
        zeros, poles = pulled(5, mp.mpf(20) / mp.mpf('352.8'), 40, 2)
        return polynomial(zeros), polynomial(poles)
    if mode == 'deep-9':
        zeros, poles = pulled(9, mp.mpf(20) / mp.mpf('176.4'), 38, mp.mpf('1.25'))
        return polynomial(zeros), polynomial(poles)
    if mode == 'slope-5':
        return polynomial([1] * 5), polynomial(slope_poles())
    parts = {'shelf-1': [(1, band, mp.mpf(2))], 'slope-4': [(2, band / 3, level('2.5')), (2, band, level('5.5'))], 'shelf-5': [(5, band, level(5))], 'shelf-9': [(9, band, level(8))],
             'slope-15': [(3, max(mp.mpf('0.0475'), band), level(9)), (12, band, level('0.75'))]}.get(mode, [])
    zeros, poles = [], []
    for p in parts:
        a, b = shelf(*p)
        zeros += a
        poles += b
    return polynomial(zeros), polynomial(poles)


# SOURCE: own | the definitions in docs/dsp/dither.md, not the Rust code
def dither(mode, s, last):
    uniform = lambda: mp.mpf((v := generator.draw(s)) - (2 ** 64 if v >> 63 else 0)) / 2 ** 64
    triangle = lambda: mp.mpf(((v := generator.draw(s)) >> 32) - (v & 0xffffffff)) / 2 ** 32
    if mode == 'rounding':
        return mp.mpf(0)
    if mode == 'rectangular':
        return uniform()
    if mode == 'bell-narrow':
        return mp.mpf(bin(generator.draw(s)).count('1') - 32) / 24 + uniform()
    if mode == 'triangular-high':
        new = uniform()
        old, last[0] = last[0], new
        return new - old
    if mode == 'gaussian':
        a, b = ((mp.mpf(generator.draw(s) >> 12) + mp.mpf('0.5')) / 2 ** 52 for _ in range(2))
        return mp.mpf('0.65') * mp.sqrt(-2 * mp.log(a)) * mp.cos(2 * mp.pi * b)
    if mode == 'bell':
        coins = (bin(generator.draw(s)).count('1') - 32) / mp.sqrt(192)
        return coins + triangle()
    return triangle()


def run(mode, rate, bits, seed, channel):
    b, a = error_filter(mode, rate)
    s = generator.stream(seed, channel)
    last = [0]
    if mode == 'triangular-high':
        dither(mode, s, last)                       # the first value only primes the difference
    raw, shaped = [mp.mpf(0)] * (len(b) - 1), [mp.mpf(0)] * (len(b) - 1)      # past errors before and after the filter
    words = []
    for n in range(SAMPLES):
        x = mp.mpf(test_input(n)) * 2 ** (bits - 1)
        owed = mp.fsum([p * q for p, q in zip(b[1:], raw)] + [-p * q for p, q in zip(a[1:], shaped)])
        word = int(mp.nint(x + owed + dither(mode, s, last)))
        raw, shaped = ([word - x - owed] + raw)[:-1], ([word - x] + shaped)[:-1]
        words.append(max(-2 ** (bits - 1), min(2 ** (bits - 1) - 1, word)) << (32 - bits))
    return words


def checksum(words):
    h = 0
    for w in words:
        h = (h * 1099511628211 + (w & 0xffffffff)) % 2 ** 64
    return h


if __name__ == '__main__':
    for mode, rates in (('rounding', [705600]), ('rectangular', [705600]), ('triangular', [705600]), ('bell', [705600]), ('triangular-high', [705600]),
                        ('gaussian', [705600]), ('peak-1', [88200, 192000]), ('fir-4', [88200, 192000]), ('deep-5', [352800, 768000]), ('deep-9', [176400, 192000, 768000]),
                        ('slope-5', [192000, 352800, 705600, 768000, 1536000]), ('shelf-1', [176400, 192000]), ('slope-4', [44100, 88200, 192000]), ('shelf-5', [352800, 705600, 768000]),
                        ('shelf-9', [88200, 176400, 192000, 768000]), ('slope-15', [192000, 352800, 705600, 768000, 1536000]), ('bell-narrow', [705600]), ('tilt-4', [88200, 192000]),
                        ('step-5', [88200, 705600]), ('step-9', [88200, 352800])):
        for rate in rates:
            for bits, seed, channel in ((16, 1, 0), (20, 7, 1), (24, 2 ** 64 - 1, 2), (32, 0, 5)):
                words = run(mode, rate, bits, seed, channel)
                print(mode, rate, bits, seed, channel, checksum(words), *words[:4], flush=True)
