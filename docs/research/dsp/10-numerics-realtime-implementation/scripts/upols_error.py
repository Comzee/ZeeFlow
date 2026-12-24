# SPDX-License-Identifier: MIT
"""upols_error.py: does uniform partitioning change the rounding error of FFT convolution?

Uniformly partitioned overlap-save (UPOLS): the N-tap filter is cut into P parts of B = N/P taps; each block of B new
input samples is transformed once (2B-point real FFT) and kept in a frequency-domain delay line (FDL); the output
spectrum is Y = sum_p H_p X_{b-p}, accumulated over p in binary64, then one inverse FFT. The accumulation of P complex
products per bin is a recursive sum of P terms, so its rounding error should grow like sqrt(P) (or like P in the
worst case) on top of the two FFTs' sqrt(log B) error.

Reference: integer-exact linear convolution by the three-prime NTT of fft_conv_error.py (24-bit white input
zero-stuffed by 16, taps of a Kaiser(20) x16 sinc on a 2^-30 grid). N = 2^16 taps, 2^18 input samples, the outputs
from N to 2^18 compared. Also: pairwise accumulation over p, and the FDL accumulated in binary32.
Run: python3 upols_error.py > upols_error.out
"""
import os
import sys

import numpy as np
import scipy.fft as sfft

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from fft_conv_error import exact_circular_conv, kaiser_sinc  # noqa: E402


def pairwise(terms):
    while len(terms) > 1:
        nxt = [terms[i] + terms[i + 1] for i in range(0, len(terms) - 1, 2)]
        if len(terms) % 2:
            nxt.append(terms[-1])
        terms = nxt
    return terms[0]


def upols(x, h, P, mode="seq", dtype=np.float64):
    N = h.size
    B = N // P
    K = 2 * B
    Hs = [sfft.rfft(h[p * B:(p + 1) * B], K).astype(np.complex128 if dtype == np.float64 else np.complex64)
          for p in range(P)]
    nblk = x.size // B
    xp = np.concatenate([np.zeros(B), x])
    fdl = [np.zeros(B + 1, dtype=Hs[0].dtype) for _ in range(P)]
    y = np.zeros(x.size)
    for b in range(nblk):
        X = sfft.rfft(xp[b * B: b * B + K].astype(dtype), K)
        fdl = [X] + fdl[:-1]
        if mode == "seq":
            acc = np.zeros(B + 1, dtype=X.dtype)
            for p in range(P):
                acc = acc + Hs[p] * fdl[p]
        else:
            acc = pairwise([Hs[p] * fdl[p] for p in range(P)])
        y[b * B:(b + 1) * B] = sfft.irfft(acc, K)[B:]
    return y


def main():
    rng = np.random.default_rng(7)
    L, N, T = 16, 1 << 16, 1 << 18
    h = kaiser_sinc(N, L)
    hi = np.round(h * 2.0**30).astype(np.int64)
    h64 = hi / 2.0**30
    xi = np.zeros(T, dtype=np.int64)
    xi[::L] = rng.integers(-(2**23), 2**23, size=T // L)
    x64 = xi / 2.0**23
    sel = np.arange(N, T)
    sel = np.sort(rng.choice(sel, 1 << 15, replace=False))
    K = 1 << 19
    yex = exact_circular_conv(xi, hi, K, sel)
    yhi = np.array([float(v) for v in yex])
    ylo = np.array([float(int(v) - int(f)) for v, f in zip(yex, yhi)]) / 2.0**53
    yhi /= 2.0**53
    yrms = np.sqrt(np.mean(yhi**2))
    print("# upols_error.py: UPOLS error vs exact, N = 2^16 taps x16 interpolator, 24-bit white input")
    print("# rms error dBFS / max dBFS / rms in units of u*rms(y)")
    for P in (1, 4, 16, 64, 256, 1024):
        for mode, dt in (("seq", np.float64), ("pair", np.float64), ("seq", np.float32)):
            if dt == np.float32 and P not in (1, 64):
                continue
            y = upols(x64, h64, P, mode, dt)
            e = (y[sel] - yhi) - ylo
            u = 2.0**-53 if dt == np.float64 else 2.0**-24
            rms = np.sqrt(np.mean(e**2))
            print(f"P={P:5d} B={N//P:6d} {mode:4s} {'f64' if dt == np.float64 else 'f32'}: {20*np.log10(rms):7.1f} "
                  f"{20*np.log10(np.abs(e).max()):7.1f}  {rms/(u*yrms):7.2f}")
            sys.stdout.flush()


if __name__ == "__main__":
    main()
