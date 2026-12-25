# SPDX-License-Identifier: MIT
"""One curve for every tone, in closed form: slope 1 + sum 2 a_n cos(2 pi n x), so the way itself is x + sum a_n sin(2 pi n x) / (pi n).

For a length T the a_n that make the worst tone (25 Hz to 16 kHz, full mute, 100 dB SPL) as quiet as can be are the answer of one convex program
(bound.py). Slopes under 0 are ruled out: the way only ever goes forward, so the level never leaves what lies between the old and the new one.

    python3 curve.py            the least length by the number of cosines, and the curve that src/curve.rs uses (under a minute)
"""
import sys
import numpy as np
from ear import *
from bound import best, excess, kaiser, smooth

TONES = np.geomspace(25, 16000, 16)

def solve(T, terms):
    """(least worst excess in dB, a)"""
    def columns(u):                                        # about the middle every cosine is even: its spectrum is real, with the sign (-1)^n
        return np.stack([np.sinc(u)] + [(np.sinc(u - n) + np.sinc(u + n)) * (-1) ** n for n in range(1, terms + 1)], 1)
    x = np.linspace(0, 0.5, 80)
    slope = np.stack([np.ones(len(x))] + [2 * np.cos(2 * np.pi * n * x) for n in range(1, terms + 1)], 1)
    first = np.zeros(terms + 1); first[:3] = 1, -0.59, 0.09
    extra = lambda n: (-slope, np.zeros(len(x)), np.eye(1, n), np.ones(1), [(None, None)] * n, first)
    _, reached, k = best(columns, extra, TONES, T)
    return reached, k[1:]

def cosines(a):
    def K(u): return np.sinc(u) + sum(c * (-1) ** (n + 1) * (np.sinc(u - n - 1) + np.sinc(u + n + 1)) for n, c in enumerate(a))
    return K

LENGTH = 0.080
if __name__ == "__main__":
    fine = np.geomspace(22, 17000, 60)
    worst = lambda k, T: max(excess(k, f, T) for f in fine)
    print("excess in dB over the threshold, worst tone, by length and number of cosines (between the tones it was made for)")
    for ms in (65, 70, 75, 80, 90):
        row = []
        for terms in (2, 3, 4):
            e, a = solve(ms / 1e3, terms)
            row.append(f"{terms}: {e:+5.1f} ({worst(cosines(a), ms/1e3):+5.1f})")
        print(f"{ms} ms   " + "   ".join(row) + "   " + ", ".join(f"{n} {worst(s, ms/1e3):+.1f}" for n, s in (("kaiser 7", kaiser(7)), ("kaiser 9", kaiser(9)), ("degree 9", smooth(4)))), flush=True)
    a = np.round(solve(LENGTH, 3)[1], 6)
    x = np.linspace(0, 1, 5001)
    print(f"for {LENGTH*1e3:.0f} ms: a = {list(map(float, a))}, least slope {np.min(1 + sum(2 * c * np.cos(2 * np.pi * (n + 1) * x) for n, c in enumerate(a))):.4f}, {worst(cosines(a), LENGTH):+.1f} dB")
