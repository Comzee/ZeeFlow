#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""cost_calc.py: arithmetic cost and latency of applying a long interpolation FIR (computed here; used by
fast-convolution-and-staging.md). No numpy needed. Flop model (stated, conventional):
  real FFT of size M (forward or inverse): 2.5*M*log2(M) flops (half a split-radix complex FFT of size M, ~5 M log2 M);
  complex multiply-accumulate per bin: 8 flops; real MAC: 2 flops.
All costs per channel. fs_in = 44.1 kHz, L = output/input.
"""
from math import log2, ceil

def rfft(M):
    return 2.5 * M * log2(M)

def direct_poly(N, L):
    # polyphase: each output uses ceil(N/L) taps; cost per output
    return 2 * ceil(N / L)

def ols_output_rate(N, L):
    # zero-stuffed input at the output rate, overlap-save with block B = N (FFT M = 2N): fwd + inv FFT + bins
    M = 1 << ceil(log2(2 * N)); B = M - N + 1
    return (2 * rfft(M) + 8 * (M // 2 + 1)) / B, M, B

def ols_spectral_replication(N, L):
    # soxr-style: forward FFT of the input block at the input rate (size M/L), replicate its spectrum L times,
    # multiply by the filter's M-point spectrum, one inverse FFT of size M at the output rate
    M = 1 << ceil(log2(2 * N)); B = M - N + 1
    return (rfft(M // L) + rfft(M) + 8 * (M // 2 + 1)) / B, M, B

def upols(N, L, P):
    # uniformly partitioned OLS (Wefers' UPOLS / BruteFIR) at the output rate, P partitions of B = N/P,
    # FFT size 2B; frequency-domain delay line: P complex MACs per bin per block
    B = ceil(N / P); M = 2 * B
    return (2 * rfft(M) + 8 * P * (B + 1)) / B, B

def upols_replicated(N, L, P):
    B = ceil(N / P); M = 2 * B
    return (rfft(M // L) + rfft(M) + 8 * P * (B + 1)) / B, B

def main():
    fs_in = 44100.0
    print("1. One stage, 1,048,576 taps at the output rate (a 'sinc-M'-sized filter), 44.1k -> L*44.1k")
    print("   per output sample flops and per-second GFLOP/s per channel; latency = block (plus N/2 group delay for linear phase)")
    N0_time = 1048576 / (16 * fs_in)          # span in seconds of a 1M-tap filter at 16x (1.486 s)
    for L in (8, 16, 32, 64, 128, 256):
        fs = L * fs_in
        N = 1048576                          # same tap count (the manual's sinc-M is a fixed 1M taps)
        d = direct_poly(N, L)
        o, M, B = ols_output_rate(N, L)
        r, _, _ = ols_spectral_replication(N, L)
        print(f"   L={L:3d} fs_out={fs/1e3:8.1f}k  direct {d:8.0f} fl/out = {d*fs/1e9:8.2f} GF/s | "
              f"OLS(M=2^{int(log2(M))}) {o:6.0f} fl/out = {o*fs/1e9:6.3f} GF/s, block {B/fs*1e3:7.0f} ms | "
              f"OLS+spectral replication {r:6.0f} fl/out = {r*fs/1e9:6.3f} GF/s")
    print("\n2. Partitioned (UPOLS) at 16x, N = 1,048,576: cost against block latency")
    L = 16; fs = L * fs_in; N = 1048576
    for P in (1, 4, 16, 64, 256, 1024, 4096):
        c, B = upols(N, L, P); cr, _ = upols_replicated(N, L, P)
        print(f"   P={P:5d} B={B:8d} ({B/fs*1e3:8.2f} ms): {c:8.0f} fl/out = {c*fs/1e9:7.3f} GF/s (with replication {cr*fs/1e9:7.3f})")
    print("   (a non-uniform partition, Gardner 1995 / Garcia 2002 / Wefers' NUPOLS, gets the small-block latency at"
          " close to the large-block cost: see the doc)")

    print("\n3. Same time span (1.486 s of sinc) realised as one stage or as a cascade, 44.1k -> 705.6k")
    T = N0_time
    def stage_taps(fs_out):
        return int(T * fs_out)
    one = direct_poly(stage_taps(705600), 16)
    print(f"   one stage x16, {stage_taps(705600)} taps: direct {one} fl per 705.6k output")
    # x2 long (carries the sharp filter: same 1.486 s span at 88.2k) then x8 short: images of 0-20k at
    # m*88.2k +- 20k; transition 20k..68.2k at 705.6k; Kaiser length for 180 dB: (A-8)/(2.285*2*pi*df/fs)
    def kaiser_len(A, df, fs): return int(ceil((A - 8) / (2.285 * 2 * 3.141592653589793 * df / fs))) + 1
    n1 = stage_taps(88200)
    for A in (150, 180, 200):
        n2 = kaiser_len(A, 68200 - 20000, 705600)
        c = direct_poly(n1, 2) / 8 + direct_poly(n2, 8)
        cf = ols_spectral_replication(n1, 2)[0] / 8 + direct_poly(n2, 8)
        print(f"   x2 ({n1} taps @88.2k) then x8 ({n2} taps @705.6k, {A} dB): direct {c:7.0f} fl/out; with FFT first stage {cf:6.0f} fl/out")
    # HQPlayer -2s style: first stage x8 with the long filter, second x2 (or x32 for DSD) with a short one
    n1 = stage_taps(352800)
    for A in (150, 180, 200):
        n2 = kaiser_len(A, 352800 - 40000, 705600)
        c = direct_poly(n1, 8) / 2 + direct_poly(n2, 2)
        cf = ols_spectral_replication(n1, 8)[0] / 2 + direct_poly(n2, 2)
        print(f"   x8 ({n1} taps @352.8k) then x2 ({n2} taps, {A} dB): direct {c:7.0f} fl/out; with FFT first stage {cf:6.0f} fl/out")
    print("\n4. To DSD-style rates: 44.1k -> 256x (11.2896 MHz) PCM before a modulator")
    fs = 256 * fs_in
    for first in (8, 16):
        f1 = first * fs_in; n1 = stage_taps(f1)
        for A in (150, 180):
            n2 = kaiser_len(A, f1 - 2 * 20000, fs)       # images of 0-20k at m*f1 +- 20k
            c1 = ols_spectral_replication(n1, first)[0] * f1
            c2 = direct_poly(n2, 256 // first) * fs
            print(f"   first x{first} FFT ({n1} taps) then x{256//first} direct ({n2} taps, {n2//(256//first)+1}/phase, {A} dB):"
                  f" {c1/1e9:6.2f} + {c2/1e9:6.2f} GF/s")
        nall = stage_taps(fs)
        c_one_fft = ols_spectral_replication(nall, 256)[0] * fs
        print(f"   one stage x256 ({nall} taps = 2^{log2(nall):.1f}) FFT: {c_one_fft/1e9:6.2f} GF/s, FFT size 2^{ceil(log2(2*nall))},"
              f" direct {direct_poly(nall,256)*fs/1e9:7.1f} GF/s")

if __name__ == "__main__":
    main()
