#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Why these windows, and what else they were compared with.   python3 windows.py   (needs numpy; half a minute, 300 MB)

1. What each window gives a very long sinc: edge width, depth, ringing. 80-bit arithmetic.
2. Which windows and lengths reproduce the published figures of filters that do the same job.
3. The sum of the taps, which is why the crate does not normalise them.
"""
import numpy as np

LD = np.longdouble
PI = LD('3.14159265358979323846264338327950288')
db = lambda x: 20 * np.log10(np.maximum(np.abs(x).astype(float), 1e-30))

# Heinzel, Ruediger, Schilling 2002, eq. (194) and the sections on HFT223D and HFT196D; signs turned positive by counting from the centre
HFT248D = '1 1.985844164102 1.791176438506 1.282075284005 0.667777530266 0.240160796576 0.056656381764 0.008134974479 0.000624544650 0.000019808998 0.000000132974'
HFT223D = '1 1.98298997309 1.75556083063 1.19037717712 0.56155440797 0.17296769663 0.03233247087 0.00324954578 0.00013801040 0.00000132725'
HFT196D = '1 1.979280420 1.710288951 1.081629853 0.448734314 0.112376628 0.015122992 0.000871252 0.000011896'


def cosines(text):
    c = [LD(t) for t in text.split()]
    return lambda u: sum(a * np.cos(k * PI * u) for k, a in enumerate(c)) / sum(c)


def gauss(sigmas):
    return lambda u: np.exp(-(LD(sigmas) * u) ** 2 / 2)


def i0(x):                                                  # power series of the modified Bessel function I0
    term = total = np.ones_like(x)
    for k in range(1, 90):
        term = term * (x / 2) ** 2 / LD(k) ** 2
        total = total + term
    return total


def kaiser(beta):
    return lambda u: i0(LD(beta) * np.sqrt(np.maximum(1 - u * u, 0))) / i0(np.array([LD(beta)]))[0]


# ---- 1. The edge of a very long windowed sinc: T(b) = 1/2 - int_0^1 w(u) sin(pi b u)/(pi u) du is the response b bins above
# the -6 dB point, and one minus the response b bins below it. A bin is output rate / window length. Tanh-sinh quadrature.
s = np.arange(-2200, 2201).astype(LD) * (LD(1) / 512)
q = np.exp(-PI * np.sinh(s))
u = 1 / (1 + q)
weight = LD(1) / 512 * PI * np.cosh(s) * q / (1 + q) ** 2
u, weight = u[weight > 1e-24], weight[weight > 1e-24]


def tail(window, b):
    f = window(u) * weight / (PI * u)
    return np.array([LD(1) / 2 - np.dot(f, np.sin(PI * x * u)) for x in np.atleast_1d(b).astype(LD)])


def edges(window):
    b = np.arange(0, 60, 0.05)
    t = tail(window, b)
    stays = lambda level: b[np.nonzero(np.abs(t) >= 10.0 ** (level / 20))[0][-1]] + 0.05
    first_null = np.nonzero(np.diff(np.abs(t)) > 0)[0]
    first_null = first_null[0] if len(first_null) else len(b) - 1
    return b[np.nonzero(1 - t < 10 ** (-0.1 / 20))[0][-1]] + 0.05, stays(-100), stays(-240), db(t[first_null:]).max()


def ringing(window, k):                                     # envelope of a window over 65536 samples of 44.1 kHz
    n = np.arange(1, 32768)
    e = db(window(n.astype(LD) / LD(32767.5)) / (PI * LD(k) * n.astype(LD)))
    return [n[np.nonzero(e >= lv)[0][-1]] / 44.1 for lv in (-60, -100, -140, -180)]


# ---- 2. Published figures: Sautium, HQPlayer atlas, dataset hqp-atlas v1, 2026-11-19, CC BY 4.0, https://sautium.net/hqplayer/atlas/
# Ringing before the peak above -60, -100, -140 dB and non-zero length, ms, for 44.1 -> 705.6, 48 -> 768, 88.2 -> 705.6, 96 -> 768 kHz
PAIRS = [(44100, 16), (48000, 16), (88200, 8), (96000, 8)]
PUBLISHED = {
    'short': [(5.2, 22.6, 32.6, 78.4), (4.8, 20.7, 30.0, 72.0), (2.6, 11.3, 16.3, 39.2), (2.4, 10.4, 15.0, 36.0)],
    'long': [(7.5, 160.2, 440.6, 1158.8), (6.9, 147.1, 404.8, 1064.7), (3.7, 135.0, 414.4, 1130.7), (3.4, 124.0, 380.7, 1038.8)],
    'late': [(7.2, 161.3, 307.1, 851.3), (6.6, 148.2, 282.1, 782.1), (3.6, 132.3, 288.8, 824.0), (3.3, 121.6, 265.3, 757.1)],
    'early': [(7.7, 163.7, 308.8, 851.3), (7.0, 150.4, 283.7, 782.1), (3.8, 134.9, 290.7, 824.1), (3.5, 124.0, 267.0, 757.1)]}
MIDDLE, LATE, EARLY = (841, 882), (3487, 3528), (547, 588)


def half_filter(edge, window, up, per_sample):              # taps from the peak outwards
    (a, b), n = edge, np.arange(up * (per_sample - 1) // 2 + 1, dtype=np.int64)
    r = np.mod(a * n, 2 * b * up)                           # the angle is reduced in whole numbers
    h = np.empty(len(n), LD)
    h[0] = LD(a) / LD(b)
    h[1:] = np.sin(PI * r[1:].astype(LD) / LD(b * up)) * LD(up) / (PI * n[1:].astype(LD))
    return h * window(n.astype(LD) / (LD(up * (per_sample - 1)) / 2))


def times(h, rate):                                         # as the atlas measures: an impulse of 0.5, stored in 32 bits
    x = np.abs(np.rint(h * LD(2) ** 30)).astype(np.int64)
    lobe = int(np.argmax(np.rint(h * LD(2) ** 30) <= 0)) - 1
    ring = [(np.nonzero(x >= x[0] * 10 ** (-level / 20))[0][-1] - lobe) / rate * 1e3 for level in (60, 100, 140)]
    return ring + [(2 * np.nonzero(x)[0][-1] + 1) / rate * 1e3]


def compare(label, which, edge, window, literal=False):
    missed, worst = 0, 0.0
    for (source, up), published in zip(PAIRS, PUBLISHED[which]):
        per_sample = 4096 if which == 'short' else 65536 if literal else (1 << 20) // up
        off = [abs(a - b) for a, b in zip(times(half_filter(edge, window, up, per_sample), source * up), published)]
        missed += sum(o > 0.0501 for o in off)              # printed to 0.1 ms
        worst = max(worst, max(off))
    print(f'{label:34s} {which:6s} {missed:2d} of 16 missed, worst by {worst:6.2f} ms')


if __name__ == '__main__':
    print('1. 65,536 samples of 44.1 kHz; a bin is 0.67 Hz\n')
    print('window             | -0.1, -100, -240 dB: bins from -6 dB | highest lobe, dB | ringing each side above -60, -100, -140, -180 dB, ms')
    for name, w in [('flat-top HFT248D', cosines(HFT248D)), ('Gauss, 8 sigma', gauss(8)), ('Gauss, 6 sigma', gauss(6)), ('Gauss, 7 sigma', gauss(7)),
                    ('Gauss, 9 sigma', gauss(9)), ('Kaiser, beta 26', kaiser(26)), ('Kaiser, beta 33', kaiser(33))]:
        p, a, c, top = edges(w)
        print(f'{name:18s} | {p:5.2f} {a:6.2f} {c:6.2f}{" (*)" if c > 59 else ""} | {top:7.1f} | ' + ' '.join(f'{r:6.1f}' for r in ringing(w, 0.9535)))
    print('(*) never stays below -240 dB')

    print('\n2. Published times missed\n')
    for name, w in [('flat-top HFT248D', cosines(HFT248D)), ('flat-top HFT223D', cosines(HFT223D)), ('flat-top HFT196D', cosines(HFT196D)), ('Kaiser, beta 28', kaiser(28))]:
        for which in ('short', 'long'):
            compare(name, which, MIDDLE, w)
    compare('HFT248D, 65536 per source sample', 'long', MIDDLE, cosines(HFT248D), literal=True)
    for sigmas in ('7.9', '8', '8.1'):
        compare(f'Gauss, {sigmas} sigma', 'late', LATE, gauss(sigmas))
        compare(f'Gauss, {sigmas} sigma', 'early', EARLY, gauss(sigmas))

    print('\n3. Sum of the taps / ratio - 1, 80-bit arithmetic, 44.1 -> 705.6 kHz\n')
    for name, edge, w, m in [('flattop-short', MIDDLE, cosines(HFT248D), 4096), ('flattop-long', MIDDLE, cosines(HFT248D), 65536),
                             ('gauss-late', LATE, gauss(8), 65536), ('gauss-early', EARLY, gauss(8), 65536)]:
        h = half_filter(edge, w, 16, m)
        print(f'{name:14s} {float((h[0] + 2 * np.sum(h[1:])) / 16 - 1):9.1e}')
