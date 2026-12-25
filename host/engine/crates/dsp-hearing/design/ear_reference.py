# SPDX-License-Identifier: MIT
"""The hearing model of `src/ear.rs` a second time, written from the formulas on the page and not from the Rust code: slow, whole
matrices, numpy's FFT. `python3 ear_reference.py` prints what the model says of a few made-up passages; with `table` it also writes
`tests/reference/table.rs`, which `tests/reference.rs` compares with the Rust version. About ten seconds.
"""
import sys
from pathlib import Path

import numpy as np

QUIET = [
    (20, 78.5), (25, 68.7), (31.5, 59.5), (40, 51.1), (50, 44.0), (63, 37.5), (80, 31.5), (100, 26.5),
    (125, 22.1), (160, 17.9), (200, 14.4), (250, 11.4), (315, 8.6), (400, 6.2), (500, 4.4), (630, 3.0),
    (750, 2.4), (800, 2.2), (1000, 2.4), (1250, 3.5), (1500, 2.4), (1600, 1.7), (2000, -1.3), (2500, -4.2),
    (3000, -5.8), (3150, -6.0), (4000, -5.4), (5000, -1.5), (6000, 4.3), (6300, 6.0), (8000, 12.6),
    (9000, 13.9), (10000, 13.9), (11200, 13.0), (12500, 12.3), (14000, 18.4), (16000, 40.2), (18000, 73.2),
]


def cam(f):
    return 21.4 * np.log10(1 + 0.00437 * np.asarray(f, float))


def threshold(f):
    """Median of young ears; the last piece of the table goes on."""
    x, y = cam([q[0] for q in QUIET]), np.array([q[1] for q in QUIET])
    c = cam(f)
    beyond = y[-1] + (c - x[-1]) * (y[-1] - y[-2]) / (x[-1] - x[-2])
    before = y[0] + (c - x[0]) * (y[1] - y[0]) / (x[1] - x[0])
    return np.where(c > x[-1], beyond, np.where(c < x[0], before, np.interp(c, x, y)))


class View:
    def __init__(self, rate, size, low, spl, raised):
        self.rate, self.size, self.hop = rate, size, size // 2
        self.window = np.sin(np.pi * (np.arange(size) + .5) / size) ** 2
        self.norm = 4 / (size * np.sum(self.window ** 2))
        f = (10 ** (np.arange(1, 60, .5) / 21.4) - 1) / 0.00437
        f = f[(f <= min(20000, .49 * rate)) & (f >= low)]
        self.f = f
        bins = np.arange(size // 2 + 1) * rate / size
        p = 4 * f / (24.7 * (0.00437 * f + 1))
        g = np.abs(bins[None, :] - f[:, None]) / f[:, None]
        w = (1 + p[:, None] * g) * np.exp(-p[:, None] * g)
        w[(p[:, None] * g > 20) | (bins[None, :] > 20000)] = 0
        w[:, 0] = 0
        w[:, -1] = 0
        self.w = w
        self.quiet = 10 ** ((threshold(f) - 10 + raised - spl) / 10)

    def spectra(self, x):
        n = (len(x) - self.size) // self.hop + 1
        frames = np.stack([x[i * self.hop:i * self.hop + self.size] for i in range(n)])
        return np.fft.rfft(frames * self.window, axis=1) * np.sqrt(self.norm)

    def excite(self, s):
        return (np.abs(s) ** 2) @ self.w.T


def together(parts, factor):
    """Over bands one ERB apart, the larger of the two grids; the worst moment."""
    s = np.maximum(np.sum(parts[:, 0::2] ** 2, axis=1), np.sum(parts[:, 1::2] ** 2, axis=1))
    with np.errstate(divide='ignore'):
        return factor * .5 * np.log10(np.max(s))


def views(rate, spl):
    size = 2048 * max(1, int(2 ** round(np.log2(rate / 46000))))
    return View(rate, size, 0, spl, 0), View(rate, size // 8, 2000, spl, 10)


def compare(a, b, rate, spl):
    """Two stereo passages (frames, 2) in -1..1: noise, burst, level, blend in dB against the threshold."""
    long, short = views(rate, spl)
    out = {k: -np.inf for k in ('noise', 'burst', 'level', 'blend')}
    for c in range(2):
        sa, sb = long.spectra(a[:, c]), long.spectra(b[:, c])
        gathered = []
        for s in (sa, sb, sb - sa, (sa + sb) / 2):
            e = long.excite(s)
            gathered.append(np.stack([e[t - 7:t + 1].mean(axis=0) for t in range(7, len(e))]))
        ea, eb, ed, em = gathered
        q = long.quiet
        la, lb, lm = (10 * np.log10(e + q) for e in (ea, eb, em))
        outside = np.maximum(0, np.maximum(np.minimum(la, lb) - lm, lm - np.maximum(la, lb)))
        out['noise'] = max(out['noise'], together(ed / (ea * 10 ** -2.5 + q), 10))
        out['level'] = max(out['level'], together((lb - la) / 1.23, 20))
        out['blend'] = max(out['blend'], together(outside / 1.23, 20))
        sa, sb = short.spectra(a[:, c]), short.spectra(b[:, c])
        out['burst'] = max(out['burst'], together(short.excite(sb - sa) / (short.excite(sa) * 10 ** -2.5 + short.quiet), 10))
    return out


def loudness(x, rate, spl, gain_db=0.):
    v = views(rate, spl)[0]
    n = [np.sum((v.excite(v.spectra(x[:, c])) * 10 ** (gain_db / 10) + v.quiet) ** .23 - v.quiet ** .23, axis=1) for c in range(2)]
    return np.mean(n[0] + n[1])


def equal_gain(b, a, rate, spl):
    """The gain for `b` that makes it as loud as `a`."""
    want, low, high = loudness(a, rate, spl), -40., 40.
    for _ in range(40):
        mid = (low + high) / 2
        low, high = (mid, high) if loudness(b, rate, spl, mid) < want else (low, mid)
    return (low + high) / 2


class Dice:
    """xorshift64*, the same in tests/reference.rs."""

    def __init__(self, seed):
        self.s = seed

    def throw(self):
        s = self.s
        s ^= s >> 12
        s = (s ^ (s << 25)) & (2 ** 64 - 1)
        s ^= s >> 27
        self.s = s
        return ((s * 0x2545F4914F6CDD1D & (2 ** 64 - 1)) >> 11) / 2 ** 53


def passage(rate, frames):
    """A chord whose partials beat, a hiss, and a beat every quarter of a second; the right channel a little different."""
    t = np.arange(frames) / rate
    dice = Dice(1234567)
    hiss = np.array([dice.throw() - dice.throw() for _ in range(frames)])
    x = np.zeros((frames, 2))
    for i, f in enumerate((110., 220.7, 331., 555., 880., 1320., 2217., 3520., 5000., 7900., 11000.)):
        x[:, 0] += .2 / (i + 1.5) * np.sin(2 * np.pi * f * t + i)
        x[:, 1] += .2 / (i + 1.5) * np.sin(2 * np.pi * f * 1.001 * t + 2 * i)
    beat = np.exp(-60 * (t % .25))
    x[:, 0] += .1 * hiss * beat
    x[:, 1] += .08 * hiss * beat
    return x


def words(x):
    return np.round(x * 2 ** 31).clip(-2 ** 31, 2 ** 31 - 1)


def versions(rate, frames):
    a = passage(rate, frames)
    dice = Dice(99)
    noise = np.array([dice.throw() - dice.throw() for _ in range(2 * frames)]).reshape(frames, 2)
    t = np.arange(frames) / rate
    click = np.zeros_like(a)
    click[int(.24 * rate):int(.24 * rate) + 3] = .002
    late = np.vstack([np.zeros((5, 2)), a[:-5]])
    return a, {
        'softer by 0.2 dB': a * 10 ** (-.2 / 20),
        'noise of 13 bits': a + noise * 2. ** -12,
        'a click ahead of a beat': a + click,
        'a tone at 3 kHz, -95 dBFS': a + (10 ** (-95 / 20) * np.sin(2 * np.pi * 3000 * t))[:, None],
        '5 frames late': late,
        'treble up': a + .3 * (a - np.vstack([np.zeros((1, 2)), a[:-1]])),
    }


def main():
    rows = []
    for rate in (44100, 96000):
        a, others = versions(rate, int(.7 * rate))
        for name, b in others.items():
            wa, wb = words(a) / 2 ** 31, words(b) / 2 ** 31
            h = compare(wa, wb, rate, 110.)
            g = equal_gain(wb, wa, rate, 110.)
            rows.append((rate, name, h['noise'], h['burst'], h['level'], h['blend'], g))
            print(f"{rate:6} {name:28} noise {h['noise']:7.2f}  burst {h['burst']:7.2f}  level {h['level']:7.2f}  blend {h['blend']:7.2f}  gain {g:8.4f}")
    if 'table' in sys.argv[1:]:
        out = Path(__file__).parent.parent / 'tests/reference/table.rs'
        out.parent.mkdir(exist_ok=True)
        lines = ['// SPDX-License-Identifier: MIT', '// Written by design/ear_reference.py table: do not edit.', '// rate, what was done to B, noise, burst, level, blend (dB against the threshold), gain for B in dB',
                 'pub const TABLE: &[(u32, &str, f64, f64, f64, f64, f64)] = &[']
        num = lambda x: 'f64::NEG_INFINITY' if np.isneginf(x) else f'{x:.6f}'
        lines += [f'    ({r[0]}, "{r[1]}", ' + ', '.join(num(x) for x in r[2:]) + '),' for r in rows]
        out.write_text('\n'.join(lines + ['];', '']))


if __name__ == '__main__':
    main()
