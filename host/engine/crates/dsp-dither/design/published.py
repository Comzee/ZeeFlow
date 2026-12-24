#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""The options that follow published noise curves: which design explains them, and the numbers in src.   python3 published.py   (needs numpy, scipy)

published.csv holds our readings, in dB against the triangular dither of the same plot:
2019-88, 2019-352  Archimago, http://archimago.blogspot.com/2019/02/measurements-look-at-hqplayer-325.html : a 1 kHz tone at -30 dBFS, 16 bits at 88.2 and
                   352.8 kHz, through a DAC and an ADC; +-1.5 dB
2022               Archimago, http://archimago.blogspot.com/2022/02/using-mele-mini-pc-for.html : digital, 24 bits at 192 kHz; +-0.3 dB. The rate and the input
                   are not stated for these two plots: parts 1 and 2 show that they are 192 kHz and digital silence
2024               GoldenSound, https://www.head-fi.org/posts/17974612/ : 8 bits at 705.6 kHz; +-2 dB
"""
import csv
import os
import numpy as np
from math import comb, erfc, pi, sqrt
from scipy.optimize import least_squares

ROWS = list(csv.DictReader(open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'published.csv'))))
RATE = {'2019-88': 88.2, '2019-352': 352.8, '2022': 192.0}
db = lambda p: 10 * np.log10(np.maximum(p, 1e-30))


def readings(name, plots=RATE):
    """f / rate, dB, reading error, noise the measuring chain adds, plot number"""
    out = []
    for r in ROWS:
        if r['public'] == name and r['plot'] in plots:
            k = float(r['kHz'])
            # the trace without word-length reduction (88.2 kHz); the level both shapers rest on below 14 kHz (352.8 kHz)
            chain = {'2019-88': 10 ** ((-19.3 + max(k - 20, 0) * .22) / 10), '2019-352': .05, '2022': 0}[r['plot']]
            out.append((k / RATE[r['plot']], float(r['dB']), .35 if r['plot'] == '2022' else 1., chain, list(RATE).index(r['plot'])))
    return np.array(out)


mean = lambda name, plot: np.mean([float(r['dB']) for r in ROWS if r['public'] == name and r['plot'] == plot])
tails = lambda x: erfc(x / sqrt(2))

# ---------------------------------------------------------------------------------------------- 1. the flat dithers
# SOURCE: common | rounded dither in silence: E[round(d)^2]; under a busy signal: var d + 1/12 (Lipshitz, Wannamaker, Vanderkooy 1992)
print('1. Flat dithers: one rule, a span of +-1 step for all, explains both plots. dB against triangular dither: in silence / under a signal')
print('   RPDF    published 2022 %+.2f, 2019 %+.1f    rectangular 1 step wide: silence / -1.76    2 steps wide: %+.2f / %+.2f' % (mean('RPDF', '2022'), mean('RPDF', '2019-88'), db(2.), db((1 / 3 + 1 / 12) * 4)))
s = 1 / 3
print('   Gauss1  published 2022 %+.2f, 2019 %+.1f    Gaussian, sigma 1/3 step: %+.2f / %+.2f, but a mean error of up to 0.036 step' % (mean('Gauss1', '2022'), mean('Gauss1', '2019-88'), db(4 * (tails(.5 / s) + 3 * tails(1.5 / s))), db((s * s + 1 / 12) * 4)))
# SOURCE: own | uniform + independent g: no mean error whatever g is, because the uniform part alone has none. In silence only |g| gets through: E|g|
g = np.array([(j - 32) / 24 for j in range(65)])
p = np.array([comb(64, j) / 2 ** 64 for j in range(65)])
u = (np.arange(20000) + .5) / 20000 - .5
cross = sum(q * np.mean(np.round(v + u) ** 2) for q, v in zip(p, g))
print('   bell-narrow: uniform + 64 coin tosses of sigma 1/6 step, the same variance 1/9:     %+.2f / %+.2f, and no mean error' % (db(4 * cross), db((1 / 9 + 1 / 12) * 4)))

# ---------------------------------------------------------------------------------------------- 2. the shapers
def section_power(c, f):
    z = np.exp(-2j * pi * np.asarray(f))
    top = np.ones(len(z), complex)
    for b1, b2, a1, a2 in c: top = top * (1 + b1 * z + b2 * z * z) / (1 + a1 * z + a2 * z * z)
    return np.abs(top) ** 2


# pairs: tanh(p) keeps the radius below 1
pair = lambda p, t: (-2 * np.tanh(p) * np.cos(t), np.tanh(p) ** 2)
misfit = lambda c, d, level=0.: db(section_power(c, d[:, 0]) * 10 ** (level / 10) + d[:, 3]) - d[:, 1]


def fit(name, build, start):
    d = readings(name)
    r = least_squares(lambda x: misfit(build(x), d) / d[:, 2], start, x_scale='jac', max_nfev=200)
    c = [tuple(round(float(v), 4) + 0. for v in s) for s in build(r.x)]
    m = misfit(c, d)
    print('   ' + ', '.join('%s: rms %.2f, most %.1f dB' % (p, sqrt((m[d[:, 4] == i] ** 2).mean()), abs(m[d[:, 4] == i]).max()) for i, p in enumerate(RATE) if (d[:, 4] == i).any()))
    for s in c: print('      b = [%g, %g], a = [%g, %g]' % s)
    return c


at = lambda radius, f: (np.arctanh(radius), 2 * pi * f)
print('\n2. Shapers: one curve in f / rate for all plots, with triangular dither in the loop (level 0). Sections (1 + b1/z + b2/z^2)/(1 + a1/z + a2/z^2)')
print('   tilt-4: four zeros, no pole')
fit('NS4', lambda x: [pair(x[0], x[1]) + (0, 0), pair(x[2], x[3]) + (0, 0)], [*at(.569, .0593), *at(.4864, .2602)])
print('   step-5: three zeros at 0 Hz and a pair, five poles')
fit('NS5', lambda x: [(-2, 1) + pair(x[0], x[1]), pair(x[2], x[3]) + pair(x[4], x[5]), (-1, 0, -np.tanh(x[6]), 0)],
    [*at(.7659, .0358), *at(.9829, .0275), *at(.867, .0666), np.arctanh(.955)])
print('   step-9: a zero at 0 Hz and four pairs, one pole pair')
fit('NS9', lambda x: [pair(x[0], x[1]) + pair(x[2], x[3]), pair(x[4], x[5]) + (0, 0), pair(x[6], x[7]) + (0, 0), (x[8] + x[9], x[8] * x[9], 0, 0), (-1, 0, 0, 0)],
    [*at(.9608, .0446), *at(.9011, .0953), *at(.4171, .3395), *at(.5383, .1643), .38, .39])

# SOURCE: own | a second reading of the same data: at another rate than 192 kHz the 2022 plot does not fit the 2019 one
d = readings('NS4')
for rate in (176.4, 192., 210.):
    e = d.copy()
    e[e[:, 4] == 2, 0] *= 192 / rate
    r = least_squares(lambda x: (misfit([pair(x[0], x[1]) + (0, 0), pair(x[2], x[3]) + (0, 0)], e, x[4])) / e[:, 2], [*at(.569, .0593), *at(.4864, .2602), 0.])
    print('   tilt-4 with the 2022 plot taken at %.1f kHz and the level left free: misfit %.0f, level %+.2f dB' % (rate, 2 * r.cost, r.x[4]))

# ---------------------------------------------------------------------------------------------- 3. the page's table
# SOURCE: public | ISO 389-7:2005, Table 1, up to 20 kHz, as in choices.py part 2. SOURCE: common | a second-order Butterworth low-pass at 100 kHz
HZ = [20, 50, 100, 200, 500, 1000, 2000, 3000, 4000, 6000, 8000, 10000, 12500, 14000, 16000, 18000, 20000]
SPL = [78.5, 44.0, 26.5, 14.4, 4.4, 2.4, -1.3, -5.8, -5.4, 4.3, 12.6, 13.9, 12.3, 18.4, 40.2, 73.2, 90]
FOLLOWERS = [('rise-1', -1.76, [(-.08, 0, .9, 0)], (88.2, 176.4)),  # rectangular dither; its fit is in docs/dsp/dither-notes.md
             ('tilt-4', 0, [(-1.0618, .325, 0, 0), (.0697, .2346, 0, 0)], (88.2, 176.4)),
             ('step-5', 0, [(-2, 1, -1.5008, .5971), (-1.9363, .9659, -1.5771, .7444), (-1, 0, -.9625, 0)], (352.8, 705.6)),
             ('step-9', 0, [(-1.8458, .9227, -1.4864, .8093), (.706, .3577, 0, 0), (-.5087, .3379, 0, 0), (.4868, -.1694, 0, 0), (-1, 0, 0, 0)], (352.8, 705.6))]
print('\n3. Figures for the page; `slope-5` checks the formulas. dB against triangular dither:  0-10k  0-20k    ear  20-40k    all   peak  after a DAC filter at 100 kHz')
for name, level, c, rates in FOLLOWERS + [('slope-5', 0, [(-2, 1, -2 * .24697282, .24697282 ** 2 + .80257141 ** 2), (-2, 1, -(.61864517 + .90839956), .61864517 * .90839956), (-1, 0, -.98235803, 0)], (705.6,))]:
    for rate in rates:
        f = (np.arange(200000) + .5) / 400000 * rate * 1e3
        g = section_power(c, f / rate / 1e3) * 10 ** (level / 10)
        ear = 10 ** (-np.interp(np.log(np.maximum(f, 20)), np.log(HZ), SPL) / 10) * (f < 2e4)
        row = [g[f < 1e4].mean(), g[f < 2e4].mean(), (ear * g).sum() / ear.sum(), g[(f > 2e4) & (f < 4e4)].mean(), g.mean(), g.max(), (g / (1 + (f / 1e5) ** 4)).mean()]
        print('   %-8s %6.1f kHz                              ' % (name, rate) + ''.join('%7.1f' % db(v) for v in row))
