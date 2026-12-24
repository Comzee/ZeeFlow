#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Exact conditional moments of the total error of a non-subtractively dithered rounding quantiser (Delta = 1).

eps = Q(x + d) - x with Q = round. For a static input x the error is k - x when x + d falls in [k - 1/2, k + 1/2),
so E[eps^m | x] = sum_k (k - x)^m * (F(k + 1/2 - x) - F(k - 1/2 - x)), F the dither cdf. No Monte Carlo: exact up
to float rounding. x is swept over one LSB (the moments are 1-periodic in x).

Reported per dither:
  m1max   max_x |E[eps|x]|                         (signal-dependent mean error: distortion of the transfer curve)
  m1rms   rms over x of E[eps|x]                   (distortion power for a large busy signal that covers x mod 1
                                                    uniformly; it lands in harmonics/intermodulation)
  P(x)    E[eps^2|x] - E[eps|x]^2, min..max, and the ratio in dB  (noise modulation)
  m3max   max_x |E[(eps - E[eps|x])^3 | x]|         (third central moment; TPDF does not fix it)
  mean P  mean noise power in units of Delta^2/12
  dBFS    m1rms at 24 bit relative to a full-scale sine (where it would sit as distortion power)
Run: python3 dither_moments_exact.py
"""
import math
import numpy as np
from scipy.stats import norm

def cdf_rect(w):            # uniform on [-w/2, w/2]
    return lambda t: np.clip(t / w + 0.5, 0.0, 1.0)

def cdf_nrpdf(n, w=1.0):    # sum of n uniforms each of width w (Irwin-Hall, centred), exact piecewise polynomial
    def F(t):
        s = (np.asarray(t) / w) + n / 2.0          # Irwin-Hall variable on [0, n]
        s = np.clip(s, 0.0, n)
        out = np.zeros_like(s, dtype=float)
        for k in range(n + 1):
            out += (-1) ** k * math.comb(n, k) * np.maximum(s - k, 0.0) ** n
        return out / math.factorial(n)
    return F

def cdf_gauss(sig):
    return lambda t: norm.cdf(t / sig)

def cdf_discrete_tpdf(bits):
    """TPDF built from two uniform integers on a grid of 2^-bits LSB: d = (a - b) * 2^-bits, a, b in [0, 2^bits)."""
    M = 1 << bits
    vals = np.arange(-(M - 1), M) / M
    p = (M - np.abs(np.arange(-(M - 1), M))) / (M * M)
    cp = np.cumsum(p)
    def F(t):
        idx = np.searchsorted(vals, np.asarray(t), side="right") - 1
        return np.where(idx < 0, 0.0, cp[np.clip(idx, 0, len(cp) - 1)])
    return F

DITHERS = [
    ("none (rounding)", None),
    ("RPDF 1 LSB p-p", cdf_rect(1.0)),
    ("RPDF 2 LSB p-p", cdf_rect(2.0)),
    ("TPDF 1 LSB p-p (2 x RPDF 0.5)", cdf_nrpdf(2, 0.5)),
    ("TPDF 2 LSB p-p (2RPDF)", cdf_nrpdf(2, 1.0)),
    ("3RPDF 3 LSB p-p", cdf_nrpdf(3, 1.0)),
    ("Gauss sigma 0.25", cdf_gauss(0.25)),
    ("Gauss sigma 1/3", cdf_gauss(1 / 3)),
    ("Gauss sigma 0.5", cdf_gauss(0.5)),
    ("Gauss sigma 0.6", cdf_gauss(0.6)),
    ("TPDF 2 LSB, discrete grid 2^-4 LSB", cdf_discrete_tpdf(4)),
    ("TPDF 2 LSB, discrete grid 2^-8 LSB", cdf_discrete_tpdf(8)),
]

def moments(F, x):
    ks = np.arange(-6, 7)
    m = [np.zeros_like(x) for _ in range(4)]
    for k in ks:
        if F is None:
            p = ((k - 0.5 <= x) & (x < k + 0.5)).astype(float)
        else:
            p = F(k + 0.5 - x) - F(k - 0.5 - x)
        for j in range(4):
            m[j] += p * (k - x) ** j
    return m

def main():
    x = (np.arange(4000) + 0.5) / 4000 - 0.5       # avoid the exact tie points of rounding
    lsb24 = 2.0 ** -23
    print(f"{'dither':38s} {'m1max':>9s} {'m1rms':>9s} {'P min':>7s} {'P max':>7s} {'mod dB':>7s} {'m3max':>8s} {'meanP/(1/12)':>12s} {'m1rms@24b dBFS':>14s}")
    for name, F in DITHERS:
        m0, m1, m2, m3 = moments(F, x)
        assert np.allclose(m0, 1.0, atol=1e-9), name
        P = m2 - m1 ** 2
        c3 = m3 - 3 * m1 * m2 + 2 * m1 ** 3
        m1max = np.abs(m1).max(); m1rms = math.sqrt(np.mean(m1 ** 2))
        mod = 10 * math.log10(P.max() / P.min()) if P.min() > 1e-15 else float("inf")
        db = 20 * math.log10(max(m1rms, 1e-30) * lsb24 / math.sqrt(0.5))
        print(f"{name:38s} {m1max:9.2e} {m1rms:9.2e} {P.min():7.4f} {P.max():7.4f} {mod:7.2f} {np.abs(c3).max():8.1e} {P.mean()*12:12.3f} {db:14.1f}")
    # closed-form check of the Gaussian first-moment residual: E[eps|x] ~ -(1/pi) sum_k (-1)^k/k exp(-2 pi^2 s^2 k^2) sin(2 pi k x)
    for s in (0.25, 1 / 3, 0.5):
        print(f"Gaussian sigma={s:.3f}: first-harmonic amplitude (1/pi) exp(-2 pi^2 sigma^2) = {math.exp(-2*math.pi**2*s*s)/math.pi:.3e} LSB")

if __name__ == "__main__":
    main()
