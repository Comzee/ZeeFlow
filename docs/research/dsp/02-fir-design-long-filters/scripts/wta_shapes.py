# SPDX-License-Identifier: MIT
"""Windows whose central fraction f is exactly 1 ("half the coefficients identical to an ideal sinc", Watts 2018 talk)
with tapers of different shapes on the outer parts: how wide is the transition at -100 dB (and other depths)?
Compared with the Hann window, whose b(100 dB) = 17.1 bins reproduces Watts' "WTA some 12 Hz" at 1M taps, 705.6k.
Large-N tail law of window-method.md (b = half-transition in bins, cutoff to error delta). topic 02, computed here.
Usage: python3 wta_shapes.py"""
import numpy as np
from scipy.signal import windows as sw
import sys
sys.argv = [sys.argv[0], "16384", "32"]
import winlaw as W

AS = [80, 100, 120, 140]


def bof(w):
    b, T = W.tail(w)
    out = []
    for A in AS:
        d = 10 ** (-A / 20)
        i = np.nonzero(np.abs(T) > d)[0][-1]
        out.append(b[i + 1] if b[i] < 0.45 * b[-1] else np.inf)
    return out


def flat_taper(f, rise):
    """window of M+1 points, flat over the central fraction f, rising with rise(t), t in [0,1] on each outer part."""
    n = W.M + 1
    x = np.abs(np.linspace(-1, 1, n))
    w = np.ones(n)
    edge = x > f
    t = (1 - x[edge]) / (1 - f)          # 0 at the outer end, 1 at the join
    w[edge] = rise(t)
    return w


def cosine(t):
    return 0.5 * (1 - np.cos(np.pi * t))


def kaiser_rise(beta):
    from scipy.special import i0
    return lambda t: i0(beta * np.sqrt(np.clip(1 - (1 - t) ** 2, 0, 1))) / i0(beta)


def planck(t):
    t = np.clip(t, 1e-12, 1 - 1e-12)
    z = 1 / t - 1 / (1 - t)
    return 1 / (1 + np.exp(np.clip(z, -700, 700)))


print("# b(A) in bins; 1 bin = 0.673 Hz at 1M taps and 705.6 kHz (Watts' WTA: 'some 12 Hz' = 17.8 bins at -100 dB)")
print("# window" + " " * 34 + "".join(f"{A:>9d}" for A in AS))
print(f"{'Hann (whole length tapered)':40s}" + "".join(f"{v:9.2f}" for v in bof(sw.hann(W.M + 1))))
for beta in (8, 10, 12):
    print(f"{'Kaiser whole length beta=%g' % beta:40s}" + "".join(f"{v:9.2f}" for v in bof(sw.kaiser(W.M + 1, beta))))
for f in (0.5, 0.25):
    print(f"--- flat centre fraction f = {f}")
    print(f"{'  cosine taper (Tukey r=%g)' % (1 - f):40s}" + "".join(f"{v:9.2f}" for v in bof(flat_taper(f, cosine))))
    print(f"{'  Planck taper':40s}" + "".join(f"{v:9.2f}" for v in bof(flat_taper(f, planck))))
    for beta in (4, 6, 8, 10, 12, 14):
        print(f"{'  Kaiser-half taper beta=%g' % beta:40s}" + "".join(f"{v:9.2f}" for v in bof(flat_taper(f, kaiser_rise(beta)))))
