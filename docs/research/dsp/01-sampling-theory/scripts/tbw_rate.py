#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""How fast can interpolation error fall with filter length? (computed here, topic 01)

For a windowed-sinc low-pass of N taps whose transition band is Delta f wide, define
the time-bandwidth product D = N * Delta f / fs (= filter duration x transition width).
Theory (regularised Shannon sampling, Kircheis-Potts-Tasche 2023 Thm 4.2/4.3, and the
prolate concentration problem): error ~ C(D) * exp(-pi D / 2), i.e. 13.64 dB per unit D
asymptotically, with a slowly varying prefactor.
This script finds, for each D, the best Kaiser beta and the resulting worst-case
error max(|H-1| in passband, |H| in stopband), then fits the local slope dA/dD.
It also does the same for the DPSS (Slepian) window at its best NW.
Run: python3 tbw_rate.py
"""
import numpy as np
from scipy.signal.windows import kaiser, dpss
from scipy.optimize import minimize_scalar

NFFT = 1 << 20


def err_db(h, fc, dF):
    H = np.abs(np.fft.rfft(h, NFFT))
    f = np.arange(H.size) / NFFT
    pb = f <= fc - dF / 2
    sb = f >= fc + dF / 2
    e = max(np.max(np.abs(H[pb] - 1)), np.max(H[sb]))
    return 20 * np.log10(max(e, 1e-300))


def design(N, fc, win):
    n = np.arange(N) - (N - 1) / 2
    h = 2 * fc * np.sinc(2 * fc * n) * win
    return h / np.sum(h)  # unit DC gain


def best_kaiser(N, D, fc=0.25):
    dF = D / N
    f = lambda b: err_db(design(N, fc, kaiser(N, b)), fc, dF)
    r = minimize_scalar(f, bounds=(2, 40), method="bounded", options={"xatol": 1e-3})
    return r.fun, r.x


def best_dpss(N, D, fc=0.25):
    dF = D / N
    f = lambda nw: err_db(design(N, fc, dpss(N, nw, sym=True)), fc, dF)
    r = minimize_scalar(f, bounds=(1, D), method="bounded", options={"xatol": 1e-3})
    return r.fun, r.x


if __name__ == "__main__":
    N = 2049
    Ds = [4, 6, 8, 10, 12, 14, 16, 18]
    print(f"N = {N}; theory slope pi/2 nepers = {20*np.log10(np.e)*np.pi/2:.2f} dB per unit D")
    print(" D   Kaiser err dB (beta)    DPSS err dB (NW)    pi*D/2 in dB")
    prev = None
    rows = []
    for D in Ds:
        ek, b = best_kaiser(N, D)
        ed, nw = best_dpss(N, D)
        rows.append((D, ek, ed))
        print(f"{D:3d}  {ek:8.1f} ({b:6.2f})      {ed:8.1f} ({nw:5.2f})     {-13.644*D:8.1f}")
    print("\nlocal slopes (dB per unit D) between successive D:")
    for (D0, k0, d0), (D1, k1, d1) in zip(rows, rows[1:]):
        print(f"  D {D0:2d}->{D1:2d}: Kaiser {(k0-k1)/(D1-D0):6.2f}, DPSS {(d0-d1)/(D1-D0):6.2f}")
    print("\nKaiser (1974) design law A = 14.36 D + 7.95 for comparison:")
    for D in Ds:
        print(f"  D={D:2d}: {14.36*D+7.95:6.1f} dB")
