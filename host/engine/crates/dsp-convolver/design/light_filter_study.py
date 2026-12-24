# SPDX-License-Identifier: MIT
"""Second-stage ("light") filter study: how many taps per phase does an xR
interpolator need when its input is already oversampled A times?

Everything is one number per phase: the error of a K-tap fractional delay over the
band the first stage leaves alive.  If each phase p delays that band by p/R with
error <= eps, then every output sample is right to eps: ripple and images together.

Candidates: windowed sinc (Kaiser), Lagrange (maximally flat), least squares on a
Chebyshev grid (near minimax).  mpmath, 60 digits, so arithmetic does not limit it.
"""
import mpmath as mp
import numpy as np
mp.mp.dps = 60


def nodes(K):
    return [mp.mpf(k) - (K // 2 - 1) for k in range(K)]          # target lies in [0, 1)


def error(w, K, mu, edge, n=60):
    worst = mp.mpf(0)
    for i in range(n + 1):
        om = 2 * mp.pi * edge * i / n
        s = sum(wk * mp.expj(om * t) for wk, t in zip(w, nodes(K)))
        worst = max(worst, abs(s - mp.expj(om * mu)))
    return worst


def kaiser(K, mu, beta):
    out = []
    for t in nodes(K):
        d = t - mu
        x = 1 - (2 * d / K) ** 2
        out.append(mp.sinc(mp.pi * d) * mp.besseli(0, beta * mp.sqrt(x)) / mp.besseli(0, beta) if x >= 0 else mp.mpf(0))
    return out


def lagrange(K, mu):
    ts = nodes(K)
    return [mp.fprod((mu - u) / (t - u) for u in ts if u != t) for t in ts]


def cheb_exact(K, mu, edge):
    """Exact at K/2 Chebyshev frequencies of [0, edge] (cos and sin): near minimax."""
    half = K // 2
    # zeros of T_K folded on the positive side: nodes +-edge*cos((2i+1)pi/2K)
    f = [edge * mp.cos((2 * i + 1) * mp.pi / (2 * K)) for i in range(half)]
    A, b = mp.matrix(K, K), mp.matrix(K, 1)
    for i, fi in enumerate(f):
        for k, t in enumerate(nodes(K)):
            A[2 * i, k] = mp.cos(2 * mp.pi * fi * (t - mp.mpf(1) / 2))
            A[2 * i + 1, k] = mp.sin(2 * mp.pi * fi * (t - mp.mpf(1) / 2))
        b[2 * i] = mp.cos(2 * mp.pi * fi * (mu - mp.mpf(1) / 2))
        b[2 * i + 1] = mp.sin(2 * mp.pi * fi * (mu - mp.mpf(1) / 2))
    return list(mp.lu_solve(A, b))


db = lambda x: float(20 * mp.log10(x)) if x > 0 else -999.0
mu = mp.mpf(1) / 2                                                # the hardest phase
print("Error of the hardest phase (half a sample), dB, over 0..edge; edge as a share of the intermediate rate")
print("A = oversampling of the first stage; cover = edge / source rate (0.5 = source Nyquist)")
for A in (8, 16):
    for cover in (0.5, 0.75, 1.0):
        edge = mp.mpf(cover) / A
        print(f"\nA = {A}, cover = {cover}")
        print("  K   Kaiser(best beta)   Lagrange   Chebyshev-exact   sum|w|")
        for K in (6, 8, 10, 12, 14, 16, 20, 24):
            kb = min((error(kaiser(K, mu, mp.mpf(b)), K, mu, edge, 12), b) for b in np.arange(4, 40, 1.0))
            w = cheb_exact(K, mu, edge)
            print(f"  {K:2d}  {db(kb[0]):8.1f} (beta {kb[1]:4.1f})  {db(error(lagrange(K, mu), K, mu, edge)):8.1f}"
                  f"   {db(error(w, K, mu, edge)):8.1f}          {float(sum(abs(x) for x in w)):.2f}")
