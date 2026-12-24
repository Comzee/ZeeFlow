#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""libdsp_sim.py: re-implementation in numpy of libDSP 5.0.2's FFT low-pass (clFilter::InitializeLP + DesignLP +
ReadyFilter + Put/Get overlap-save) as used by clFFTMultiRate/clFFTInterpolator with default parameters, to measure
(computed here) (1) the designed filter's frequency response, (2) the error that the block processing adds, because
the smoothing window spans the whole FFT while only the middle quarter of each block is output (overlap 0.75).
Source read: Filter.cc lines 63-90, 137-190, 267-292, 480-523, 584-613; FFTMultiRate.cc 47-80; FFTMultiRate.hh 29-31.
Run: python3 libdsp_sim.py
"""
import numpy as np

RIPPLE, OVERLAP, DOMEGA = 144.49, 0.75, 0.1

def kaiser_beta(a):
    if a < 21: return 0.0
    if a <= 50: return 0.5842 * (a - 21) ** 0.4 + 0.07886 * (a - 21)
    return 0.1102 * (a - 8.7)

def design(factor, smooth="kaiser"):
    corner = 1.0 / factor
    fp, fs = corner * (1 - DOMEGA / 2), corner * (1 + DOMEGA / 2)
    dw = fs - fp
    N = int(2 ** int(np.log2((RIPPLE - 8) / (2.285 * dw)) + 0.5))
    spect = N // 2 + 1
    npass = int(np.floor(spect * ((fp + fs) / 2)))
    H = np.zeros(spect); H[:npass] = 1.0
    h = np.fft.irfft(H, N)                       # zero-phase, circular (centre at index 0)
    if smooth == "kaiser":
        w = np.kaiser(N, kaiser_beta(RIPPLE))
    else:
        from scipy.signal.windows import chebwin
        w = chebwin(N, at=20 * np.log10(2.0 ** 32))
    half = N // 2
    wc = np.concatenate([w[half:], w[:half]])    # Copy(win, &tmp[half]); Copy(&win[half], tmp): centre at index 0
    h = h * wc
    return N, np.fft.rfft(h), h, npass / spect

def ols(x, Hc, N):
    old = int(N * OVERLAP + 0.5); new = N - old
    prev = np.zeros(old); out = []
    for b in range(0, len(x) - new + 1, new):
        proc = np.concatenate([prev, x[b:b + new]])
        prev = proc[new:].copy()                  # Copy(fpPrev, &fpProc[lNewSize], lOldSize)
        y = np.fft.irfft(np.fft.rfft(proc) * Hc, N)
        out.append(y[old >> 1: (old >> 1) + new])
    return np.concatenate(out), old >> 1

def main():
    rng = np.random.default_rng(1)
    for factor in (2, 16):
        for smooth in ("kaiser", "chebyshev"):
            N, Hc, h, corner = design(factor, smooth)
            # (1) the filter as designed: response of the linear (non-circular) zero-phase FIR h
            hl = np.roll(h, N // 2)                 # linear-phase FIR of length N
            F = np.abs(np.fft.rfft(hl, 1 << 20)); f = np.arange(len(F)) / (2 * (len(F) - 1))  # f in cycles/sample
            fc = corner / 2
            pb = F[f <= fc * 0.95]; sb = F[f >= fc * 1.05]
            # edge of the smoothing window relative to its centre
            # (2) block-processing error: white noise through ols() against the exact linear convolution with hl
            x = rng.standard_normal(N * 24)
            y, d = ols(x, Hc, N)
            ref = np.convolve(x, hl)[N // 2:]       # zero-phase alignment
            # output index j of ols corresponds to input index j - (N - old) + ... align by cross-correlation
            L = min(len(y), len(ref)) - 2 * N
            best = None
            for lag in range(-2 * N, 2 * N):
                a = y[2 * N:2 * N + 4096]; bseg = ref[2 * N + lag:2 * N + lag + 4096]
                if len(bseg) < 4096: continue
                e = np.sum((a - bseg) ** 2)
                if best is None or e < best[0]: best = (e, lag)
            lag = best[1]
            a = y[2 * N:2 * N + L]; bseg = ref[2 * N + lag:2 * N + lag + L]
            err = 10 * np.log10(np.mean((a - bseg) ** 2) / np.mean(bseg ** 2))
            tail = np.sum(np.abs(np.concatenate([h[3 * N // 8: N // 2], h[N // 2: 5 * N // 8]])))
            print(f"factor {factor:2d} {smooth:9s}: FFT N={N}, corner {corner:.5f}, passband ripple "
                  f"{20*np.log10(pb.max()/pb.min()):.2e} dB, stopband from 1.05*corner {20*np.log10(sb.max()):7.1f} dB;"
                  f" block error (white noise, rel. to output) {err:7.1f} dB; sum|h| beyond 3N/8 {20*np.log10(tail+1e-300):7.1f} dB")

if __name__ == "__main__":
    main()
