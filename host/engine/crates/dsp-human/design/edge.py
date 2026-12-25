# SPDX-License-Identifier: MIT
"""Draws the edges of `human` and `human-hires` and writes ../src/tables.rs (python3 edge.py --write). Units: kHz and ms. docs/dsp/human.md has the why.

An edge is a sum of 88 narrow steps under one Kaiser window; step j sits at cut_j with a complex share a + ib. `a` rings alike on both sides of a
sound, `b` with opposite signs, so b takes from the ringing before a sound and gives to the ringing after it. Least squares finds the shares: the
least ringing, weighed by how keen an ear is at each frequency and by what the sound itself hides around it (docs/dsp/human.md "How it works").
"""
import os
os.environ.update(OPENBLAS_NUM_THREADS="1", OMP_NUM_THREADS="1", MKL_NUM_THREADS="1")
import sys
from pathlib import Path
import numpy as np
import scipy.linalg as la
from scipy.integrate import cumulative_trapezoid

BETA, STEPS = 36.0, 88
# name: (the fall begins, it ends, mirrored). Mirrored about half the source's rate: the source's own samples pass unchanged.
EDGES = {"CD": (19.0, 44.1 - 19.0, True), "DAT": (19.0, 48.0 - 19.0, True), "HIRES": (20.0, 44.1, False)}


def step(f, cuts, half):
    """A step's response at f: the running integral over the window's main lobe."""
    g = np.linspace(-BETA, BETA, 60001)[1:-1]
    q = np.sqrt(BETA**2 - g**2)
    r = cumulative_trapezoid(np.sinh(q) / q, initial=0)
    return np.interp(2 * np.pi * half * (cuts[None, :] - f[:, None]), g, r / r[-1])


def keen(f):
    """How keen an ear is, against 20 kHz: 3.25 dB less for each kHz further up."""
    return 10 ** (-3.25 * np.clip(f - 20, -2, 4) / 20)


def heard(t):
    """How much of a ringing's power counts, t ms after the sound: little within 1 ms before it and 10 ms after."""
    before = t**4 / (1 + t**4)
    return np.where(t <= 0, before, 0.04 * before + 0.96 * t**4 / (1e4 + t**4))


def design(begin, end, mirrored):
    width = end - begin
    half = STEPS / width
    cuts = np.linspace(begin + 5.5 / half, end - 5.5 / half, STEPS)
    n, fine = 384, 16
    f = np.linspace(begin, end, n + 1)
    u = np.fft.fftfreq(n * fine, 1 / n)                       # time in 1/width
    gram = lambda w: la.toeplitz(np.fft.fft(w / fine)[:n])
    ear = keen((f[1:] + f[:-1]) / 2)
    near = gram(heard(u / width) / np.where(u == 0, 1, u * np.sinc(u / n)) ** 2) * np.outer(ear, ear)
    # the second view, weak: all ringing against an envelope that falls to -100 dB, heard or not
    late = np.abs(u) - 3.5
    envelope = np.maximum(-100, -54 - np.minimum(72 * late, 13 * late))
    plain = gram(10 ** (-envelope / 10) / np.sinc(u / n) ** 2).real
    x = la.solve(near, np.ones(n), assume_a="pos")
    R = near + 0.006 / x.sum().real * plain
    K = -np.diff(step(f, cuts, half), axis=0)
    R = K.T @ R @ K
    if mirrored:                                              # the mirror step has the conjugate share
        e = np.eye(STEPS // 2)
        M = np.hstack([np.vstack([e, e[::-1]]), 1j * np.vstack([e, -e[::-1]])])
        c = np.r_[2 * np.ones(STEPS // 2), np.zeros(STEPS // 2)]
        v = la.solve((M.conj().T @ R @ M).real, c, assume_a="pos")
        return half, cuts, M @ (v / (c @ v))
    v = la.solve(R, np.ones(STEPS), assume_a="pos")
    return half, cuts, v / v.sum()


if __name__ == "__main__":
    out = ["// SPDX-License-Identifier: MIT", "//! Written by design/edge.py: (a, b) of every step.", "", "use super::Edge;"]
    for name, edge in EDGES.items():
        half, cuts, x = design(*edge)
        out += ["", "#[rustfmt::skip]", f"pub const {name}: Edge = Edge {{",
                f"    half_ms: {half!r}, first_khz: {float(cuts[0])!r}, last_khz: {float(cuts[-1])!r},", "    shares: ["]
        out += [f"        ({float(z.real)!r}, {float(z.imag)!r})," for z in x] + ["    ],", "};"]
    text = "\n".join(out) + "\n"
    path = Path(__file__).resolve().parents[1] / "src/tables.rs"
    if "--write" in sys.argv:
        path.write_text(text)
    print(path, "is what this script writes" if path.exists() and path.read_text() == text else "DIFFERS")
