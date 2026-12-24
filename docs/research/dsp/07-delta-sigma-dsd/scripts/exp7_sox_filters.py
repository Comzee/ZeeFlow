# SPDX-License-Identifier: MIT
"""exp7_sox_filters.py - the noise-shaping filters of the open-source SoX DSD fork (mansr/sox, src/sdm.c),
turned into NTFs and measured with our simulator (computed here).

Usage: python3 exp7_sox_filters.py /path/to/sox-mansr-sdm.c
The coefficient tables are parsed from the source file (not copied into this tree).

SoX's loop (sdm_filter_calc): integrator chain with resonator feedback g and feed-forward weights a,
  d0 = s0 - g0*s1 + x - y_prev;  d_i = s_i + s_{i-1} - g_i*s_{i+1};  d_last = s_last + s_{last-1}
  v  = x + sum_i a_i d_i ;  y = sign(v)
With s' = A s + b (x - y_prev), the error-to-output transfer is NTF(z) = 1 / (1 + a^T (zI - A)^-1 b)
(derivation in software-modulators-and-measurements.md). STF = 1 + ... is not needed for the noise.
Input scaling in SoX: x = sample * 0.5 / full scale, so full-scale PCM = 50 % modulation = 0 dB SACD.
"""
import re
import sys
import numpy as np
from scipy import signal
from sdmlib import *

src = open(sys.argv[1]).read()
body = src[src.index("sdm_filters[] = {"):src.index("static const sdm_filter_t *sdm_find_filter")]
entries = re.findall(r"\{\s*\{([^}]*)\},\s*\{([^}]*)\},\s*(\d+),\s*(\d+)\s*\*\s*44100,\s*\"([^\"]+)\"", body)
B = 20000.0


def ntf_of(a, g, order):
    A = np.zeros((order, order))
    for i in range(order):
        A[i, i] = 1.0
        if i > 0:
            A[i, i - 1] = 1.0
        if i < order - 1:
            A[i, i + 1] = -g[i]
    b = np.zeros(order); b[0] = 1.0
    # L(z) = a^T (zI-A)^-1 b ; NTF = 1/(1+L) = den/(den+num)
    num, den = signal.ss2tf(A, b[:, None], a[None, :], np.zeros((1, 1)))
    num = np.trim_zeros(num[0], "f")
    num = np.concatenate([np.zeros(len(den) - len(num)), num])
    return np.roots(den), np.roots(den + num)      # zeros, poles of the NTF


for a_s, g_s, order, mult, name in entries:
    order = int(order); fs = int(mult) * 44100
    a = np.array([float(x) for x in a_s.replace("{", " ").replace("\n", " ").split(",") if x.strip()])[:order]
    g = np.array([float(x) for x in g_s.replace("\n", " ").split(",") if x.strip()] + [0.0] * 8)[:order]
    z, p = ntf_of(a, g, order)
    if np.max(np.abs(p)) >= 1:
        print(f"{name} @{mult}x: NTF unstable poles"); continue
    H = hinf(z, p, fs)
    zf = sorted(set(float(v) for v in np.round(np.abs(np.angle(z)) * fs / (2 * np.pi) / 1e3, 1)))
    sos = to_sos(z, p)
    N = max(1 << 20, 1 << int(np.ceil(np.log2(64 * fs / 1000.0))))
    out = []
    for A in (0.5, 0.25):
        u, f0 = sine(N, fs, 1000.0, A)
        y, bad, st = run_sdm(sos, u, vlim=100.0)
        if bad < 0:
            m = measure(y, fs, f0)
            f, P = spectrum(y, fs, beta=20.0)
            nb = lambda lo, hi: 10 * np.log10(P[(f >= lo) & (f < hi)].sum() / 0.125)
            out = [A, m["snr"], m["thd_db"], nb(40e3, 100e3), nb(100e3, 200e3)]
            break
    lo, hi = 0.0, 0.95
    for _ in range(8):
        mid = 0.5 * (lo + hi)
        uu, _ = sine(1 << 17, fs, 1000.0, mid)
        _, b2, _ = run_sdm(sos, uu, vlim=100.0)
        lo, hi = (mid, hi) if b2 < 0 else (lo, mid)
    s = (f"SNR(A={out[0]}) {out[1]:.1f} THD {out[2]:.1f} | 40-100k {out[3]:.1f} 100-200k {out[4]:.1f} dB re 0 dB SACD"
         if out else "unstable at 0.25")
    print(f"{name:8s} DSD{mult:<4s} order {order} H_inf {H:.2f} MSA {lo:.2f} | zeros (kHz) {zf} | {s}",
          flush=True)
