#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""The constants of src/phase.rs, and reference taps for its test.   python3 phase.py   (needs numpy, scipy, mpmath; 3 minutes)

The reference converts the same way as phase.rs, but its first transform runs in pairs of 80-bit numbers (about 126 bits) and
the rest in 80 bits. It shares no code with the Rust version."""
import sys
import mpmath as mp
import numpy as np
from scipy import fft as sfft

mp.mp.dps = 45
LD = np.longdouble
GRID = 4
db = lambda v: 20 * np.log10(float(v) + 1e-40)


def prototype(cut, length, beta):
    """The low-pass from its middle to its end, GRID points per sample, to 45 digits."""
    cut, beta = mp.mpf(cut), mp.mpf(beta)
    points = [mp.mpf(k) / GRID for k in range(length * GRID // 2 + 1)]
    return [cut * mp.sincpi(cut * t) * mp.besseli(0, beta * mp.sqrt(1 - (2 * t / length) ** 2)) / mp.besseli(0, beta) for t in points]


# --- pairs of 80-bit numbers: Hida, Li, Bailey, Library for Double-Double and Quad-Double Arithmetic, 2008 ---
def add(a, b):
    s = a[0] + b[0]
    t = s - a[0]
    e = (a[0] - (s - t)) + (b[0] - t) + (a[1] + b[1])
    h = s + e
    return h, e - (h - s)


def mul(a, b):
    def halves(x):
        t = LD(2 ** 32 + 1) * x
        return t - (t - x), x - (t - (t - x))
    p, (ah, al), (bh, bl) = a[0] * b[0], halves(a[0]), halves(b[0])
    e = ((ah * bh - p) + ah * bl + al * bh) + al * bl + (a[0] * b[1] + a[1] * b[0])
    h = p + e
    return h, e - (h - p)


def neg(a):
    return -a[0], -a[1]


def pair(values):
    hi = np.array([LD(mp.nstr(v, 25)) for v in values])
    exact = [mp.mpf(int(np.ldexp(np.frexp(h)[0], 64))) * mp.mpf(2) ** (int(np.frexp(h)[1]) - 64) for h in hi]
    return hi, np.array([LD(mp.nstr(v - e, 25)) for v, e in zip(values, exact)])


def wide_spectrum(half, m):
    """Transform of the symmetric response, length m, by a radix-2 FFT in pairs."""
    order = np.zeros(m, np.int64)
    for i in range(m.bit_length() - 1):
        order |= ((np.arange(m) >> i) & 1) << (m.bit_length() - 2 - i)
    re, im = [], (np.zeros(m, LD), np.zeros(m, LD))
    for v in pair(half):
        d = np.zeros(m, LD)
        d[:len(v)] = v
        d[m - len(v) + 1:] = v[:0:-1]
        re.append(d[order])
    size, c, s = 1, (np.ones(1, LD), np.zeros(1, LD)), (np.zeros(1, LD), np.zeros(1, LD))  # e^(-i pi k / size)
    while size < m:
        a = lambda v: tuple(x.reshape(-1, 2 * size)[:, :size] for x in v)
        b = lambda v: tuple(x.reshape(-1, 2 * size)[:, size:] for x in v)
        tr = add(mul(b(re), c), neg(mul(b(im), s)))
        ti = add(mul(b(re), s), mul(b(im), c))
        both = lambda p, t: tuple(np.concatenate(v, axis=1).ravel() for v in zip(add(p, t), add(p, neg(t))))
        re, im = both(a(re), tr), both(a(im), ti)
        dc, ds = pair([mp.cospi(mp.mpf(1) / (2 * size))]), pair([-mp.sinpi(mp.mpf(1) / (2 * size))])
        odd_c, odd_s = add(mul(c, dc), neg(mul(s, ds))), add(mul(c, ds), mul(s, dc))
        weave = lambda e, o: tuple(np.stack(v, axis=1).ravel() for v in zip(e, o))
        c, s, size = weave(c, odd_c), weave(s, odd_s), 2 * size
    return re[0][:m // 2 + 1]


def spectrum(half, m, kind):
    if kind == 'pairs':
        return wide_spectrum(half, m)
    v = pair(half)[0].astype(kind)
    x = np.zeros(m, kind)
    x[:len(v)] = v
    x[m - len(v) + 1:] = v[:0:-1]
    return sfft.rfft(x).real


def convert(half, m, depth, share, kind='pairs'):
    """Minimum (share 0) or mixed phase; m points, time zero first."""
    H = spectrum(half, m, kind)
    H = H / H[0]
    log = np.log(H * H + LD(10) ** (-LD(depth + 6) / 10)) / 2
    c = sfft.irfft(log + 0j, m)
    c[0] = c[m // 2] = 0
    c[m // 2 + 1:] *= -1
    phase = sfft.rfft(c).imag * (1 - LD(share))
    return sfft.irfft(np.exp(log) * (np.cos(phase) + 1j * np.sin(phase)), m), np.abs(H)


def near(m, half, share):
    """The kept span, as indices into the m points."""
    n = 2 * (len(half) - 1)
    return np.arange(n + 1) if share == 0 else np.arange(-(n * 15 // 16), n * 21 // 16) % m


# name: cut, length, beta, depth, linear share. The first four are filters of dsp-classic-sinc.
CASES = {
    'deep-minimum': (20723 / 22050, 256, 27.6, 245, 0.0),
    'steep-minimum': (21792 / 22050, 584, 28.1, 246, 0.0),
    'closed-intermediate': (20515 / 22050, 203, 21.27, 200, 0.75),
    'gentle-minimum': (19007 / 22050, 46, 11.67, 114, 0.0),
}

if __name__ == '__main__':
    print('error of the taps, dB re peak, by points per prototype tap and kind of number in the first transform')
    rows = []
    for name, (cut, length, beta, depth, share) in CASES.items():
        half = prototype(cut, length, beta)
        full = lambda per_tap: 1 << (per_tap * length * GRID - 1).bit_length()
        m = full(1024 if length < 500 else 256)
        ref, _ = convert(half, m, depth, share)
        ref = ref[near(m, half, share)]
        for label, kind, per_tap in (('64 bits', np.float64, 256), ('80 bits', LD, 256), ('pairs', 'pairs', 64), ('pairs', 'pairs', 128), ('pairs', 'pairs', 256)):
            m = full(per_tap)
            x, _ = convert(half, m, depth, share, kind)
            print(f'  {name:20s} {label} {per_tap:4d}: {db(np.abs(x[near(m, half, share)] - ref).max() / np.abs(ref).max()):7.1f}')
        for i in np.unique(np.linspace(0, len(ref) - 1, 40).astype(int)):
            rows.append(f'{name},{i},{np.format_float_scientific(ref[i], 20)}')
        rows += [f'{name},{i},{np.format_float_scientific(ref[i], 20)}' for i in np.argsort(-np.abs(ref))[:20]]
    if len(sys.argv) > 1:
        open(sys.argv[1], 'w').write('filter,index,tap\n' + '\n'.join(rows) + '\n')

    print('the reading kernel: worst error of its pass band, and what is left of images, dB, for a signal up to 0.58 of the lower rate')
    for length, beta in ((24, 26), (28, 31), (32, 36)):
        n = np.arange(0, length * 64 // 2 + 1)
        w = np.i0(beta * np.sqrt(np.clip(1 - (2 * n / (length * 64)) ** 2, 0, None))) / np.i0(beta)
        h = (np.sinc(n / 64) * w / 64).astype(LD)
        at = lambda f: h[0] + 2 * np.sum(h[1:] * np.cos(2 * LD(np.pi) * LD(f) * n[1:] / LD(64)))
        flat = max(abs(at(f / GRID) - 1) for f in np.linspace(0, .58, 60))
        stop = max(abs(at(f / GRID)) for f in np.linspace(GRID - .58, GRID + 6, 600))
        print(f'  {length} samples, beta {beta}: {db(flat):.0f}, {db(stop):.0f}')

    print('mixed phase, share 0.75: change of |H| by what is cut off, dB, for a span of a/16 before and b/16 after time zero')
    cut, length, beta, depth, share = CASES['closed-intermediate']
    beta, depth = 28, 246
    half = prototype(cut, length, beta)
    m = 1 << (256 * length * GRID - 1).bit_length()
    x, H = convert(half, m, depth, share)
    n = 2 * (len(half) - 1)
    for a, b in ((12, 18), (13, 19), (14, 20), (15, 21), (16, 22)):
        y = np.zeros(m, LD)
        keep = np.arange(-(n * a // 16), n * b // 16) % m
        y[keep] = x[keep]
        print(f'  {a}, {b}: {db(np.abs(np.abs(sfft.rfft(y)) - H).max()):.1f}')
