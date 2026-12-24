# SPDX-License-Identifier: MIT
"""The zeros, poles and chain of the shaper `clear-24`.

    python3 shaper.py search [seed] [seconds] [MORE]     MORE: dB of noise in all above the ceiling's own, 6 for `clear-24`, 0 for `clear-24-even`
                                                  finds zeros and poles, writes them to found.json (15 is the seed of the ones in use)
    python3 shaper.py chain [FILE]                 the lines of src/shaper.rs, from shaper.json or FILE, and the figures

**The aim.** The mean of a shaper's gain in dB over all frequencies is 0 (Gerzon and Craven), so less noise in one place is more
in another. Here all of the price is put above 150 kHz: from 20 to 150 kHz the noise may nowhere lie above a ceiling, 6 dB more
noise in all is allowed than that ceiling has, and everything this buys goes into 0 to 20 kHz. The ceiling is the 15th-order
curve of docs/dsp/dither-notes.md, "slope-5 and the published fifteenth-order curve", all its stages kept.

**The search.** Such a target can be drawn directly: the ceiling below 150 kHz, a constant above, a constant in band, with the
last one set so that the mean is 0. Least squares of |gain| / target then has its best answer, for unlimited order, exactly at
the target. Order 8 is fitted first; pairs of a zero and a pole are added one at a time, several places tried for each; then the
target is lowered a little wherever the ceiling is still touched. Needs numpy, scipy and mpmath."""
import json, math, os, sys, time
import numpy as np
from scipy.optimize import least_squares

RATE, BAND, KNEE = 705600.0, 20000.0, 150000.0
MORE = float(sys.argv[4]) if sys.argv[1:2] == ['search'] and len(sys.argv) > 4 else 6.0
HERE = os.path.dirname(os.path.abspath(__file__))
W_BAND = 2 * np.pi * BAND / RATE

def gauss(a, b, n):
    x, w = np.polynomial.legendre.leggauss(n)
    return a + (b - a) * (x + 1) / 2, w * (b - a) / 2 / np.pi

parts = [gauss(0, W_BAND, 220)] + [gauss(W_BAND * a, W_BAND * b, 90) for a, b in ((1, 1.02), (1.02, 1.08), (1.08, 1.25), (1.25, 1.7), (1.7, 3), (3, 7))] + [gauss(7 * W_BAND, np.pi, 160)]
w = np.concatenate([p[0] for p in parts]); q = np.concatenate([p[1] for p in parts])
band = w < W_BAND; hz = w * RATE / 2 / np.pi; zi = np.exp(-1j * w)

def unpack(p, n):
    """p: places of the zeros on the unit circle in band, then two reflection coefficients for each pole pair, all unbounded."""
    k1, k2 = np.tanh(p[n:2 * n]), np.tanh(p[2 * n:])
    return W_BAND / (1 + np.exp(-p[:n])), k1, k2, k1 * (1 + k2), k2

def gain(p, n, slopes=False):
    zeros, k1, k2, a, b = unpack(p, n)
    h, dz, da, db = np.ones_like(zi), [], [], []
    for t in zeros:
        d = -4 * np.sin((w - t) / 2) * np.sin((w + t) / 2) * zi                  # exact near the zero
        h = h * d
        if slopes: dz.append(2 * np.sin(t) * zi / d * t * (1 - t / W_BAND))
    for i in range(n):
        d = 1 + a[i] * zi + b[i] * zi * zi
        h = h / d
        if slopes:
            da.append(-(1 + k2[i]) * zi / d * (1 - k1[i] ** 2)); db.append(-(k1[i] * zi + zi * zi) / d * (1 - k2[i] ** 2))
    return (h, np.array(dz + da + db).T * h[:, None]) if slopes else h

def ceiling():
    step = 1 / (np.exp(1j * w) - 1)
    total, term = np.ones_like(step), np.ones_like(step)
    for k in range(1, 15):
        term = term * 2 / math.factorial(k) * step; total = total + term
    return -20 * np.log10(np.abs(total))

CEILING = ceiling()
IN_BAND = np.maximum(CEILING, np.where(hz < 330, -171.0, -165.0))                # deeper is lost under 64-bit rounding
ALLOWED = 10 * np.log10((q * 10 ** (CEILING / 10)).sum()) + MORE
all_q = q.sum()

def target(margin, less):
    m = CEILING - margin; ramp = np.clip((hz - KNEE) / 25000, 0, 1); blend = np.clip((hz - BAND) / 5000, 0, 1)
    top, deep = 12.0, -90.0
    def build():
        t = np.where(hz >= KNEE, m * (1 - ramp) + top * ramp, m)
        edge = deep + (np.interp(BAND + 5000, hz, m) - deep) * blend
        t = np.where((hz >= BAND) & (hz < BAND + 5000), np.minimum(edge, m), t)
        return np.where(band, np.minimum(deep, IN_BAND - margin.clip(1)), t)
    for _ in range(60):
        t = build(); top += np.clip((ALLOWED - .03 - less - 10 * np.log10((q * 10 ** (t / 10)).sum())) * .8, -2, 2)
        t = build(); deep -= np.clip((q * t).sum() / q[band].sum() * .7, -15, 15)
    return build()

def fit(p, n, t, tries):
    weight = np.sqrt(q / all_q * np.where(hz < 800, 60.0, 1.0)) * 10 ** (-t / 20)
    low = np.repeat([-9.0, -4.4, -2.0], n); high = np.repeat([9.0, 4.4, 2.9], n)
    both = lambda v: np.concatenate([v.real, v.imag])
    r = least_squares(lambda p: both(weight * gain(p, n)), np.clip(p, low + 1e-6, high - 1e-6), lambda p: both(weight[:, None] * gain(p, n, True)[1]),
                      bounds=(low, high), x_scale='jac', max_nfev=tries, ftol=1e-7, xtol=1e-9)
    return r.x, 2 * r.cost

def start(n, wide):
    order = 2 * n; x = np.sort([v for v in np.polynomial.legendre.leggauss(order)[0] if v > 0]); k = np.arange(n)
    s = np.tan(min(wide * W_BAND, 2.6) / 2) / np.exp(1j * np.pi * (2 * k + 1 + order) / (2 * order)); pole = (1 + s) / (1 - s)
    b = np.abs(pole) ** 2; a = -2 * pole.real
    return np.concatenate([np.log(x / (1 - x)), np.arctanh(np.clip(a / (1 + b), -.999999, .999999)), np.arctanh(np.clip(b, -.99999, .99999))])

def judge(p, n):
    """Noise in band against plain dither, power in all, and how far the ceiling is passed outside and inside the band, in dB."""
    g = 20 * np.log10(np.abs(gain(p, n))); power = q * 10 ** (g / 10)
    return 10 * np.log10(power[band].sum()), 10 * np.log10(power.sum()), (g - CEILING)[(hz < KNEE) & ~band].max(), (g - IN_BAND)[band].max(), g

def search(seed, seconds, order=24):
    began = time.time(); rng = np.random.default_rng(seed); margin = np.full_like(w, .6); less = 0.0; best = None
    t = target(margin, less); n = 4
    p, cost = min((fit(start(n, c), n, t, 150) for c in (2, 4, 8, 14)), key=lambda r: r[1])
    while 2 * n < order:
        tried = []
        for _ in range(6):
            radius, angle = rng.uniform(.3, .95), rng.choice([rng.uniform(0, 2) * W_BAND, rng.uniform(0, np.pi)])
            a, b = -2 * radius * np.cos(angle), radius ** 2
            tried.append(fit(np.concatenate([p[:n], [rng.uniform(-4, 4)], p[n:2 * n], [np.arctanh(a / (1 + b))], p[2 * n:], [np.arctanh(b)]]), n + 1, t, 40))
        n += 1; p, cost = fit(min(tried, key=lambda r: r[1])[0], n, t, 150)
    while time.time() - began < seconds:
        deep, power, outside, inside, g = judge(p, n)
        if outside <= 0 and inside <= 0 and power <= ALLOWED and (best is None or deep < best[0]): best = (deep, power, p.copy())
        over = np.where(band, g - IN_BAND + .02, np.where(hz < KNEE, g - CEILING + .02, -1))
        margin = np.clip(margin + np.where(over > 0, over * .9, np.maximum(over, -1) * .12), .02, 12)
        less += (.7 if power > ALLOWED else .05) * (power - ALLOWED + (.01 if power > ALLOWED else 0))
        p, cost = fit(p, n, target(margin, less), 60)
    if best is None: sys.exit('nothing kept under the ceiling in this time; another seed or more seconds')
    zeros, _, _, a, b = unpack(best[2], n)
    print(f'seed {seed}: in band {best[0]:.1f} dB, in all {best[1]:+.2f} dB against the bare rounding error')
    json.dump(dict(zeros=zeros.tolist(), pole_a=a.tolist(), pole_b=b.tolist()), open('found.json', 'w'))

def chain(file):
    """Zeros and poles as twelve resonators in a row: the numbers that make the sum of their states equal to P(z) - Z(z)."""
    import mpmath as mp
    mp.mp.dps = 60; number = lambda v: mp.mpf(float(v))
    d = json.load(open(file)); zeros = sorted(d['zeros']); n = len(zeros)
    turns = [2 - 2 * mp.cos(number(t)) for t in zeros]
    def times(p, q):
        r = [mp.mpf(0)] * (len(p) + len(q) - 1)
        for i, x in enumerate(p):
            for j, y in enumerate(q): r[i + j] += x * y
        return r
    top, bottom = [mp.mpf(1)], [mp.mpf(1)]
    for g in turns: top = times(top, [1, g - 2, 1])
    for a, b in zip(d['pole_a'], d['pole_b']): bottom = times(bottom, [1, number(a), number(b)])
    rest = [x - y for x, y in zip(bottom, top)][1:]
    def shares(scales):                       # each state as a polynomial over Z(z); then solve for `rest`
        m, before = mp.matrix(2 * n, 2 * n), [mp.mpf(scales[0])]
        for i in range(n):
            after = [mp.mpf(1)]
            for k in range(i + 1, n): after = times(after, [1, turns[k] - 2, 1])
            for column, factor in ((2 * i, [1, -1]), (2 * i + 1, [1, 0])):
                c = times(times(before, factor), after); c = [mp.mpf(0)] * (2 * n - len(c)) + c
                for row in range(2 * n): m[row, column] = c[row]
            if i < n - 1: before = times(before, [scales[i + 1], 0])
        g = [float(v) for v in mp.lu_solve(m, mp.matrix(rest))]
        return np.array(g[0::2]), np.array(g[1::2])
    turn = np.array([float(g) for g in turns])
    def run(scales, from_a, from_b, steps, source):
        a, b, out = np.zeros(n), np.zeros(n), np.zeros(steps); largest = np.zeros(n); scales = np.array([float(c) for c in scales])
        for k in range(steps):
            out[k] = from_a @ a + from_b @ b + source(k)
            a = a + scales * np.concatenate([[-out[k]], b[:-1]]) - turn * b; b = b + a; largest = np.maximum(largest, abs(b))
        return out, largest
    rng = np.random.default_rng(1); noise = lambda k: rng.uniform(-.5, .5, 3).sum()
    scales = [mp.mpf(1)] * n
    for _ in range(3):                        # powers of two that keep all states about equally large
        largest = run(scales, *shares(scales), 20000, noise)[1]
        for i in range(n): scales[i] *= mp.mpf(2) ** -int(np.round(np.log2(largest[i] / (largest[i - 1] if i else 1))))
    from_a, from_b = shares(scales)
    for row in zip((float(s) for s in scales), turn.tolist(), from_a.tolist(), from_b.tolist()):
        print('    Stage {{ scale: {!r}, turn: {!r}, from_a: {!r}, from_b: {!r} }},'.format(*row))
    h = run(scales, from_a, from_b, 40000, lambda k: float(k == 0))[0]
    print(f'noise in all {10 * np.log10((h * h).sum()):+.2f} dB; a word lies at most {1.5 * np.abs(h).sum():.1f} steps from the music')

if __name__ == '__main__':
    if sys.argv[1:2] == ['search']: search(int(sys.argv[2]) if len(sys.argv) > 2 else 15, float(sys.argv[3]) if len(sys.argv) > 3 else 80)
    elif sys.argv[1:2] == ['chain']: chain(sys.argv[2] if len(sys.argv) > 2 else os.path.join(HERE, 'shaper.json'))
    else: sys.exit(__doc__)
