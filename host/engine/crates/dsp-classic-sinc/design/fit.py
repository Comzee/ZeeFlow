#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Holds every sinc under a taper in dsp-classic-sinc, dsp-plateau, dsp-short and dsp-cascade against the published measurements.

    python3 fit.py [part of a name]     (needs numpy and scipy; about a minute for all)

For each filter: how far the numbers in the code miss the published -0.1, -3 and -100 dB points (Hz) and the published decay (dB, rms and
largest, every bin down to -150 dB), from 44.1 and from 96 kHz. Then the same for the best that other tapers can do with all their numbers
free: Kaiser (length, cut, beta), Dolph-Chebyshev (length, cut, depth), the main lobe of a sinc (length, cut), Kaiser times a cosine
(also its spread).
published.csv: Sautium, HQPlayer atlas, dataset hqp-atlas v1 (2026-11-19), CC BY 4.0, https://sautium.net/hqplayer/atlas/ ; the choice of
points is ours. The decay is the largest sample in bins of a sixteenth of a decade from 0.01 ms after the peak, in dB below it."""
import csv, os, sys
import numpy as np
from scipy.fft import rfft
from scipy.optimize import least_squares

# option: rates it holds for, taper, length in samples of the source, cut, the taper's number(s). Doubled: 2x stages repeated.
W32, W24, W20, W16 = (20 * np.log10(2.0) * bits for bits in (32, 24, 20, 16))
CODE = {
    'balanced': ('even', 117, .953515, W32), 'quick': ('even', 71, .930275, W32), 'closed': ('even', 207, .930275, W32),
    'crisp': ('cosines', 117, .953515), 'gentle': ('cosines', 47, .86169),
    'steep': ('kaiser', 577, .988285, 27.48), 'deep': ('kaiser', 255, .93986, 27.46),
    'plateau-sharp': ('pair', 559, .95349, 32.61755, 3.74496), 'plateau-gentle': ('pair', 134, .95349, 24.44998, 3.26849),
    'plateau-medium': ('pair', 269, .93027, 24.4377, 3.27095), 'plateau-long': ('pair', 559, .93025, 32.61187, 3.7433),
    'plateau-steep': ('pair', 4472, .93027, 32.57884, 3.74254), 'plateau-full': ('pair', 4472, .98838, 32.57884, 3.74254),
    'plateau-early': ('pair', 283, .84368, 33.50975, 3.79329),
    'tidy-plateau 1x': ('pair', 180, .87995, 28.59657, 3.51725), 'tidy-plateau 2x': ('pair', 89, .72492, 28.27726, 3.49978),
    'tidy-steep 1x': ('pair', 173, .88003, 24.33432, 1.02549), 'tidy-steep 2x': ('pair', 86, .72501, 24.32683, 1.01936),
    'half-band-34': ('even', 35, 1., W16), 'half-band-64': ('even', 63, 1., W20), 'half-band-128': ('even', 127, 1., W24),
    'half-band-256': ('even', 255, 1., W32), 'half-band-248': ('kaiser', 255, 1., 21.98),
    'lanczos-47': ('lobe', 47, 46 / 47),
    'plain': ('doubled even', 255, .95352, W24), 'cascade-256': ('doubled kaiser', 255, .94527, 20.795),
}
COSINES = .355768, .487396, .144232, .012604  # Nuttall 1981, four terms, continuous first derivative
HERE = os.path.dirname(os.path.abspath(__file__))


def even(taps, depth):
    """Dolph-Chebyshev, ends 1, by the sum of positive terms of src/low_pass.rs"""
    last = taps - 1
    c = np.tanh(np.arccosh(10 ** (depth / 20)) / last) ** 2
    n = np.arange(1, last, dtype=float)
    term = np.ones(last - 1); total = term.copy()
    for m in range(last):
        term = term * np.maximum(n - 1 - m, 0) * np.maximum(last - n - 1 - m, 0) * c / (m + 1) ** 2
        total += term / (m + 2)
        if term.max() < 1e-18 * total.max():
            break
    return np.r_[1, last * c * total, 1]


def taper(kind, taps, shape):
    u = np.linspace(-1, 1, taps)
    if kind == 'even':
        return even(taps, shape[0])
    if kind == 'lobe':
        return np.sinc(u)
    if kind == 'cosines':
        return sum(a * np.cos(np.pi * k * u) for k, a in enumerate(COSINES))
    w = np.kaiser(taps, shape[0])
    return w * np.cos(np.pi / 2 * shape[1] * u) if kind == 'pair' else w


def taps(kind, length, cut, *shape, up):
    """As measured in public: the taper has length * up taps, an even number, and stands half a tap early against the sinc;
    lanczos-47 has one more, with a tap in the middle."""
    if kind.startswith('doubled'):
        h = np.ones(1)
        while up > 1:
            stage = cut * np.sinc(cut * (np.arange(length) - length // 2) / 2) * taper(kind[8:], length, shape)
            h, up = np.convolve(np.kron(h, [1, 0])[:-1], stage) if len(h) > 1 else stage, up // 2
        return h
    if kind == 'lobe':
        n = int(round(length * up / 2)) * 2 + 1
    else:
        n = int(round(length * up / 2)) * 2
    return cut * np.sinc(cut * (np.arange(n) - n // 2) / up) * taper(kind, n, shape)


def read(h, row, up):
    """Misses of the three edges in Hz, and of the decay in dB."""
    rate, peak = row['source'], int(np.argmax(np.abs(h)))
    size = max(1 << 17, 1 << int(np.ceil(np.log2(8 * len(h)))))
    n = np.arange(len(h)) - peak
    gain = lambda f: abs(h @ np.exp(-2j * np.pi * f / (rate * up) * n))
    one = gain(1000)
    edges = []
    for f, want in zip(row['edges'], (-.1, -3, -100)):
        a, b = (20 * np.log10(gain(x) / one + 1e-15) for x in (f - 5, f + 5))
        edges.append(((a + b) / 2 - want) / ((a - b) / 10) if a > b else 1e3)
    y = np.round(h / h.sum() * up / 2 * 2 ** 31)
    t = n / (rate * up) * 1e3
    bins = np.digitize(t, .01 * 10 ** (np.arange(86) / 16)) - 1
    top = np.abs(y).max()
    decay = [20 * np.log10(max(np.abs(y[bins == k]).max(initial=0), .5) / top) - v for k, v in row['decay']]
    return np.array(edges), np.array(decay)


def misses(rows, make):
    e, d = zip(*(read(make(16 if r['source'] < 50000 else 8), r, 16 if r['source'] < 50000 else 8) for r in rows))
    return np.concatenate(e), np.concatenate(d)


def show(label, numbers, e, d):
    print(f'  {label:34s} {numbers:46s} edges {np.round(np.abs(e).max(), 1):6} Hz | decay {np.sqrt((d ** 2).mean()):6.3f} dB rms, {np.abs(d).max():5.2f} largest', flush=True)


if __name__ == '__main__':
    part = sys.argv[1] if len(sys.argv) > 1 else ''
    rows = {}
    with open(os.path.join(HERE, 'published.csv')) as f:
        for name, source, *v in csv.reader(line for line in f if line[0] != '#'):
            decay = [(k, float(x)) for k, x in enumerate(v[3:]) if x]
            rows.setdefault(name, []).append(dict(source=int(source), edges=[float(x) for x in v[:3]], decay=decay))
    for name, (kind, length, cut, *shape) in CODE.items():
        if part not in name:
            continue
        print(f'{name}: {len(rows[name][0]["decay"])} bins of decay from {rows[name][0]["source"]} Hz')
        show('in the code: ' + kind, f'length {length}, cut {cut}, {", ".join(f"{s:.5g}" for s in shape)}', *misses(rows[name], lambda up: taps(kind, length, cut, *shape, up=up)))
        if length > 1000 or 'doubled' in kind or cut == 1:
            continue  # settled by the shorter ones of their kind, or the cut is
        start = {'kaiser': (length, cut, 23.), 'even': (length, cut, 190.), 'lobe': (length * .6, cut), 'pair': (length * 1.1, cut, 30., 3.)}
        if kind == 'lobe':
            start = {'kaiser': (50, cut, 4.), 'even': (50, cut, 45.), 'lobe': (length, cut)}
        for other, x in start.items():
            if other == 'pair' and kind != 'pair':
                continue
            def residual(v):
                if not (.7 < v[0] < 1.6 and .9 < v[1] < 1.1 and min(v) > 0):
                    return np.full(3 + len(rows[name][0]['decay']), 1e3)
                e, d = misses(rows[name][:1], lambda up: taps(other, *(v * x), up=up))
                return np.r_[np.clip(e, -300, 300) / 2, d]
            # the length moves in whole taps, so steps are large enough to see one
            best = least_squares(residual, np.ones(len(x)), diff_step=np.array([4 / length, 1e-4, 1e-2, 1e-2][:len(x)]), x_scale=[.05, .01, .1, .1][:len(x)], max_nfev=12).x * x
            show('best of its kind: ' + other, ', '.join(f'{v:.5g}' for v in best), *misses(rows[name], lambda up: taps(other, *best, up=up)))
