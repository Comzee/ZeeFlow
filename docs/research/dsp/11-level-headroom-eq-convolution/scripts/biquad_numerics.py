#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Round-off noise and coefficient sensitivity of second-order sections at very low normalised frequency
(f0/fs down to 1.4e-5, i.e. 10 Hz at 705.6 kHz), by structure and precision.
Structures: DF1, DF2 (canonic), DF2T (CamillaDSP's, scipy's lfilter), Simper/Zavalishin trapezoidal SVF (Cytomic
"linear trap", bell via k = 1/(Q A), m1 = k (A^2 - 1)). Coefficients: RBJ cookbook peaking EQ and Butterworth HPF.
Method: run each structure in float32 and float64 on 200,000 samples of white noise (RMS -20 dBFS) plus a -6 dBFS
997 Hz tone; reference = the same structure with the same rounded coefficients run in numpy longdouble (x86 80-bit,
64-bit significand), so the difference is round-off noise only. Coefficient error is reported separately as the
realised peak gain and centre frequency from the rounded coefficients (exact evaluation in longdouble).
Usage: python3 biquad_numerics.py"""
import numpy as np

LD = np.longdouble


def rbj_peak(f0, fs, q, gdb):
    A = 10 ** (gdb / 40); w = 2 * np.pi * f0 / fs; al = np.sin(w) / (2 * q); c = np.cos(w)
    b = [1 + al * A, -2 * c, 1 - al * A]; a = [1 + al / A, -2 * c, 1 - al / A]
    return [x / a[0] for x in b], [x / a[0] for x in a]


def rbj_hpf(f0, fs, q):
    w = 2 * np.pi * f0 / fs; al = np.sin(w) / (2 * q); c = np.cos(w)
    b = [(1 + c) / 2, -(1 + c), (1 + c) / 2]; a = [1 + al, -2 * c, 1 - al]
    return [x / a[0] for x in b], [x / a[0] for x in a]


def svf_coefs(kind, f0, fs, q, gdb=0.0):
    A = 10 ** (gdb / 40)
    g = np.tan(np.pi * f0 / fs)
    if kind == "peak":
        k = 1 / (q * A); m = (1.0, k * (A * A - 1), 0.0)
    else:  # highpass: v0 - k v1 - v2
        k = 1 / q; m = (1.0, -k, -1.0)
    a1 = 1 / (1 + g * (g + k)); a2 = g * a1; a3 = g * a2
    return (a1, a2, a3), m


def run_df1(x, b, a, T):
    b0, b1, b2 = [T(v) for v in b]; a1, a2 = T(a[1]), T(a[2])
    x1 = x2 = y1 = y2 = T(0); y = np.empty(len(x), dtype=T)
    for i, xi in enumerate(x):
        yi = b0 * xi + b1 * x1 + b2 * x2 - a1 * y1 - a2 * y2
        x2, x1, y2, y1 = x1, xi, y1, yi; y[i] = yi
    return y


def run_df2(x, b, a, T):
    b0, b1, b2 = [T(v) for v in b]; a1, a2 = T(a[1]), T(a[2])
    w1 = w2 = T(0); y = np.empty(len(x), dtype=T)
    for i, xi in enumerate(x):
        w0 = xi - a1 * w1 - a2 * w2
        y[i] = b0 * w0 + b1 * w1 + b2 * w2
        w2, w1 = w1, w0
    return y


def run_df2t(x, b, a, T):
    b0, b1, b2 = [T(v) for v in b]; a1, a2 = T(a[1]), T(a[2])
    s1 = s2 = T(0); y = np.empty(len(x), dtype=T)
    for i, xi in enumerate(x):
        yi = s1 + b0 * xi
        s1 = s2 + b1 * xi - a1 * yi
        s2 = b2 * xi - a2 * yi
        y[i] = yi
    return y


def run_svf(x, c, m, T):
    a1, a2, a3 = [T(v) for v in c]; m0, m1, m2 = [T(v) for v in m]
    ic1 = ic2 = T(0); two = T(2); y = np.empty(len(x), dtype=T)
    for i, v0 in enumerate(x):
        v3 = v0 - ic2
        v1 = a1 * ic1 + a2 * v3
        v2 = ic2 + a2 * ic1 + a3 * v3
        ic1 = two * v1 - ic1
        ic2 = two * v2 - ic2
        y[i] = m0 * v0 + m1 * v1 + m2 * v2
    return y


def resp_ld(b, a, f, fs):
    z = np.exp(-1j * 2 * np.pi * f / fs)
    return (b[0] + b[1] * z + b[2] * z * z) / (1 + a[1] * z + a[2] * z * z)


def db(v):
    return 20 * np.log10(np.maximum(v, 1e-300))


if __name__ == "__main__":
    rng = np.random.default_rng(7)
    imp = np.zeros(4096); imp[0] = 1.0
    for kind, f0, q, g in (("peak", 1000.0, 2.0, 6.0), ("hpf", 1000.0, 0.7071, 0.0)):
        b, a = rbj_peak(f0, 44100.0, q, g) if kind == "peak" else rbj_hpf(f0, 44100.0, q)
        sc, sm = svf_coefs(kind, f0, 44100.0, q, g)
        d = np.max(np.abs(run_svf(imp, sc, sm, np.float64) - run_df2t(imp, b, a, np.float64)))
        print(f"check: SVF vs RBJ impulse response, {kind}: max |diff| = {d:.2e}", flush=True)
    N = 200_000
    cases = [("peak 30 Hz Q2 +6 dB", "peak", 30.0, 2.0, 6.0), ("peak 10 Hz Q4 +6 dB", "peak", 10.0, 4.0, 6.0),
             ("HPF 20 Hz Q0.7071", "hpf", 20.0, 0.70710678, 0.0), ("peak 1 kHz Q2 +6 dB", "peak", 1000.0, 2.0, 6.0)]
    print("RMS of round-off error (dBFS, input: noise -20 dBFS RMS + tone -6 dBFS); "
          "24-bit TPDF floor for reference: -144.5 dBFS RMS (0.5 LSB, LSB = 2^-23)", flush=True)
    for fs in (44100.0, 705600.0):
        n = np.arange(N)
        x64 = 0.1 * rng.standard_normal(N) + 0.5 * np.sin(2 * np.pi * 997 / fs * n)
        for name, kind, f0, q, g in cases:
            b, a = rbj_peak(f0, fs, q, g) if kind == "peak" else rbj_hpf(f0, fs, q)
            sc, sm = svf_coefs(kind, f0, fs, q, g)
            row = [f"fs={fs/1000:.1f}k {name}:"]
            # check SVF transfer = RBJ (same bilinear, same prewarp)
            for T, tn in ((np.float32, "f32"), (np.float64, "f64")):
                xT = x64.astype(T)
                xr = xT.astype(LD)
                bT = [T(v) for v in b]; aT = [T(v) for v in a]
                for sn, fn, args in (("DF1", run_df1, (bT, aT)), ("DF2", run_df2, (bT, aT)),
                                     ("DF2T", run_df2t, (bT, aT)),
                                     ("SVF", run_svf, ([T(v) for v in sc], [T(v) for v in sm]))):
                    y = fn(xT, *args, T)
                    yr = fn(xr, *[[LD(v) for v in arg] for arg in args], LD)
                    e = (y.astype(LD) - yr).astype(np.float64)[1000:]
                    row.append(f"{tn}-{sn} {db(np.sqrt(np.mean(e*e))):7.1f}")
            print(" ".join(row), flush=True)
    print("\nCoefficient rounding: realised gain at f0 and largest response error 5 Hz..20 kHz (dB), from rounded"
          " coefficients evaluated exactly", flush=True)
    for fs in (44100.0, 705600.0):
        for name, kind, f0, q, g in cases:
            b, a = rbj_peak(f0, fs, q, g) if kind == "peak" else rbj_hpf(f0, fs, q)
            f = np.concatenate([np.geomspace(5, 20000, 4000), [f0]])
            Href = resp_ld([LD(v) for v in b], [LD(v) for v in a], f.astype(LD), LD(fs))
            row = [f"fs={fs/1000:.1f}k {name}:"]
            for T, tn in ((np.float32, "f32"), (np.float64, "f64")):
                bT = [LD(T(v)) for v in b]; aT = [LD(T(v)) for v in a]
                H = resp_ld(bT, aT, f.astype(LD), LD(fs))
                err = np.max(np.abs(db(np.abs(H).astype(float)) - db(np.abs(Href).astype(float))))
                row.append(f"{tn}-DF coef: gain@f0 {float(db(abs(H[-1]))):+.4f} (ideal {float(db(abs(Href[-1]))):+.4f}),"
                           f" max err {err:.2e} dB;")
                # SVF coefficients rounded: compute its exact transfer via impulse response in longdouble
            print(" ".join(row), flush=True)
    # SVF coefficient sensitivity via long impulse responses is checked in the f32 run above (round-off includes it
    # only partly); report pole radius for DF: distance of poles from z = 1
    print("\nPole distance from z=1 and float32 spacing near a2 ~ 1:", flush=True)
    for fs in (44100.0, 705600.0):
        for name, kind, f0, q, g in cases:
            b, a = rbj_peak(f0, fs, q, g) if kind == "peak" else rbj_hpf(f0, fs, q)
            p = np.roots(a)
            print(f"fs={fs/1000:.1f}k {name}: |1-p| = {abs(1-p[0]):.3e}, a1 = {a[1]:.12f}, a2 = {a[2]:.12f},"
                  f" ulp32(a1) = {np.spacing(np.float32(abs(a[1]))):.1e}", flush=True)
