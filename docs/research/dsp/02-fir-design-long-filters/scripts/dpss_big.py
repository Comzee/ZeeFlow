# SPDX-License-Identifier: MIT
"""Can a million-point DPSS be computed in double, and how accurate are its edge values? (topic 02, computed here)
scipy.signal.windows.dpss solves the symmetric tridiagonal eigenproblem (Slepian's commuting matrix) for the top
eigenvector. Check: time, the eigen-residual per sample relative to the sample's own size (edges ~1e-12 of the peak),
and agreement of the shape with a small-N DPSS at the same relative positions.
Usage: python3 dpss_big.py"""
import time
import numpy as np
from scipy.signal import windows as sw

NW = 21.3 / np.pi            # the 200-dB Kaiser beta, as DPSS time-bandwidth (beta = pi*NW)
for N in (16385, 262145, 1048577):
    t0 = time.time()
    v = sw.dpss(N, NW, sym=True, norm=None)
    dt = time.time() - t0
    v = v / v.max()
    # commuting tridiagonal matrix (Slepian 1978): d_n = ((N-1-2n)/2)^2 cos(2 pi W), e_n = n(N-n)/2
    W = NW / N
    n = np.arange(N)
    d = ((N - 1 - 2 * n) / 2.0) ** 2 * np.cos(2 * np.pi * W)
    e = n[1:] * (N - n[1:]) / 2.0
    Tv = d * v
    Tv[:-1] += e * v[1:]
    Tv[1:] += e * v[:-1]
    lam = np.dot(v, Tv) / np.dot(v, v)
    r = Tv - lam * v
    # relative residual per sample: |r_n| / (|d_n - lam| |v_n| + e_n|v_{n+1}| + e_{n-1}|v_{n-1}|)
    scale = np.abs(d - lam) * np.abs(v)
    scale[:-1] += e * np.abs(v[1:])
    scale[1:] += e * np.abs(v[:-1])
    rel = np.abs(r) / scale
    edge = v[0]
    print(f"N={N:8d}  time {dt:6.2f} s  v[0]/peak = {edge:.3e}  median rel residual {np.median(rel):.1e}  "
          f"max rel residual {rel.max():.1e}  at the outer 1% {rel[: N // 100].max():.1e}")
    if N == 16385:
        small = v
    else:
        # compare shape at the small window's relative positions
        idx = np.round(np.linspace(0, N - 1, 16385)).astype(int)
        x_big = v[idx]
        rd = np.abs(x_big - small) / np.abs(small)
        print(f"   vs N=16385 at same x: median rel diff {np.median(rd):.1e}, at the outer 1% {rd[:164].max():.1e}"
              " (includes the true small-N shape difference)")
    # Kaiser with the same beta for reference: edge value
    print(f"   Kaiser beta=21.3 edge value 1/I0(beta) = {1/np.i0(21.3):.3e}")
