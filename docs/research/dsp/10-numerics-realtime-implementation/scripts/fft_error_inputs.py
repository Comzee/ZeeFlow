# SPDX-License-Identifier: MIT
"""fft_error_inputs.py: does the FFT-convolution error law hold for inputs other than white noise and one tone, for a
second FFT library, and how white is the error? Extends fft_conv_error.py (same exact reference, a three-prime NTT).

One overlap-save block, x16 interpolator, N = K/4 Kaiser(20) sinc taps on a 2^-30 grid, 24-bit input at 44.1k zero-stuffed
by 16. Inputs: white, pink (1/f power), DC, 50 Hz full-scale square, sparse clicks, a -90 dBFS noise with one full-scale
click, sign-matched worst case (every input sample is +-full scale with the sign of the tap it meets at one output).
Libraries: pocketfft (scipy) and FFTW 3.3.10 (ctypes, FFTW_ESTIMATE).
Columns: rms and max error in dB re amplitude 1; the same rms restricted to 0-20 kHz at 705.6k; C = rms/(u rms_block(y) sqrt(log2 K));
max error relative to the proven max-norm bound (percival_bound.py).
Run: python3 fft_error_inputs.py [lgK ...] > fft_error_inputs.out
"""
import ctypes
import os
import sys

import numpy as np
import scipy.fft as sfft

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from fft_conv_error import exact_circular_conv, kaiser_sinc  # noqa: E402

L, U = 16, 2.0**-53
FW = ctypes.CDLL("libfftw3.so.3")
FW.fftw_plan_dft_r2c_1d.restype = FW.fftw_plan_dft_c2r_1d.restype = ctypes.c_void_p
VP = ctypes.c_void_p


def fftw_conv(x, h):
    K = x.size
    EST = 1 << 6

    def r2c(a):
        a = a.copy(); out = np.empty(K // 2 + 1, dtype=np.complex128)
        p = FW.fftw_plan_dft_r2c_1d(K, VP(a.ctypes.data), VP(out.ctypes.data), EST)
        FW.fftw_execute(VP(p)); FW.fftw_destroy_plan(VP(p)); return out
    Y = r2c(x) * r2c(h)
    y = np.empty(K)
    p = FW.fftw_plan_dft_c2r_1d(K, VP(Y.ctypes.data), VP(y.ctypes.data), EST)
    FW.fftw_execute(VP(p)); FW.fftw_destroy_plan(VP(p))
    return y / K


def signals(n, h, K, rng):
    full = 2**23 - 1
    t = np.arange(n)
    yield "white", rng.integers(-full, full + 1, n)
    W = np.fft.rfft(rng.standard_normal(n)); f = np.arange(W.size); f[0] = 1
    p = np.fft.irfft(W / np.sqrt(f), n)
    yield "pink", np.round(p / np.abs(p).max() * full).astype(np.int64)
    yield "DC", np.full(n, full, dtype=np.int64)
    yield "square 50 Hz", np.where(np.sin(2 * np.pi * 50 / 44100 * (t + 0.5)) >= 0, full, -full).astype(np.int64)
    s = np.zeros(n, dtype=np.int64); s[:: max(1, n // 7)] = full
    yield "7 clicks", s
    q = np.round(rng.standard_normal(n) * full * 10 ** (-90 / 20)).astype(np.int64); q[n // 2] = full
    yield "-90 dB + click", q
    k0 = K - 1 - ((K - 1) % L) - 8  # output index inside the valid region, half-sample phase
    idx = k0 - L * t
    ok = (idx >= 0) & (idx < h.size)
    m = np.full(n, full, dtype=np.int64); m[ok] = np.where(h[idx[ok]] >= 0, full, -full)
    yield "sign-matched", m


def main():
    rng = np.random.default_rng(3)
    print("# fft_error_inputs.py: binary64 overlap-save error against the exact convolution, by input and library")
    print("# %-16s %-9s %8s %8s %9s %7s %12s" % ("input", "library", "rms", "max", "in-band", "C", "max/bound"))
    for lg in [int(a) for a in sys.argv[1:]] or [16, 18]:
        K = 1 << lg; N = K // 4
        hi = np.round(kaiser_sinc(N, L) * 2.0**30).astype(np.int64)
        h = hi / 2.0**30
        n = K // L
        br = 3 * lg + np.sqrt(5) * (3 * lg + 1) + 3 * lg / np.sqrt(2)
        print("\n## K = 2^%d, N = %d taps, bracket %.0f u" % (lg, N, br))
        for name, xs in signals(n, h, K, rng):
            xi = np.zeros(K, dtype=np.int64); xi[::L] = xs
            x = xi / 2.0**23
            sel = np.arange(N - 1, K)
            yex = exact_circular_conv(xi, hi, K, sel)
            yh = np.array([float(v) for v in yex])
            yl = np.array([float(int(v) - int(f)) for v, f in zip(yex, yh)]) / 2.0**53
            yh /= 2.0**53
            bound = np.sqrt(np.sum(x * x)) * np.sqrt(np.sum(h * h)) * br * U
            hp = np.zeros(K); hp[:N] = h
            Hs = sfft.rfft(hp)
            for lib, y in (("pocketfft", sfft.irfft(sfft.rfft(x) * Hs, K)), ("FFTW", fftw_conv(x, hp))):
                yr = np.sqrt(np.mean(y**2))              # rms of the whole block (circular part included)
                e = (y[sel] - yh) - yl
                w = np.hanning(e.size)
                E = np.abs(np.fft.rfft(e * w)) ** 2
                fr = np.arange(E.size) / e.size * 705600.0
                ib = 2 * np.sum(E[(fr > 20) & (fr <= 20000)]) / (np.sum(w * w) * e.size)
                rms = np.sqrt(np.mean(e**2)); mx = np.abs(e).max()
                print("  %-16s %-9s %8.1f %8.1f %9.1f %7.2f %9.1f dB" % (name, lib, 20 * np.log10(rms), 20 * np.log10(mx),
                      10 * np.log10(ib), rms / (U * yr * np.sqrt(lg)), 20 * np.log10(mx / bound)))
            sys.stdout.flush()


if __name__ == "__main__":
    main()
