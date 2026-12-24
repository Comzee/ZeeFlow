#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Where the numbers of src/lib.rs come from.   python3 fit.py   (needs numpy and scipy)

A Kaiser-windowed sinc has three numbers, and three points of its curve settle them. Part 1 solves for cut, length and beta from
three published points, then shows how far the numbers that ship miss them. Part 2 tries shares of linear phase.
Published figures: Sautium, HQPlayer atlas v1 (2026), CC BY 4.0, https://sautium.net/hqplayer/atlas/ , 44.1 to 705.6 kHz."""
import numpy as np
from scipy import fft as sfft
from scipy.optimize import brentq, least_squares

#            last Hz above -0.1, -3 and -100 dB; ms from first to last non-zero sample | ships: cut Hz, length, beta
RESPONSES = {
    'balanced': ((19778, 20717, 23180), 2.6, (21025, 120, 23.0)),
    'quick': ((18456, 20004, 24065), 1.6, (20513, 72, 22.55)),
    'closed': ((19808, 20338, 21730), 4.6, (20515, 203, 21.27)),
    'crisp': ((20117, 20794, 22448), 2.7, (21022, 120, 12.55)),
    'steep': ((21507, 21722, 22291), 11.7, (21792, 584, 28.1)),
    'deep': ((20080, 20565, 21853), 5.2, (20723, 256, 27.6)),
    'gentle': ((16738, 18425, 22546), 1.1, (19007, 46, 11.67)),
}
FS = 44100
LEVELS = (-.1, -3, -100)


def half(cut, length, beta, grid=4):
    t = np.arange(int(length * grid / 2) + 1) / grid
    h = np.sinc(cut * 2 / FS * t) * np.i0(beta * np.sqrt(np.clip(1 - (2 * t / length) ** 2, 0, None)))
    h[1:] *= 2
    return t, h / h.sum()


def edges(cut, length, beta):
    t, h = half(cut, length, beta)
    gain = lambda f: 20 * np.log10(abs(h @ np.cos(2 * np.pi * f / FS * t)) + 1e-30)
    far = cut + 1.05 * np.hypot(1, beta / np.pi) * FS / length  # a little beyond the first zero
    grid = np.linspace(cut - 8000, far, 2500)
    level = np.array([gain(f) for f in grid])
    out = []
    for want in LEVELS:
        k = np.nonzero(level > want)[0][-1]
        out.append(brentq(lambda f: gain(f) - want, grid[k], grid[min(k + 1, len(grid) - 1)]))
    return np.array(out)


print('1. from three points to three numbers; and the miss of what ships, in Hz at -0.1, -3 and -100 dB')
for name, (points, ms, ships) in RESPONSES.items():
    unit = np.array([1000., ships[1] / 20, 1.])
    fit = least_squares(lambda v: edges(*(v * unit)) - points, np.array(ships) / unit, diff_step=1e-4, x_scale=(.01, 1, 1))
    cut, length, beta = fit.x * unit
    print(f'  {name:9s} solved: {cut:7.0f} Hz, {length:5.1f}, {beta:5.2f} ({length / FS * 1e3:5.2f} ms, published {ms}) | ships {ships}: {np.round(edges(*ships) - points)}')

print('2. "closed" in mixed phase: ringing above -60, -100, -140 dB and energy before the main lobe; published 0.6 1.3 1.9 | 1.3 2.0 2.4 | -32.0 dB')
N, GRID = 1 << 20, 16
t, h = half(*RESPONSES['closed'][2], grid=GRID)
x = np.zeros(N)
x[:len(h)] = np.r_[h[0], h[1:] / 2]
x[N - len(h) + 1:] = h[:0:-1] / 2
H = np.abs(sfft.rfft(x))
c = sfft.irfft(np.log(H * H + 10 ** -20.6) / 2 + 0j, N)
c[0] = c[N // 2] = 0
c[N // 2 + 1:] *= -1
phase = sfft.rfft(c).imag
for share in (0.5, 0.7, 0.75, 0.8, 1.0):
    y = np.roll(sfft.irfft(H * np.exp(1j * (1 - share) * phase), N), N // 2)
    p = np.abs(y).argmax()
    a, b = p, p
    while y[a - 1] > 0:
        a -= 1
    while y[b + 1] > 0:
        b += 1
    ring = [np.nonzero(np.abs(y) > y[p] * 10 ** (level / 20))[0] for level in (-60, -100, -140)]
    ms = lambda n: n / FS / GRID * 1e3
    print(f'  share {share:4.2f}: {" ".join(f"{ms(a - r[0]):.1f}" for r in ring)} | {" ".join(f"{ms(r[-1] - b):.1f}" for r in ring)} | {10 * np.log10((y[:a] ** 2).sum() / (y ** 2).sum()):.1f} dB')
