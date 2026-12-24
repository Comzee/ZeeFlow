# SPDX-License-Identifier: MIT
"""percival_bound.py: the provable error bounds of a binary64 overlap-save block, evaluated for our sizes.

(1) Percival 2003, Thm 5.1 (complex radix-2 FFT, three transforms, twiddles within beta of exact):
      max|err| < |x|_2 |h|_2 ((1+eps)^(3n) (1+sqrt5 eps)^(3n+1) (1+beta)^(3n) - 1),  K = 2^n,
    eps = 2^-53, beta = eps/sqrt2 (correctly rounded sine and cosine).
(2) An rms bound from the same per-stage constants, using |H_k| <= Hmax instead of |H|_2 (derived in
    fft-and-convolution-error.md section 4): with c = n (1 + sqrt5 + 1/sqrt2) eps the relative 2-norm error of one FFT,
      |err|_2 <= Hmax c |x|_2 + (c + (1+c)(sqrt5 eps + eta)) |y|_2,   eta = relative error of the stored spectrum H.
Set-up: x = full-scale (|x| <= 1) samples zero-stuffed by 16, h = x16 interpolator with gain 16 (|h|_2 ~ 4, Hmax ~ 16).
The spectrum H is taken as computed by the same binary64 FFT (eta_abs = c |h|_2 sqrt(K) per bin at worst, so for the
rms bound it is assumed computed in extended precision and rounded once: eta = eps).
Run: python3 percival_bound.py > percival_bound.out
"""
import numpy as np
from mpmath import mp, mpf, sqrt, log

mp.prec = 200
eps = mpf(2) ** -53
s5 = sqrt(mpf(5))
beta = eps / sqrt(mpf(2))
db = lambda v: float(20 * log(v, 10))
L = 16
N = 1 << 20
n = np.arange(N)
h = np.sinc((n - (N - 1) / 2) / L) * np.kaiser(N, 20.0)
h2 = float(np.sqrt(np.sum(h * h)))
Hmax = float(np.abs(np.fft.rfft(h, 1 << 22)).max())
branch = max(float(np.sum(np.abs(h[p::L]))) for p in range(L))
print("# percival_bound.py: x16, N = 2^20 Kaiser(20) sinc: |h|_2 = %.4f, max|H| = %.4f, largest branch sum|h| = %.3f" % (h2, Hmax, branch))
print("# check of the formula: Percival's own benchmark (two degree-524288 polynomials, digits <= 5000) must give < 1/2")
f = lambda m: (1 + eps) ** (3 * m) * (1 + s5 * eps) ** (3 * m + 1) * (1 + beta) ** (3 * m) - 1
print("benchmark: %.3f (N = 2^20)" % float(f(20) * 524288 * 5000**2))
print("# K, bracket in units of eps, max-norm bound dBFS (re amplitude 1), rms bound over the block dBFS (y at full-scale-sine rms 0.7071)")
for m in range(16, 26):
    K = 2**m
    x2 = sqrt(mpf(K) / L)
    b = f(m)
    c = m * (1 + s5 + 1 / sqrt(mpf(2))) * eps
    # rms: worst case all of the input energy in the passband; |y|_2 = sqrt(K) * yrms, |x|_2 = sqrt(K/L) * yrms
    yrms = 1 / sqrt(mpf(2))
    e2 = Hmax * c * yrms / sqrt(mpf(L)) + (c + (1 + c) * (s5 * eps + eps)) * yrms
    print("2^%-2d  %7.1f   max %7.1f   rms %7.1f   (rms bound re a full-scale sine %7.1f)" % (m, float(b / eps), db(b * x2 * h2), db(e2), db(e2 * sqrt(mpf(2)))))
