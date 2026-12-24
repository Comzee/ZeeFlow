#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Round-off of three more second-order structures at low f0/fs, on the same cases and signal as biquad_numerics.py:
  CPL   coupled ("normal", Gold-Rader) form: states rotate by r(cos t, sin t); poles stored as 1-r cos t and r sin t
        ("origin at z = 1") in CPL1, directly in CPL
  LAT   two-multiplier lattice-ladder (Gray-Markel) with reflection coefficients k1 = a1/(1+a2), k2 = a2
  NLAT  normalised lattice-ladder (k and sqrt(1-k^2))
  DF1e  DF1 with a1 = -2 + e1, a2 = 1 - e2 (only the small parts stored, the integer parts added exactly), no error
        feedback: shows that coefficient storage alone does not fix a direct form's round-off
Errors are against the same rounded coefficients in 80-bit arithmetic; the response error is that of the rounded
coefficients. Usage: python3 biquad_structures2.py"""
import os, sys
import numpy as np
sys.dont_write_bytecode = True
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from biquad_numerics import rbj_peak, rbj_hpf, db, LD  # noqa: E402


def coefs(b, a):
    """Exact (longdouble) parameters of each structure from b, a."""
    b = [LD(v) for v in b]; a1, a2 = LD(a[1]), LD(a[2])
    u = -a1 / 2; v = np.sqrt(a2 - u * u)  # poles u +- jv (complex pair in all cases here)
    d = b[0]; r1 = b[1] - d * a1; r2 = b[2] - d * a2  # residue numerator r1 z + r2 over z^2 + a1 z + a2
    # s1' = u s1 - v s2 + x ; s2' = v s1 + u s2 ; y = d x + c1 s1 + c2 s2 -> (c1 (z-u) + c2 v)/(z^2 + a1 z + a2)
    c1 = r1; c2 = (r2 + r1 * u) / v
    k2 = a2; k1 = a1 / (1 + a2)
    v2 = b[2]; v1 = b[1] - v2 * a1; v0 = b[0] - v1 * k1 - v2 * a2
    return dict(CPL=(u, v, d, c1, c2), CPL1=(1 - u, v, d, c1, c2), LAT=(k1, k2, v0, v1, v2),
                NLAT=(k1, k2, np.sqrt(1 - k1 * k1), np.sqrt(1 - k2 * k2), v0, v1, v2),
                DF1e=(a1 + 2, 1 - a2, b[0], b[1], b[2]))


def run(kind, x, p, T):
    p = [T(q) for q in p]; y = np.empty(len(x), dtype=T); s1 = s2 = T(0)
    if kind == "CPL":
        u, v, d, c1, c2 = p
        for i, xi in enumerate(x):
            y[i] = d * xi + c1 * s1 + c2 * s2
            s1, s2 = u * s1 - v * s2 + xi, v * s1 + u * s2
    elif kind == "CPL1":
        e, v, d, c1, c2 = p
        for i, xi in enumerate(x):
            y[i] = d * xi + c1 * s1 + c2 * s2
            s1, s2 = s1 + (xi - e * s1 - v * s2), s2 + (v * s1 - e * s2)
    elif kind == "LAT":
        k1, k2, v0, v1, v2 = p
        for i, xi in enumerate(x):
            f1 = xi - k2 * s2; g2 = k2 * f1 + s2
            f0 = f1 - k1 * s1; g1 = k1 * f0 + s1
            y[i] = v0 * f0 + v1 * g1 + v2 * g2
            s1, s2 = f0, g1
    elif kind == "NLAT":
        k1, k2, c1, c2, v0, v1, v2 = p
        for i, xi in enumerate(x):
            f1 = c2 * xi - k2 * s2; g2 = k2 * xi + c2 * s2
            f0 = c1 * f1 - k1 * s1; g1 = k1 * f1 + c1 * s1
            y[i] = v0 * f0 + v1 * g1 + v2 * g2
            s1, s2 = f0, g1
    else:
        e1, e2, b0, b1, b2 = p; two = T(2); x1 = x2 = y1 = y2 = T(0)
        for i, xi in enumerate(x):
            yi = (b0 * xi + b1 * x1 + b2 * x2) + (two * y1 - y2) - e1 * y1 + e2 * y2
            x2, x1, y2, y1 = x1, xi, y1, yi; y[i] = yi
    return y


def scaled(kind, p):
    """Ladder taps of the normalised lattice: its f0 is LAT's times c1 c2, its g1 is LAT's times c2, g2 is the same."""
    if kind != "NLAT":
        return p
    k1, k2, c1, c2, v0, v1, v2 = p
    return (k1, k2, c1, c2, v0 / (c1 * c2), v1 / c2, v2)


def gain(kind, p, zz):
    """|H| at the point zz of the unit circle from the (rounded) parameters, by the 2x2 state equations or directly."""
    p = [LD(q) for q in p]
    if kind in ("CPL", "CPL1"):
        u = p[0] if kind == "CPL" else 1 - p[0]
        return abs(p[2] + (p[3] * (zz - u) + p[4] * p[1]) / ((zz - u) ** 2 + p[1] ** 2))
    if kind == "DF1e":
        z = 1 / zz
        return abs((p[2] + p[3] * z + p[4] * z * z) / (1 + (p[0] - 2) * z + (1 - p[1]) * z * z))
    if kind == "LAT":
        k1, k2, v0, v1, v2 = p
        f0, g1, g2 = (-k1, -k2, LD(1)), (1 - k1 * k1, -k1 * k2, k1), (LD(0), 1 - k2 * k2, k2)
    else:
        k1, k2, c1, c2, v0, v1, v2 = p
        f0, g1, g2 = (-k1, -c1 * k2, c1 * c2), (c1, -k1 * k2, k1 * c2), (LD(0), c2, k2)
    # each row: coefficients of (s1, s2, x); next s1 = f0, next s2 = g1
    det = (zz - f0[0]) * (zz - g1[1]) - f0[1] * g1[0]
    s1 = (f0[2] * (zz - g1[1]) + f0[1] * g1[2]) / det
    s2 = (g1[2] * (zz - f0[0]) + g1[0] * f0[2]) / det
    y = [v0 * f0[i] + v1 * g1[i] + v2 * g2[i] for i in range(3)]
    return abs(y[0] * s1 + y[1] * s2 + y[2])


if __name__ == "__main__":
    rng = np.random.default_rng(7); n_s = 100_000
    cases = [("peak 30 Hz Q2 +6 dB", "peak", 30.0, 2.0, 6.0), ("peak 10 Hz Q4 +6 dB", "peak", 10.0, 4.0, 6.0),
             ("HPF 20 Hz Q0.7071", "hpf", 20.0, 0.7071, 0.0), ("peak 1 kHz Q2 +6 dB", "peak", 1000.0, 2.0, 6.0)]
    kinds = ("CPL", "CPL1", "LAT", "NLAT", "DF1e")
    b, a = rbj_peak(1000.0, 44100.0, 2.0, 6.0); imp = np.zeros(2048); imp[0] = 1
    from scipy.signal import lfilter
    ref = lfilter(b, a, imp); C = coefs(b, a)
    for k in kinds:
        print(f"check {k}: impulse response vs direct form, max |diff| {np.max(np.abs(run(k, imp, scaled(k, C[k]), np.float64) - ref)):.1e}")
    print("RMS round-off error (dBFS) and, in brackets, the realised gain error at f0 from float32 coefficients (dB)", flush=True)
    for fs in (44100.0, 705600.0):
        t = np.arange(n_s); x64 = 0.1 * rng.standard_normal(n_s) + 0.5 * np.sin(2 * np.pi * 997 / fs * t)
        for name, kd, f0, q, g in cases:
            b, a = rbj_peak(f0, fs, q, g) if kd == "peak" else rbj_hpf(f0, fs, q)
            C = coefs(b, a); row = [f"fs={fs/1000:.1f}k {name}:"]
            th = LD(2) * LD(np.pi) * LD(f0) / LD(fs); zz = np.cos(th) + 1j * np.sin(th)
            H0 = gain("DF1e", C["DF1e"], zz)
            for T, tn in ((np.float32, "f32"), (np.float64, "f64")):
                for k in kinds:
                    p = [T(v) for v in scaled(k, C[k])]
                    y = run(k, x64.astype(T), p, T); yr = run(k, x64.astype(T).astype(LD), p, LD)
                    e = (y.astype(LD) - yr).astype(np.float64)[1000:]
                    row.append(f"{tn}-{k} {db(np.sqrt(np.mean(e * e))):.1f}")
                    if T is np.float32:
                        row[-1] += f" [{float(20 * np.log10(gain(k, p, zz) / H0)):+.3f}]"
            print(" ".join(row), flush=True)
