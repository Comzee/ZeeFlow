#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""exam_checks.py: two follow-ups on real libraries.
 1 libsoxr on 44100 -> 47999: gain at 15..20 kHz with the default roll-off and with SOXR_ROLLOFF_NONE
 2 libDSP 5.0.2 clFilter: block error after removing a constant gain difference between its output and its own coefficients
Run: python3 exam_checks.py > exam_checks.out"""
import numpy as np, tempfile, measure_src as M, measure_real as R
n = np.arange(1 << 16)
for nm, fl in (("default (small, <= 0.01 dB)", 0), ("SOXR_ROLLOFF_NONE", 2)):
    print(f"soxr VHQ 44100->47999, {nm}: " + "  ".join(f"{f/1e3:.0f}k {R.resid(M.run_soxr(.5*np.sin(2*np.pi*f/44100*n), 44100, 47999, 6, fl), 47999, f, 8192)[1]:+.6f} dB" for f in (15000., 18000., 19000., 20000.)))
rng = np.random.default_rng(1); x = rng.standard_normal(1 << 17)
for L, size in ((2, 0), (16, 0), (2, 1024), (16, 8192)):
    with tempfile.TemporaryDirectory() as d:
        y = R.drv(x, "libdsp_run", L, size, "filt", d + "/H"); H = np.fromfile(d + "/H", "<f8")
    N = size or (1024 if L == 2 else 8192); H = H[: N + 2: 2] + 1j * H[1: N + 2: 2]; h = np.roll(np.fft.irfft(H, N), N // 2)
    k = 1 << 19; ref = np.fft.irfft(np.fft.rfft(x, k) * np.fft.rfft(h, k), k); a = y[4 * N: 4 * N + 65536]
    lag = max((np.dot(a, ref[4 * N + g: 4 * N + g + 65536]), g) for g in range(-N, N + 1))[1]; r = ref[4 * N + lag: 4 * N + lag + 65536]
    g = np.dot(a, r) / np.dot(r, r); e = lambda q: 10 * np.log10(np.mean(q ** 2) / np.mean(r ** 2))
    print(f"libDSP L={L} N={N} {'auto Kaiser' if not size else 'Chebyshev'}: raw {e(a-r):.1f} dB, gain ratio {20*np.log10(g):+.6f} dB, after removing it {e(a-g*r):.1f} dB (lag {lag}); block-to-block share: {e((a-g*r)):.1f}")
