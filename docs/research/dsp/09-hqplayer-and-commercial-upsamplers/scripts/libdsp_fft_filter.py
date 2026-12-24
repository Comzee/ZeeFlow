#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-2.0-or-later
# Written after Filter.cc and FFTMultiRate.cc of libDSP 5.1.0, Copyright (C) 1998-2005 Jussi Laako.
"""Rebuild libDSP 5.1.0's default FFT interpolation filter (clFFTMultiRate -> clFilter::InitializeLP) and measure it.

usage: python3 libdsp_fft_filter.py
Follows the GPL source (Filter.cc, FFTMultiRate.cc, FFTMultiRate.hh) step by step, in our own code:
  corner c = 1/L (Nyquist = 1); passband = c(1 - dw/2), stopband = c(1 + dw/2), dw = 0.1 (FFTMULTIRATE_DELTAOMEGA)
  ripple ratio A = 144.49 dB (FFTMULTIRATE_RIPPLERATIO, = 20 log10 2^24)
  FFT size N = 2^round(log2((A - 8) / (2.285 * (stop - pass))))   (Kaiser's length formula, dw NOT multiplied by pi)
  Kaiser beta = 0.1102 (A - 8.7);  corner = (pass + stop)/2  (the midpoint rule)
  design: spectrum H[k] = 1 for k < floor((N/2+1) * corner), else 0; h = IFFT(H); h *= Kaiser window rotated by N/2
  (window centred on sample 0, i.e. a zero-phase circular kernel); H = FFT(h).  Filtering is overlap-save with 75 % overlap.
Prints, per factor L: N, beta, the kernel's -3 dB point, passband ripple, attenuation at the input Nyquist and the
worst stopband level, and the part of the kernel that the 75 % overlap-save wraps, each as a fraction of the input Nyquist and at 44.1 kHz input. Measured on a 16x zero-padded grid.
"""
import numpy as np

A = 144.49
DW = 0.1
for L in (2, 4, 8, 16):
    c = 1.0 / L
    p, s = c * (1 - DW / 2), c * (1 + DW / 2)
    N = int(2 ** int(np.log2((A - 8.0) / (2.285 * (s - p))) + 0.5))
    beta = 0.1102 * (A - 8.7)
    corner = 0.5 * (p + s)
    sp = N // 2 + 1
    npass = int(np.floor(sp * corner))
    H = np.zeros(sp)
    H[:npass] = 1.0
    h = np.fft.irfft(H, N)
    w = np.kaiser(N, beta)
    w = np.concatenate((w[N // 2:], w[:N // 2]))  # as Filter.cc: second half first
    h = h * w
    # measure the continuous response of the circular kernel: unwrap to a centred FIR and zero-pad 16x
    hc = np.roll(h, N // 2)
    M = 16 * N
    Hf = np.abs(np.fft.rfft(hc, M))
    f = np.arange(Hf.size) / (M / 2)  # 1 = output Nyquist
    fin = f * L  # in units of the input Nyquist
    dB = 20 * np.log10(np.maximum(Hf / Hf[0], 1e-300))
    m3 = fin[np.argmax(dB < -3.0)]
    pb = dB[fin <= p * L]
    nyq = np.interp(1.0, fin, dB)
    sb = dB[fin >= s * L]
    print("L=%2d N=%5d beta=%.2f corner=%.4f(in-Nyq) -3dB=%.4f (%.0f Hz @44.1k) ripple=%.2e dB "
          "@inNyq=%.1f dB  stopband max=%.1f dB from %.3f (%.0f Hz)"
          % (L, N, beta, corner * L, m3, m3 * 22050, pb.max() - pb.min(), nyq, sb.max(), s * L, s * L * 22050))
    # overlap-save with 75 % overlap keeps output samples [0.375N, 0.625N) of each block; kernel taps with
    # |k| > 0.375N then wrap around the block (time aliasing). Size of the wrapped part, relative to the kernel:
    k = np.arange(N) - N // 2
    tail = np.abs(k) > 0.375 * N
    print("      taps beyond +-0.375N: energy %.1f dB re kernel, largest tap %.1f dB re peak"
          % (10 * np.log10(np.sum(hc[tail] ** 2) / np.sum(hc ** 2)),
             20 * np.log10(np.max(np.abs(hc[tail])) / np.max(np.abs(hc)))))
