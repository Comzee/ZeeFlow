#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Which second-order structures are safe at 705.6/768 kHz: a sweep over the whole useful EQ range, to test the
recommendation of iir-eq-design-and-numerics.md (which rested on four filters), and the theory behind the failures.
 1. coefficient rounding to float32 (nearest), response evaluated in 80-bit: realised gain of a +6 dB, Q 2 bell for f0 around
    30 Hz (is +2.2 dB typical or a lottery?), and the f0 below which the error passes 0.1 and 1 dB, against the law
       f_min = (fs / 2 pi) sqrt(u Q sqrt(G) / eps),  u = 2^-24 or 2^-53
 2. round-off noise of DF1, DF2T, SVF (as published; with v2's small terms summed first, "grp"; with the states updated by
    increments, "inc"; and Simper's 2011 low-noise version, "2011"), coupled and delta DF2T in float32 and float64, total and in 20 Hz-20 kHz, worst case
    over 10 Hz-15 kHz, Q 0.5-8, +-12 dB bells, plus shelves and high-passes; input: bass tone at f0 (-9 dBFS) +
    997 Hz tone (-12) + white noise (-30 dBFS rms), 2^20 samples; reference: same rounded coefficients in 80-bit arithmetic
 3. scaling of direct-form noise with rate: theory, power gain 1/(4 zeta w0^3), i.e. 9 dB per doubling of fs / f0
Usage: exam_biquad_sweep.py"""
import ctypes, os, subprocess, sys, tempfile
import numpy as np
HERE = os.path.dirname(os.path.abspath(__file__)); LD = np.longdouble
KIND = {"DF1": 0, "DF2T": 1, "SVF": 2, "SVF-grp": 5, "SVF-inc": 6, "SVF-2011": 7, "coupled": 3, "delta": 4}
db = lambda v: 20 * np.log10(np.maximum(np.asarray(v, dtype=float), 1e-300))


def analog(kind, f0, Q, g):
    """(B, A) of the normalised prototype in s/w0, highest power first, 80-bit."""
    A = LD(10) ** (LD(g) / 40); Q = LD(Q)
    if kind == "bell":
        return [LD(1), A / Q, LD(1)], [LD(1), 1 / (A * Q), LD(1)]
    if kind == "loshelf":
        return [A * 1, A * np.sqrt(A) / Q, A * A], [A, np.sqrt(A) / Q, LD(1)]
    return [LD(1), LD(0), LD(0)], [LD(1), 1 / Q, LD(1)]  # high-pass


def coefs(kind, f0, Q, g, fs):
    """Exact (80-bit) coefficients of every structure for the bilinear, prewarped section."""
    B, A = analog(kind, f0, Q, g); K = np.tan(LD(np.pi) * LD(f0) / LD(fs))  # s = (1 - z)/(1 + z) / K
    q = lambda p: (p[0] + p[1] * K + p[2] * K * K, 2 * (p[2] * K * K - p[0]), p[0] - p[1] * K + p[2] * K * K)
    b, a = q(B), q(A); n = a[0]; b = [v / n for v in b]; a1, a2 = a[1] / n, a[2] / n
    # SVF for any prototype: s-domain denominator scaled to s^2 + k s + 1 at its own w
    w = np.sqrt(A[2] / A[0]); k = A[1] / A[0] / w; gg = K * w
    m0 = B[0] / A[0]; m1 = B[1] / A[0] / w - m0 * k; m2 = B[2] / A[0] / (w * w) - m0
    c1 = 1 / (1 + gg * (gg + k)); c2 = gg * c1; c3 = gg * c2
    r1, r2 = b[1] - b[0] * a1, b[2] - b[0] * a2; disc = a2 - a1 * a1 / 4
    out = {"DF1": (b[0], b[1], b[2], a1, a2), "SVF": (c1, c2, c3, m0, m1, m2),
           # sums formed analytically, not by subtracting rounded numbers
           "delta": (b[0], (4 * B[0] + 2 * B[1] * K - 2 * B[0] + 2 * B[2] * K * K - 2 * B[0]) / n + 0 * K,
                     4 * B[2] * K * K / n, (2 * A[1] * K + 4 * A[2] * K * K) / n, 4 * A[2] * K * K / n)}
    out["delta"] = (b[0], (2 * B[1] * K + 4 * B[2] * K * K) / n, 4 * B[2] * K * K / n, out["delta"][3], out["delta"][4])
    out["DF2T"] = out["DF1"]; out["SVF-grp"] = out["SVF"]
    out["SVF-2011"] = (c2, 2 * (gg + k) * c2, c3, 2 * c2, m0, m1, m2)
    out["SVF-inc"] = (gg * (gg + k) * c1, c2, c3, m0, m1, m2)
    if disc > 0:
        u, v = -a1 / 2, np.sqrt(disc); out["coupled"] = (u, v, b[0], r1, (r2 + r1 * u) / v)
    return out


def resp(st, c, f, fs):
    """Response from (rounded) coefficients, 80-bit state equations written around z = 1 (d = z - 1)."""
    c = [LD(v) for v in c]; w = 2 * LD(np.pi) * f.astype(LD) / LD(fs)
    d = -2 * np.sin(w / 2) ** 2 + 1j * np.sin(w)
    if st in ("DF1", "DF2T"):
        b0, b1, b2, a1, a2 = c
        num = b0 * d * d + (2 * b0 + b1) * d + (b0 + b1 + b2); den = d * d + (2 + a1) * d + (1 + a1 + a2); return num / den
    if st == "delta":
        return (c[0] * d * d + c[1] * d + c[2]) / (d * d + c[3] * d + c[4])
    if st == "SVF-2011":  # (d + g2) v1 + 2 g1 v2 = g1 (z + 1) x ; -g4 v1 + (d + 2 g3) v2 = g3 (z + 1) x, taken at the same instant
        g1, g2, g3, g4, m0, m1, m2 = c; det = (d + g2) * (d + 2 * g3) + 2 * g1 * g4; q = d + 2
        return m0 + (m1 * (g1 * q * (d + 2 * g3) - 2 * g1 * g3 * q) + m2 * ((d + g2) * g3 * q + g4 * g1 * q)) / det
    if st.startswith("SVF"):
        a1, a2, a3, m0, m1, m2 = c; e1 = a1 if st == "SVF-inc" else 1 - a1; a1 = 1 - e1
        A = (-2 * e1, -2 * a2, 2 * a2, -2 * a3); B = (2 * a2, 2 * a3)
        C = (m1 * a1 + m2 * a2, -m1 * a2 + m2 * (1 - a3)); D = m0 + m1 * a2 + m2 * a3
    else:
        u, v, D, c1, c2 = c; A = (u - 1, -v, v, u - 1); B = (LD(1), LD(0)); C = (c1, c2)
    det = (d - A[0]) * (d - A[3]) - A[1] * A[2]
    s1 = (B[0] * (d - A[3]) + A[1] * B[1]) / det; s2 = (B[1] * (d - A[0]) + A[2] * B[0]) / det
    return C[0] * s1 + C[1] * s2 + D


if __name__ == "__main__":
    so = os.path.join(tempfile.mkdtemp(), "k.so")
    subprocess.run(["gcc", "-O2", "-ffp-contract=off", "-fPIC", "-shared", "-o", so, os.path.join(HERE, "exam_biquad_kernels.c")], check=True)
    lib = ctypes.CDLL(so); T = {"f": np.float32, "d": np.float64, "l": np.longdouble}

    def run(st, s, x, c):
        t = T[s]; x = x.astype(t); y = np.empty(len(x), t); c = np.array(c, dtype=t)
        getattr(lib, "run_" + s)(KIND[st], ctypes.c_long(len(x)), x.ctypes.data_as(ctypes.c_void_p), y.ctypes.data_as(ctypes.c_void_p),
                                 c.ctypes.data_as(ctypes.c_void_p))
        return y
    # self-check of every structure against the analogue prototype through the exact bilinear map
    F = np.geomspace(5, 20000, 1500)
    print("0. exact coefficients, largest response difference between the structures and DF1 (dB):")
    for kind, f0, Q, g in (("bell", 30, 2, 6), ("loshelf", 105, 0.707, 6), ("hpf", 20, 0.7071, 0)):
        c = coefs(kind, f0, Q, g, 705600.); r = db(np.abs(resp("DF1", c["DF1"], F, 705600.)))
        print(f"  {kind:8s} " + "  ".join(f"{s} {np.max(np.abs(db(np.abs(resp(s, c[s], F, 705600.))) - r)):.1e}" for s in ("SVF", "SVF-inc", "SVF-2011", "coupled", "delta") if s in c))
    print("1. float32 rounding of the coefficients, bell +6 dB Q 2 at 705.6k: realised gain at f0 (dB), direct form")
    for lo, hi in ((25, 35), (55, 65), (110, 130), (240, 260), (490, 510)):
        f0 = np.linspace(lo, hi, 201); g = []; un = 0
        for f in f0:
            c = [np.float32(v) for v in coefs("bell", f, 2, 6, 705600.)["DF1"]]
            un += not (abs(LD(c[4])) < 1 and abs(LD(c[3])) < 1 + LD(c[4])); g.append(float(db(np.abs(resp("DF1", c, np.array([f]), 705600.)))[0]))
        g = np.array(g); print(f"  f0 {lo}-{hi} Hz (201 values): min {g.min():+.2f}, median {np.median(g):+.2f}, max {g.max():+.2f}; not strictly stable: {un}")
    c = coefs("bell", 30, 2, 6, 705600.)["DF1"]
    print("  30 Hz exactly: DF " + f"{float(db(np.abs(resp('DF1', [np.float32(v) for v in c], np.array([30.]), 705600.)))[0]):+.4f} dB; "
          "only a1, a2 rounded " + f"{float(db(np.abs(resp('DF1', [*c[:3], np.float32(c[3]), np.float32(c[4])], np.array([30.]), 705600.)))[0]):+.3f} dB")
    print("  lowest f0 (Hz) from which the worst response error over 5 Hz-20 kHz stays under 0.1 dB and 1 dB, and the law:")
    for fs in (44100., 192000., 705600., 768000.):
        fg = np.geomspace(5, 3000, 160); row = []
        for st in ("DF1", "SVF", "SVF-inc", "SVF-2011", "coupled", "delta"):
            e = []
            for f in fg:
                cc = coefs("bell", f, 2, 6, fs)[st]; ff = np.concatenate([np.geomspace(max(5, f / 4), min(20000, 4 * f), 60), [f]])
                e.append(np.max(np.abs(db(np.abs(resp(st, [np.float32(v) for v in cc], ff, fs))) - db(np.abs(resp(st, cc, ff, fs))))))
            e = np.array(e); lim = [fg[np.flatnonzero(e > t)[-1] + 1] if np.any(e > t) else 0 for t in (0.1, 1.0)]
            row.append(f"{st} {lim[0]:.0f}/{lim[1]:.0f} (max {e.max():.3g} dB)")
        law = [fs / 2 / np.pi * np.sqrt(2.0 ** -24 * 2 * 10 ** (6 / 40) / (10 ** (t / 20) - 1)) for t in (0.1, 1.0)]
        print(f"   fs {fs/1000:.1f}k: " + "  ".join(row) + f" | law {law[0]:.0f}/{law[1]:.0f}", flush=True)
    print("2. round-off noise, worst case of the sweep (dBFS rms, 1.0 = full scale): total / in 20 Hz-20 kHz [where]")
    n = 1 << 20; rng = np.random.default_rng(3); noise = 10 ** (-30 / 20) * rng.standard_normal(n); skip = 1 << 17
    win = np.hanning(n - skip); nw = np.mean(win ** 2)
    cases = [("bell", f, Q, g) for f in (10, 20, 40, 100, 300, 1000, 4000, 15000) for Q in (0.5, 2, 8) for g in (-12, 12)]
    cases += [("loshelf", f, 0.707, g) for f in (30, 105, 300) for g in (-12, 12)] + [("hpf", f, 0.7071, 0) for f in (2, 5, 20, 80)]
    for fs in (705600., 768000.):
        ff = np.fft.rfftfreq(n - skip, 1 / fs); band = (ff >= 20) & (ff <= 20000)
        res = {(s, st): [] for s in "fd" for st in KIND}
        for kind, f0, Q, g in cases:
            t = np.arange(n) / fs
            x = 10 ** (-9 / 20) * np.sin(2 * np.pi * f0 * t) + 10 ** (-12 / 20) * np.sin(2 * np.pi * 997 * t) + noise
            if g > 0:
                x = x * 10 ** (-g / 20)  # pre-attenuated by the boost, as the docs recommend
            C = coefs(kind, f0, Q, g, fs)
            for s in "fd":
                xs = x.astype(T[s])
                for st in KIND:
                    if st not in C:
                        continue
                    cr = np.array(C[st], dtype=T[s]); e = (run(st, s, xs, cr).astype(LD) - run(st, "l", xs, cr.astype(LD)))[skip:].astype(float)
                    tot = np.sqrt(np.mean(e ** 2)); E = np.abs(np.fft.rfft(e * win)) ** 2
                    ib = np.sqrt(2 * np.sum(E[band]) / (len(e) ** 2 * nw))
                    res[(s, st)].append((db(tot), db(ib), kind, f0, Q, g))
        for s in "fd":
            for st in KIND:
                r = res[(s, st)]; a = max(r, key=lambda v: v[0]); b = max(r, key=lambda v: v[1])
                med = np.median([v[1] for v in r])
                print(f"  fs {fs/1000:.1f}k {'float32' if s=='f' else 'float64'} {st:8s}: {a[0]:7.1f} [{a[2]} {a[3]} Hz Q{a[4]} {a[5]:+d}] / "
                      f"{b[1]:7.1f} [{b[2]} {b[3]} Hz Q{b[4]} {b[5]:+d}]; in-band median {med:.1f}", flush=True)
    print("3. direct-form noise against rate, bell 30 Hz Q2 +6 dB, float64 DF1, total (dBFS); theory: +9.0 dB per octave of rate")
    prev = None
    for k in range(5):
        fs = 44100. * 2 ** k; nn = 1 << 20; t = np.arange(nn) / fs
        x = .25 * np.sin(2 * np.pi * 997 * t) + 0.03 * rng.standard_normal(nn); c = np.array(coefs("bell", 30, 2, 6, fs)["DF1"], dtype=float)
        e = (run("DF1", "d", x, c).astype(LD) - run("DF1", "l", x, c.astype(LD)))[nn // 4:].astype(float); v = float(db(np.sqrt(np.mean(e ** 2))))
        z = 1 / (2 * 2 * 10 ** (6 / 40)); w0 = 2 * np.pi * 30 / fs
        print(f"  {fs/1000:.1f}k: {v:.1f}" + (f" ({v-prev:+.1f})" if prev else "") + f"; noise power gain 1/(4 zeta w0^3) = {10*np.log10(1/(4*z*w0**3)):.1f} dB"); prev = v
