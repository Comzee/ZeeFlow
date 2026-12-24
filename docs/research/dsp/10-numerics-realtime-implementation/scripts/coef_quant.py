# SPDX-License-Identifier: MIT
"""coef_quant.py: stopband floor of a long interpolation FIR whose taps are rounded to fixed point (B bits
after the binary point, taps of peak about 1), against the law  floor_rms = 2^-B / sqrt(12) * sqrt(N)
(gain-L normalisation: passband gain L = 16, so the floor is quoted relative to the passband, i.e. divided by L).

Filter: Kaiser(beta = 20) windowed sinc, x16 interpolation, N = 2^20 taps (and 2^16 for the N-dependence).
Response by a zero-padded FFT of size 4N (FFT error is ~-300 dB, far below every floor measured here).
Also: binary32 taps (relative rounding) for comparison.
Run: python3 coef_quant.py > coef_quant.out
"""
import numpy as np

L = 16
print("# coef_quant.py: stopband floor from rounding taps; dB re passband (gain L = 16 removed)")
print("# columns: N, coefficient format, rms of |H| over the stopband (>= 1.1 x fs_in/2), max, law rms")
for lg in (16, 20):
    N = 1 << lg
    n = np.arange(N)
    h = np.sinc((n - (N - 1) / 2) / L) * np.kaiser(N, 20.0)
    M = 4 * N
    f = np.arange(M // 2 + 1) / M  # cycles per output sample
    stop = f >= 1.1 * 0.5 / L
    H0 = np.abs(np.fft.rfft(h, M))
    base = 20 * np.log10(np.sqrt(np.mean(H0[stop] ** 2)) / L)
    print(f"\nN = 2^{lg}: unquantised design floor (rms over stopband) {base:.1f} dB")
    for B in (16, 20, 24, 28, 32, 36, 40, 44):
        q = np.round(h * 2.0**B) / 2.0**B
        E = np.abs(np.fft.rfft(q, M))[stop] / L
        law = 2.0**-B / np.sqrt(12) * np.sqrt(N) / L
        print(f"N=2^{lg} fixed {B:2d} frac bits: rms {20*np.log10(np.sqrt(np.mean(E**2))):7.1f}  max "
              f"{20*np.log10(E.max()):7.1f}  law {20*np.log10(law):7.1f}")
    q = h.astype(np.float32).astype(np.float64)
    E = np.abs(np.fft.rfft(q, M))[stop] / L
    print(f"N=2^{lg} binary32 taps     : rms {20*np.log10(np.sqrt(np.mean(E**2))):7.1f}  max {20*np.log10(E.max()):7.1f}")
