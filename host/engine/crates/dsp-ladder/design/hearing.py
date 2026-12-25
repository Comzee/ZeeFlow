# SPDX-License-Identifier: MIT
"""What the other scripts share: the threshold of hearing, the present shapers by formula, and the figures a noise is judged by.

SOURCE: public | ISO 389-7:2005, Table 1, as printed in docs/research/dsp/05-psychoacoustics-audibility/hearing-limits-and-ultrasound.md
SOURCE: public | B. C. J. Moore, B. R. Glasberg, 1990: width of one hearing band (ERB), 24.7 (4.37 f/kHz + 1) Hz
SOURCE: own | 90 dB SPL from 20 kHz up, as in dsp-dither/design/choices.py"""
import json
import os
os.environ.setdefault('OPENBLAS_NUM_THREADS', '1')   # small matrices: more threads only wait for each other
import numpy as np
from scipy.interpolate import PchipInterpolator

HERE = os.path.dirname(os.path.abspath(__file__))
HZ = np.array([20, 50, 100, 200, 500, 1000, 2000, 3000, 4000, 6000, 8000, 10000, 12500, 14000, 16000, 18000, 20000.])
SPL = np.array([78.5, 44, 26.5, 14.4, 4.4, 2.4, -1.3, -5.8, -5.4, 4.3, 12.6, 13.9, 12.3, 18.4, 40.2, 73.2, 90])
_iso = PchipInterpolator(np.log(HZ), SPL)
RATES = {44100: 'slope-4', 48000: 'slope-4', 88200: 'slope-4', 96000: 'slope-4', 176400: 'shelf-9', 192000: 'shelf-9', 352800: 'shelf-5',
         384000: 'shelf-5', 705600: 'slope-15', 768000: 'slope-15', 1411200: 'slope-15', 1536000: 'slope-15'}

db = lambda p: 10 * np.log10(np.maximum(p, 1e-300))
threshold = lambda f: np.where(f >= 20000, 90.0, _iso(np.log(np.clip(f, 20, 20000))))
erb = lambda f: 24.7 * (4.37 * f / 1000 + 1)
CENTRES = np.geomspace(30, 18000, 300)


# SOURCE: common | Terhardt's formula of the threshold, a second opinion; A curve of IEC 61672
def terhardt(f):
    k = np.maximum(f, 20) / 1000
    return 3.64 * k ** -0.8 - 6.5 * np.exp(-0.6 * (k - 3.3) ** 2) + 1e-3 * k ** 4


keenest = lambda f: np.where(f < 16000, np.minimum(threshold(f), terhardt(f)), threshold(f))      # the lower of the two curves; above 16 kHz Terhardt's is too high


def a_weight(f):
    s = f * f
    return db((12194 ** 2 * s * s / ((s + 20.6 ** 2) * np.sqrt((s + 107.7 ** 2) * (s + 737.9 ** 2)) * (s + 12194 ** 2))) ** 2) + 2.0


def shelf(order, edge, gain):
    """The routine of dsp-dither/src/design.rs: zeros and poles."""
    to_z = lambda s: (1 + s) / (1 - s)
    w, th = np.tan(np.pi * edge), np.pi * (2 * np.arange(1, order + 1) - 1) / (2 * order)
    zeros, lo, hi = to_z(1j * w * np.cos(th)), 0.0, 50.0
    for _ in range(100):
        mu = (lo + hi) / 2
        poles = to_z(w * (-np.sinh(mu) * np.sin(th) + 1j * np.cosh(mu) * np.cos(th)))
        lo, hi = (mu, hi) if np.abs(np.prod((-1 - zeros) / (-1 - poles))) < gain else (lo, mu)
    return zeros, poles


def present(name, fs):
    """Zeros and poles of a shaper that was there before."""
    band, d = min(20000.0, fs * 20 / 88.2), lambda x: 10 ** (x / 20)
    both = lambda *a: tuple(np.concatenate([x[i] for x in a]) for i in (0, 1))
    if name == 'triangular':
        return np.zeros(0), np.zeros(0)
    if name == 'slope-4':
        return both(shelf(2, band / 3 / fs, d(2.5)), shelf(2, band / fs, d(5.5)))
    if name == 'shelf-5':
        return shelf(5, band / fs, d(5))
    if name == 'shelf-9':
        return shelf(9, band / fs, d(8))
    if name == 'slope-15':
        return both(shelf(3, max(0.0475, band / fs), d(9)), shelf(12, band / fs, d(0.75)))
    if name == 'clear-24-even':
        j = json.load(open(os.path.join(HERE, '../../dsp-clear/design/even.json')))
        z = np.exp(1j * np.array(j['zeros']))
        return np.concatenate([z, z.conj()]), np.concatenate([np.roots([1, a, b]) for a, b in zip(j['pole_a'], j['pole_b'])])
    raise SystemExit('no formula here for ' + name)


def power(zeros_poles, turns):
    """|N|^2 at frequencies in cycles per sample."""
    z = np.exp(2j * np.pi * np.asarray(turns))[:, None]
    zeros, poles = zeros_poles
    return np.exp(2 * (np.log(np.abs(z - zeros) + 1e-300).sum(1) - np.log(np.abs(z - poles) + 1e-300).sum(1)))


def grid(fs, n=6000):
    """Middles and widths of narrow strips from 0 to fs/2, crowded at low frequencies."""
    e = np.unique(np.concatenate([np.geomspace(20, min(20000, fs / 2), n // 2), np.linspace(20, fs / 2, n // 2), [0]]))
    return (e[1:] + e[:-1]) / 2, np.diff(e)


def loudest(density, f, w, bits, curve=threshold):
    """`density` in step^2 per Hz. The full scale in dB SPL up to which every hearing band of the noise is under the threshold, and where it is met first."""
    step2 = 2.0 ** (2 - 2 * bits) / 0.5
    over = [db((density * w)[np.abs(f - c) < erb(c) / 2].sum() * step2) - curve(np.array(c)) for c in CENTRES]
    k = int(np.argmax(over))
    return -over[k], CENTRES[k]


def figures(density, f, w, bits):
    step2, part = 2.0 ** (2 - 2 * bits) / 0.5, lambda lo, hi: db((density * w)[(f >= lo) & (f < hi)].sum())
    after = 1 / (1 + (f / 1e5) ** 4)                    # a second-order low-pass of 100 kHz, as in dither.md
    low = f < 20000
    return {'silent to': loudest(density, f, w, bits)[0], 'by Terhardt': loudest(density, f, w, bits, terhardt)[0],
            'ear sum': db((density * w * step2 * 10 ** (-threshold(f) / 10))[low].sum()), 'A': db((density * w * 10 ** (a_weight(f) / 10))[low].sum()),
            '0-10k': part(0, 1e4), '0-20k': part(0, 2e4), '20-40k': part(2e4, 4e4), '20-100k': part(2e4, 1e5), 'all': db((density * w).sum()),
            'after 100k': db((density * w * after).sum()), 'folded': db((density ** 2 * after ** 2 * w).sum()), 'peak': db(density.max() * f[-1])}
