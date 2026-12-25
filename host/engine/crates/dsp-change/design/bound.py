# SPDX-License-Identifier: MIT
"""How short can a full mute of a tone at 100 dB SPL be, whatever its curve, before it is heard as a sound of its own?

The gain falls from 1 to 0 with slope -k(t), k of area 1 and T long. At frequency f the tone f0 then leaves k's spectrum K(f-f0) / (2 pi (f-f0)),
and its mirror at -f0 the same about -f0. What counts is the energy in every auditory band that the tone itself does not cover (centre further from it
than its own ERB and half the band's: the rule of dsp-level/design/ramp_study.py), against the threshold of hearing over 200 ms, at the tone's worst
phase. Energy is a square of something linear in k, so the least worst excess for a given T is a convex problem with one answer. It is found by
cutting planes: linear programs whose planes touch the worst bands, until the worst band and the program agree. An optimal k can be taken symmetric
(turned round it leaves the same energy, and the mean of both no more). k is a sum of cubic B-splines; the known curves are taken in closed form.

    python3 bound.py            the table (about a minute, two processes)
"""
from concurrent.futures import ProcessPoolExecutor
import numpy as np
from scipy.optimize import linprog
from scipy.special import spherical_jn
from ear import *

N = 24          # splines in one half of the slope
POINTS = 24     # frequencies in a band

def bands(f0, step=0.4):
    """Frequencies in each band that counts, and what turns an amplitude there into the root of its share of the band's energy over the allowed."""
    c = from_erb_number(np.arange(0.8, 38, step))
    # And the two that lie closest to the tone, where it is worst.
    for side in (-1, 1):
        x = f0
        for _ in range(60): x = max(f0 + side * (erb(f0) + erb(max(x, 1)) / 2 * 1.0001), 1.0)
        c = np.r_[c, x]
    c = c[(c > 20) & (c < 16000) & (np.abs(c - f0) >= (erb(f0) + erb(c) / 2) * 0.9999)]
    f = c[:, None] + erb(c)[:, None] * ((np.arange(POINTS) + 0.5) / POINTS - 0.5)
    ref = 0.5 * 10 ** ((threshold(c) - SPL) / 10) * INTEGRATION
    w = np.sqrt(2 * erb(c) / POINTS / ref)[:, None] * np.where(f > 1, 1.0, 0.0)
    return c, f, w

def parts(K, f0, f, w):
    """The tone's and its mirror's amplitude at f, times w. K may give one number for each f or a row."""
    a, b = K((f - f0).ravel()), K((f + f0).ravel())
    s = lambda y, d: (y.T / (4 * np.pi * d.ravel()) * w.ravel()).T
    return s(a, f - f0), s(b, f + f0)

def excess(shape, f0, T, level=0.0, step=0.4):
    """dB over the threshold in the worst band for a slope with the spectrum shape(v T)."""
    _, f, w = bands(f0, step)
    a, b = (y.reshape(f.shape) for y in parts(lambda v: shape(v * T), f0, f, w))
    return 10 * np.log10(max(np.max(np.sum((a + b) ** 2, 1)), np.max(np.sum((a - b) ** 2, 1))) + 1e-30) + level

def best(columns, extra, f0s, T, rounds=40):
    """Least worst excess in dB over the tones f0s of a slope columns(v T) @ k, k[0..] with the program's `extra` (A_ub, b_ub, A_eq, b_eq, bounds)."""
    sets = []
    for f0 in f0s:
        _, f, w = bands(f0)
        a, b = parts(lambda v: columns(v * T), f0, f, w)
        n = a.shape[1]
        sets += [(a + b).reshape(*f.shape, n), (a - b).reshape(*f.shape, n)]
    L = np.concatenate(sets)                                       # band, point, column
    size = np.sqrt(np.max(np.sum(L ** 2, 1)))
    L = L / size
    A_ub, b_ub, A_eq, b_eq, bounds, k = extra(n)
    cuts = [np.zeros((0, n + 1))]
    for _ in range(rounds):
        y = L @ k                                                  # band, point
        e = np.sqrt(np.sum(y ** 2, 1))
        t = e.max()
        if len(cuts) > 1 and t <= low * 1.01 + 1e-12: break
        near = np.argsort(-e)[:40]
        cuts.append(np.c_[np.einsum("bp,bpn->bn", y[near] / np.maximum(e[near], 1e-300)[:, None], L[near]), -np.ones(len(near))])
        A = np.vstack([np.c_[A_ub, np.zeros(len(A_ub))]] + cuts)
        r = linprog(np.r_[np.zeros(n), 1], A_ub=A, b_ub=np.r_[b_ub, np.zeros(len(A) - len(b_ub))], A_eq=np.c_[A_eq, np.zeros(len(A_eq))] if len(A_eq) else None,
                    b_eq=b_eq if len(A_eq) else None, bounds=bounds + [(0, None)], method="highs-ds")
        k, low = r.x[:n], r.x[-1]
    return 20 * np.log10(max(low, 1e-15) * size), 20 * np.log10(max(t, 1e-15) * size), k

def any_curve(f0, T, n=N):
    """The bound for one tone: (from below, reached, the slope's splines from the middle outwards)."""
    h = 1 / (2 * n + 3)                                            # 2n splines of four intervals fill the slope
    x = (np.arange(n) + 0.5) * h
    def columns(u): return np.cos(2 * np.pi * np.outer(u, x)) * (np.sinc(u * h) ** 4)[:, None]
    start = np.exp(-0.5 * (x / 0.16) ** 2)
    extra = lambda n: (np.zeros((0, n)), np.zeros(0), np.ones((1, n)), np.ones(1), [(0, None)] * n, start / start.sum())
    return best(columns, extra, [f0], T)

# Slopes in closed form, by v x T.
def line(u): return np.sinc(u)
def smooth(p):                                                     # (x (1-x))^p: the smoothstep of degree 2p + 1
    c = np.prod(np.arange(1, 2 * p + 2, 2.0))
    def K(u):
        z = np.pi * np.abs(u) + 1e-9
        return np.where(z < 1e-3, 1.0, c * spherical_jn(p, z) / z ** p)
    return K
def kaiser(beta):
    def K(u):
        s = np.sqrt((beta ** 2 - (np.pi * u) ** 2).astype(complex)) + 1e-12
        return (np.sinh(s) / s).real * beta / np.sinh(beta)
    return K

def shortest(fn, lo=0.8e-3, hi=0.4, scan=50, steps=6):
    """The least T from which on fn(T) stays at or under 0."""
    ts = np.geomspace(lo, hi, scan)
    bad = [i for i, t in enumerate(ts) if fn(t) > 0]
    if not bad: return lo
    if bad[-1] == scan - 1: return np.inf
    a, b = ts[bad[-1]], ts[bad[-1] + 1]
    for _ in range(steps):
        m = np.sqrt(a * b)
        a, b = (m, b) if fn(m) > 0 else (a, m)
    return b

CURVES = [("degree 5", smooth(2)), ("degree 9", smooth(4)), ("kaiser 7", kaiser(7)), ("kaiser 9", kaiser(9)), ("kaiser 11", kaiser(11))]
TONES = [30, 40, 60, 80, 100, 150, 200, 300, 400, 700, 1000, 2000, 4000, 8000, 16000]

def row(f0):
    rs = [shortest(lambda t: excess(s, f0, t)) for _, s in CURVES]
    lo, hi = min(rs) * 0.4, min(rs) * 1.02                         # under the bound every curve is heard; the program says so from below
    for _ in range(6):
        m = np.sqrt(lo * hi)
        lo, hi = (m, hi) if any_curve(f0, m)[0] > 0 else (lo, m)
    return f"{f0:6d} {hi*1e3:7.1f} | " + " ".join(f"{t*1e3:9.1f}" for t in rs) + f" | {excess(line, f0, .02):8.1f} {excess(smooth(2), f0, .01):8.1f} {excess(smooth(4), f0, .1):8.1f}"

if __name__ == "__main__":
    print("A full mute at 100 dB SPL: least length in ms at which nothing apart from the tone is over the threshold | dB over it")
    print(f"{'tone':>6} {'bound':>7} | " + " ".join(f"{n:>9}" for n, _ in CURVES) + " | line 20 ms, deg 5 10 ms, deg 9 100 ms")
    with ProcessPoolExecutor(2) as pool:
        for r in pool.map(row, TONES): print(r, flush=True)
