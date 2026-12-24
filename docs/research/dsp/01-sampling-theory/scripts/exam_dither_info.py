#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Is the 1/R^2 gain of consistent reconstruction lost with TPDF dither?  (generalised-sampling.md section 7)
With TPDF dither the code k is seen with probability B2(k - x), the quadratic B-spline (x in LSB).  Fisher information
per sample I(x) = sum_k B2'(k-x)^2/B2(k-x) = 4 + 4x^2/(3/4 - x^2), |x| <= 1/2: bounded, so no estimator beats 1/R."""
import numpy as np
from scipy.integrate import quad
I = lambda x: 4+4*x*x/(.75-x*x)
m = quad(I, -.5, .5)[0]
print(f"I(0) = {I(0):.3f}, I(1/2) = {I(.5):.3f}, mean over the cell = {m:.4f} per LSB^2; averaging has 1/var = 4")
print(f"most that any estimator can gain on plain averaging: {10*np.log10(I(.5)/4):.2f} dB at x = 1/2, {10*np.log10(m/4):.2f} dB on average")
rng = np.random.default_rng(2); T = 4000
g = np.linspace(-1.2, 1.2, 1201)
P = lambda k: np.where(np.abs(k-g) <= .5, .75-(k-g)**2, .5*np.clip(1.5-np.abs(k-g), 0, None)**2)
LP = {k: np.log(np.maximum(P(k), 1e-300)) for k in range(-3, 4)}
for R in (16, 64, 256):
    x = rng.uniform(-.5, .5, T)
    y = np.round(x[:, None]+rng.uniform(-.5, .5, (T, R))+rng.uniform(-.5, .5, (T, R))).astype(int)
    LL = sum(np.outer((y == k).sum(1), LP[k]) for k in LP)
    ml = g[np.argmax(LL, 1)]
    und = np.round(x)  # no dither: constant input never leaves its cell
    print(f"  R={R:4d}: MSE*R averaging {np.mean((y.mean(1)-x)**2)*R:.4f} (0.25), maximum likelihood {np.mean((ml-x)**2)*R:.4f} (mean of 1/I {quad(lambda v: 1/I(v), -.5, .5)[0]:.4f})")
print("RPDF dither: I(x) = 1/(x(1-x)), infinite at the codes and 4 half-way: there the noise is modulated by the signal")
