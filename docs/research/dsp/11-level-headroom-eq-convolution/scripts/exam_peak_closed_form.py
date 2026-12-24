#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""The largest intersample peak K(beta) of a signal band-limited to beta*fs/2 with |samples| <= 1, in closed form.
With T = 1/(1 - beta):
  upper bound, every beta:  K <= U(beta) = max_t0 sum_n |h(t0 - n)|, h(t) = sinc(t) sinc(t/T). The spectrum of h is a
      trapezoid: 1 up to beta*fs/2, a straight line to 0 at (2 - beta)*fs/2, so sum_n f(n) h(t - n) = f(t) for every f
      of the class (no image falls in the band) and |f(t0)| <= sum |h(t0 - n)|.
  exact at integer T:       K(1 - 1/T) = (1/T) sum_{j=0}^{T-1} csc((2j+1) pi / 2T), the Lebesgue constant of
      trigonometric interpolation in T equidistant points; attained by (-1)^n times a +-1 square wave of half period T.
  exact at beta = 1/r:      1/cos(pi beta/2) (Ehlich-Zeller, Boche-Wunder).
  growth:                   K ~ (2/pi)(ln T + gamma + ln(8/pi)).
Checked here against the linear program (a lower bound for every N). Usage: exam_peak_closed_form.py"""
import os, sys
import numpy as np
sys.dont_write_bytecode = True
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from isp_optimal_bound_lp import lp_peak  # noqa: E402

db = lambda v: 20 * np.log10(v)
n = np.arange(-400000, 400001)


def U(beta, t0=0.5):
    T = 1 / (1 - beta); t = t0 - n
    s = np.sum(np.abs(np.sinc(t) * np.sinc(t / T)))
    return s + 2 * T * abs(np.sin(np.pi * t0)) / np.pi ** 2 * (2 / np.pi) / n[-1]  # tail, mean of |sin| = 2/pi


def lam(T):
    return np.sum(1 / np.sin((2 * np.arange(T) + 1) * np.pi / (2 * T))) / T


asym = lambda T: 2 / np.pi * (np.log(T) + np.euler_gamma + np.log(8 / np.pi))

if __name__ == "__main__":
    print("1. beta = 1 - 1/T: closed form, linear program (two periods), upper bound U, asymptote")
    for T in (2, 3, 4, 5, 6, 8, 10, 12, 16, 20):
        v = [lp_peak(2 * T * k, (T - 1) * k, 0.5)[0] for k in (6, 12)]
        print(f"  T={T:2d} beta={1-1/T:.4f}: {lam(T):.6f} ({db(lam(T)):+.3f} dB)  LP {v[0]:.6f} {v[1]:.6f}  U {U(1-1/T):.6f}  "
              f"asymptote {asym(T):.4f}", flush=True)
    print("2. audio cases: LP (lower bound) <= K <= U (upper bound); older bounds 1/cos(pi beta/2) and 1/sqrt(1-beta)")
    for name, N, H in (("11.025k@44.1k", 400, 100), ("16k@44.1k", 441, 160), ("18k@44.1k", 441, 180), ("20k@44.1k", 441, 200),
                       ("20k@48k", 480, 200), ("21k@44.1k", 441, 210), ("21.5k@44.1k", 441, 215), ("20k@88.2k", 441, 100),
                       ("20k@96k", 480, 100), ("20k@176.4k", 441, 50), ("20k@192k", 480, 50)):
        b = 2 * H / N; lo = lp_peak(N, H, 0.5)[0]; up = U(b); w = 1 / np.cos(np.pi * b / 2); s = 1 / np.sqrt(1 - b)
        hi = min(up, w)
        print(f"  {name:14s} beta={b:.4f} T={1/(1-b):6.3f}: LP {lo:.5f} ({db(lo):+.3f} dB)  U {up:.5f} ({db(up):+.3f})  "
              f"1/cos {db(w):+.2f}  1/sqrt {db(s):+.2f}  -> K known to {db(hi/lo):.3f} dB", flush=True)
    print("3. position of the peak: U(t0) and LP(t0), dB, beta = 400/441")
    for t0 in (0.05, 0.1, 0.2, 0.3, 0.4, 0.45, 0.5):
        print(f"  t0={t0}: U {db(U(400/441, t0)):+.3f}  LP {db(lp_peak(441, 200, t0)[0]):+.3f}")
    for b in (0.6, 0.72, 0.8163, 0.907, 0.9524, 0.9751):
        g = np.linspace(0.02, 0.5, 49); u = np.array([U(b, t) for t in g])
        print(f"  beta={b}: U(t0) is largest at t0 = {g[np.argmax(u)]:.2f}, increasing on the grid: {bool(np.all(np.diff(u) > 0))}")
    print("4. closed form and asymptote for long filters: T, K, dB")
    for T in (21, 44, 100, 1000):
        print(f"  T={T}: {lam(T):.4f} ({db(lam(T)):+.2f} dB), asymptote {asym(T):.4f}")
