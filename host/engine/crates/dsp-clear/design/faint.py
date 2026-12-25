# SPDX-License-Identifier: MIT
"""The weights of `clear-faint`, one shape for each kind of file:   python3 -I faint.py SHAPE...     (seconds each; no name: all)

As in edge.py the response is a sum of narrow falling steps under one Kaiser window, so everything is linear in the weights. Two things
are new: a weight may be negative, as long as the response stays under +0.001 dB, and what is made small is not the length of the ringing
but what of it an ear could notice (ear.py): weighed by the threshold of hearing at its frequency and by what the click hides before and
after itself. That sum of squares under linear limits is a convex quadratic program: one answer, and no filter of this length and with
these edges has less. Prints the lines of src/faint.rs. Needs numpy and scipy."""
import sys, os
import numpy as np
from scipy.optimize import nnls
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import ear

BETA = 40.0        # the Kaiser shape: 300 dB
STEP = np.sqrt(BETA ** 2 + np.pi ** 2) / (2 * np.pi)       # half the width of one step, times half the window's length
UP = 10 ** (0.001 / 20) - 1

def window(u): return np.i0(BETA * np.sqrt(np.clip(1 - u * u, 0, 1))) / np.i0(BETA)
_u = np.linspace(-1, 1, 6001); _x = np.linspace(-1, 1, 2001)
_s = np.array([(window(_u) * np.cos(2 * np.pi * STEP * x * _u)).sum() for x in _x])
_r = np.concatenate([[0], np.cumsum((_s[1:] + _s[:-1]) / 2)]); _r /= _r[-1]
def fall(x): return 1 - np.interp(x, _x, _r)               # one step: 1 at -1, 0 at +1 half widths

def solve(R, r, A, b):
    """min |R x + r| with A x <= b, exactly: a finite search among the sets of limits that are met with equality.
    SOURCE: common | least distance programming by non-negative least squares (Lawson and Hanson, Solving Least Squares Problems, ch. 23)"""
    size = np.linalg.norm(A, axis=1); real = size > 1e-9                    # where no step has begun a limit holds by itself
    if b[~real].min(initial=0) < -1e-9: raise ValueError("a limit nothing can meet")
    size = size[real]; A = A[real] / size[:, None]; b = b[real] / size
    Q, T = np.linalg.qr(R); c = Q.T @ r; back = np.linalg.solve(T.T, A.T).T            # x = T^-1 (z - c)
    h = -(b + back @ c); g = np.hypot(np.linalg.norm(back, axis=1), h)
    G = np.vstack([-back.T, h[None] ]) / g
    e = np.zeros(len(c) + 1); e[-1] = 1
    u, _ = nnls(G, e, maxiter=20 * G.shape[1]); v = G @ u - e
    if abs(v[-1]) < 1e-14: raise ValueError("the limits contradict each other")
    x = np.linalg.solve(T, -v[:-1] / v[-1] - c)
    over = ((A @ x - b) * size).max()
    if not over < 1e-9: raise ValueError("no answer within the limits")
    return x, over, int((u > 0).sum())

class Steps:
    def __init__(self, half_s, first, last, apart=60.0):
        self.half = half_s; self.w = STEP / half_s
        self.count = int(np.ceil((last - first - 2 * self.w) / apart)) + 1
        self.cuts = np.linspace(first + self.w, last - self.w, self.count)
    def level(self, f): return fall((np.asarray(f)[:, None] - self.cuts) / self.w)
    def taps(self, x, t):
        """The impulse response at times t (s), 1 full-scale sample of 44.1 kHz in: comparable at every rate."""
        t = np.where(np.abs(t) < 1e-12, 1e-12, t)
        return (np.sin(2 * np.pi * np.outer(t, self.cuts)) @ x) / (np.pi * t) * window(np.clip(t / self.half, -1, 1)) * (np.abs(t) <= self.half) / ear.SOURCE

def heard(steps, inner):
    """Rows R and r: |R x + r|^2 = what an ear could notice, as energy against threshold; the moments nearer than 0.4 ms count `inner`."""
    df = 25.0; f = np.arange(steps.cuts[0] - steps.w, 40000, df); fs = 88200.0; t = np.arange(0, .018, 1 / fs) + .5 / fs; ms = t * 1e3
    a = 10 ** ((ear.FULL_SCALE - ear.threshold(f)) / 20) * df * np.sqrt(2 / fs / ear.INTEGRATE) / ear.SOURCE
    m = np.sqrt(10 ** (-ear.hidden(ms) / 10) + 10 ** (-ear.hidden(-ms) / 10)) * np.where(ms < .4, inner, 1)      # both sides in one: linear phase
    M = 2 * np.cos(2 * np.pi * np.outer(t, f)) * a * m[:, None]
    return M @ steps.level(f), -M.sum(1), ms

def design(half_s, first, last, flat, least, inner, limits, ridge=1e-12, objective=None, envelope=None, weak=1e-6, apart=60.0):
    """flat: within 0.001 dB up to here; least: (Hz, dB) not lower than; limits: (Hz, dB) not higher than; envelope: (ms, dB) of all ringing"""
    s = Steps(half_s, first, last, apart); R, r, ms = (objective or heard)(s, inner)
    # sum of weights = 1: take the last weight out
    N = np.vstack([np.eye(s.count - 1), -np.ones(s.count - 1)]); e = np.zeros(s.count); e[-1] = 1
    rows, lim = [], []
    def add(A, b): rows.append(A); lim.append(b)
    f = np.linspace(first, last, 240); L = s.level(f); add(L, np.full(len(f), 1 + UP * .97)); add(-L, np.full(len(f), 1e-7))
    f = np.linspace(first, flat, 100); add(-s.level(f), np.full(len(f), -1 / (1 + UP * .97)))
    for hz, db in least: add(-s.level([hz]), np.array([-10 ** (db / 20)]))
    for hz, db in limits: add(s.level([hz]), np.array([10 ** (db / 20)]))
    if envelope:                 # the second view: all ringing, heard or not, against an envelope, `weak` as important
        t = np.arange(envelope[0][0], half_s * 980, envelope[0][0] / 40) / 1e3; top = 10 ** (np.interp(t * 1e3, *zip(*envelope)) / 20)
        c = np.exp(2j * np.pi * np.outer(t, s.cuts - s.cuts.mean())) * (weak * window(t / half_s) / (np.pi * t) / ear.SOURCE / top)[:, None]
        R = np.vstack([R, c.real, c.imag]); r = np.concatenate([r, np.zeros(2 * len(t))])
    A, b = np.vstack(rows), np.concatenate(lim)
    small = np.sqrt(ridge)       # a trace of the weights' own size, so that no two of them grow against each other
    y, over, met = solve(1e4 * np.vstack([R @ N, small * N]), 1e4 * np.concatenate([r + R @ e, small * e]), A @ N, b - A @ e)
    return s, N @ y + e, over

def report(name, s, x, rate=705600.0):
    n = int(s.half * rate); t = np.arange(-n, n + 1) / rate; h = s.taps(x, t); f = np.linspace(s.cuts[0] - s.w, s.cuts[-1] + s.w, 40001); H = s.level(f) @ x
    e = [f[np.nonzero(H > 10 ** (d / 20))[0][-1]] / 1e3 for d in (-.001, -.1, -3, -100)]; first = f[np.nonzero(H < 10 ** (-.00101 / 20))[0][0]] / 1e3
    y = h * ear.SOURCE / rate * 16; q = ear.ear(y, rate, n); g = [ear.rings(y, rate, n, d)[0] for d in (-60, -100, -140)]
    print(f"{name:14} -.001/-.1/-3/-100 dB at {first:.3f} {e[1]:.3f} {e[2]:.3f} {e[3]:.3f} | top {20 * np.log10(H.max()):+.4f} dB | ear {q[0]:.1f} before {q[1]:.1f} after {q[2]:.1f} ring {10 * np.log10(10 ** (q[1] / 10) + 10 ** (q[2] / 10)):.1f} | rings {g[0]:.2f} {g[1]:.2f} {g[2]:.2f} ms | {s.count} steps, |x| {np.abs(x).sum():.2f}")

def plain_only(steps, inner):
    """Above 28 kHz nobody hears anything: the first view has nothing to say there, the second decides alone."""
    return np.zeros((1, steps.count)), np.zeros(1), None

ring = lambda a, b, c, d: [(a, -60), (b, -100), (c, -140), (d, -220), (99, -220)]
# half the window, s; first step begins, last one ends, Hz; within 0.001 dB up to, Hz; the ringing drawn for, ms; the rest as in design()
SHAPES = {
    "44": (.036, 19400, 22050, 20000, dict(inner=.3, envelope=ring(1.0, 1.8, 2.6, 4.5), weak=1e-7, apart=40)),
    "48": (.018, 19000, 24000, 20000, dict(inner=.1, envelope=ring(.55, .9, 1.25, 2.1), weak=1e-8, apart=80)),
    "88": (.004, 26000, 44100, 27000, dict(inner=0, envelope=ring(.14, .20, .25, .38), weak=1.0, apart=250, objective=plain_only)),
    "176": (.0012, 26000, 80000, 27000, dict(inner=0, envelope=ring(.04, .06, .08, .13), weak=1.0, apart=900, objective=plain_only)),
}
def shape(name):
    half, first, last, flat, more = SHAPES[name]
    return design(half, first, last, flat, [], more["inner"], [], **{k: v for k, v in more.items() if k != "inner"})

if __name__ == "__main__":
    for name in sys.argv[1:] or ("44", "48", "88", "176"):
        s, x, over = shape(name); report(name, s, x, 705600.0 if s.half > .01 else 2822400.0)
        print(f"    // half the window {s.half!r} s; {s.count} steps from {float(s.cuts[0])!r} to {float(s.cuts[-1])!r} Hz")
        for i in range(0, s.count, 5): print("    " + " ".join(f"{float(v)!r}," for v in x[i:i + 5]))
