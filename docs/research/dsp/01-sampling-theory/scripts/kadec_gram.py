#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Conditioning of nonuniform sampling of PW_pi (computed here, topic 01).
Samples at t_k = k + d_k on a finite window. The Gram matrix G_jk = sinc(t_j - t_k) of the
reproducing kernels; its extreme eigenvalues (finite section) are the frame bounds that set the
amplification of amplitude errors. Cases: uniform; random |d_k| <= a (a < 1/4 = Kadec);
the worst Kadec-type pattern d_k = +a for k > 0, -a for k < 0 (Ingham/Levinson type);
and 'Yen' bunching: one sample migrated next to its neighbour.
Also: oversampled grids (rate r > 1) where the bound relaxes.
Run: python3 kadec_gram.py"""
import numpy as np
rng = np.random.default_rng(3)
K = 801
k = np.arange(K) - K//2
def cond(t):
    G = np.sinc(t[:, None] - t[None, :])  # Gram matrix of the PW_pi reproducing kernels
    w = np.linalg.eigvalsh(G)
    return w[0], w[-1]
print("Nyquist rate (band pi, unit spacing): finite-section Gram eigenvalues  min / max / cond")
for a in (0.0, 0.1, 0.2, 0.24, 0.3, 0.4):
    t = k + rng.uniform(-a, a, K)
    lo, hi = cond(t)
    t2 = k + a*np.sign(k)
    lo2, hi2 = cond(t2)
    print(f"  a={a:4.2f}: random jitter  {lo:9.2e} {hi:6.2f} {hi/max(lo,1e-300):9.2e} | "
          f"push-apart a*sign(k) {lo2:9.2e} {hi2:6.2f} {hi2/max(lo2,1e-300):9.2e}")
print("\nSample k=0 moved towards k=1 by e (one bunched pair), Nyquist rate:")
for e in (0.0, 0.5, 0.9, 0.99, 0.999):
    t = k.astype(float).copy(); t[K//2] += e
    lo, hi = cond(t)
    print(f"  e={e:5.3f}: min eig {lo:9.2e}, cond {hi/lo:9.2e}")
print("\nSame bunching with 25 % oversampling (grid spacing 0.8, band pi):")
for e in (0.0, 0.5, 0.9, 0.99):
    t = 0.8*k.astype(float); t[K//2] += 0.8*e
    G = np.sinc(t[:, None] - t[None, :])
    w = np.linalg.eigvalsh(G)
    # with oversampling G is rank deficient in the limit; use the frame operator on PW instead:
    print(f"  e={e:5.3f}: Gram eig range {w[0]:9.2e} .. {w[-1]:6.2f} (zero eigenvalues here are redundancy, not instability)")
