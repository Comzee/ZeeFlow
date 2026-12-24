# SPDX-License-Identifier: MIT
"""Chord's WTA window against every published figure (computed here).
1. Tukey windows (flat top, cosine tapers) for taper fraction r = 0..1, Hann, Kaiser, rectangle: width in Hz from the
   corner to -100 dB at 1,015,808 taps, 705.6 kHz (the M Scaler's own tap count), for four meanings of "corner".
2. A bound that holds for EVERY window: with the central fraction f of the coefficients exactly equal to the sinc, the
   smallest possible distance from the -6 dB point to -100 dB, by linear programming over the free outer taps.
3. How far a Hann-windowed sinc's coefficients are from the sinc's, in bits.
Usage: python3 wta_bound.py"""
import sys
import numpy as np
from scipy.optimize import linprog, brentq
from scipy.signal import windows as sw
sys.argv = [sys.argv[0], "16384", "64"]
import winlaw as W

BIN = 705600 / 1015808
print(f"# bin = {BIN:.4f} Hz.  Watts 2020: rectangular 'some 6 kHz', WTA 'some 12 Hz', Kaiser 'only 3 Hz'; GoldenSound "
      "2022: over 100 dB in less than 15 Hz")


def widths(w):
    b, T = W.tail(w)
    i = np.nonzero(np.abs(T) > 1e-5)[0][-1]
    if b[i] > 0.4 * b[-1]:
        return None
    s = b[i + 1]
    # corners on the passband side: response 1 - T(b) at distance b below the cutoff (b<0 side), i.e. 1-|T|
    def corner(db):
        lvl = 1 - 10 ** (-db / 20)
        j = np.nonzero(np.abs(T) > lvl)[0]
        return b[j[-1] + 1] if len(j) else 0
    p100 = s
    return [s * BIN, (s - brent3(b, T)) * BIN, (s + corner(0.1)) * BIN, (s + p100) * BIN]


def brent3(b, T):
    # -3 dB lies on the passband side of the cutoff: 1 - T(b) = 0.7079 -> T = 0.2921, distance b below fc
    j = np.nonzero(T < 0.292)[0][0]
    return -b[j]


print(f"{'window':28s} {'-6dB->-100':>11s} {'-3dB->-100':>11s} {'-0.1->-100':>11s} {'both 100':>9s}   (Hz)")
for r in (0.02, 0.05, 0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.85, 0.9, 0.92, 0.94, 0.96, 0.98, 1.0):
    v = widths(sw.tukey(W.M + 1, r))
    if v:
        print(f"{'Tukey r=%.2f%s' % (r, ' (Hann)' if r == 1 else ''):28s}" + "".join(f"{q:12.2f}" for q in v))
for be in (8, 10.06, 12, 14):
    print(f"{'Kaiser beta=%g' % be:28s}" + "".join(f"{q:12.2f}" for q in widths(np.kaiser(W.M + 1, be))))
print(f"{'rectangle (envelope)':28s}{1e5/np.pi**2*BIN:12.0f}   first |H| < -100 dB crossing region; -60 dB: {1e3/np.pi**2*BIN:.0f} Hz")

print("# 2. bound: central fraction f of the taps exactly sinc, the outer window values free in [0, 1] (N = 403, cutoff")
print("#    fs/4, equal passband and stopband error by symmetry): smallest possible -6 dB -> -100 dB distance, and to -80 dB")


def lp(f, b0, N=403):
    M = N // 2
    n = np.arange(1, M + 1, 2)                          # odd taps only: the even ones of a half-band sinc are zero
    hs = np.sin(np.pi * n / 2) / (np.pi * n)
    fixed = n <= f * M
    wst = np.pi / 2 + 2 * np.pi * b0 / N
    k = 6 * M
    g = wst + (np.pi - wst) * (1 - np.cos(np.pi / 2 * np.linspace(0, 1, k)))
    C = 2 * np.cos(np.outer(g, n)) * hs                 # columns times the window value
    base = 0.5 + C[:, fixed].sum(1)
    A = C[:, ~fixed]
    S = 1e4
    A2 = np.vstack([np.hstack([S * A, -np.ones((k, 1))]), np.hstack([-S * A, -np.ones((k, 1))])])
    m = A.shape[1]
    c = np.zeros(m + 1); c[-1] = 1
    r = linprog(c, A_ub=A2, b_ub=np.concatenate([-S * base, S * base]), bounds=[(0, 1)] * m + [(0, None)],
                method="highs-ds")
    assert r.status == 0, r.message
    w = r.x[:m]
    return np.max(np.abs(base + A @ w))                 # evaluated, not the solver's own objective


for A in (80, 100):
    for f in (0.0, 0.25, 0.4, 0.5, 0.6, 0.75):
        lo, hi = 1.0, 100.0
        for _ in range(14):
            mid = 0.5 * (lo + hi)
            lo, hi = (mid, hi) if lp(f, mid) > 10 ** (-A / 20) else (lo, mid)
        print(f"  {A} dB, f = {f:4.2f}: {hi:6.2f} bins = {hi*BIN:6.2f} Hz", flush=True)

print("# 3. |h_windowed - h_sinc| re the centre tap, 1,015,808 taps at x16 (63,488 input samples)")
x = np.linspace(1e-6, 1, 200001)
env = 1 / (np.pi * x * 63488 / 2)
for name, w in (("Hann", np.cos(np.pi * x / 2) ** 2), ("Tukey 0.5", np.where(x < 0.5, 1, np.cos(np.pi * (x - 0.5)) ** 2)),
                ("Kaiser beta 10", np.i0(10 * np.sqrt(1 - x * x)) / np.i0(10))):
    e = (1 - w) * env
    j = np.argmax(e)
    print(f"  {name:15s} largest change {e[j]:.2e} = {-np.log2(e[j]):.2f} bits, at x = {x[j]:.2f}; share of taps changed by"
          f" less than 2^-17: {np.mean(e < 2**-17):.2f}, 2^-20: {np.mean(e < 2**-20):.2f}, 2^-24: {np.mean(e < 2**-24):.2f}")
