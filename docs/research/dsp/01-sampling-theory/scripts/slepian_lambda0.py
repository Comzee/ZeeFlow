# SPDX-License-Identifier: MIT
"""Check the Slepian asymptotic 1 - lambda_0(c) ~ 4*sqrt(pi*c)*exp(-2c).

lambda_0(c) is the top eigenvalue of the time-and-band-limiting operator with kernel
sin(c(x-y))/(pi(x-y)) on [-1, 1], c = pi*W*tau (the time-bandwidth parameter).
Computed by Nystrom discretisation with Gauss-Legendre nodes in 40-digit arithmetic (mpmath),
so that 1 - lambda_0 is resolved far below double precision.
"""
import numpy as np
import mpmath as mp

mp.mp.dps = 40


def lam0_mp(c, n=60):
    xs, ws = np.polynomial.legendre.leggauss(n)
    x = [mp.mpf(v) for v in xs]
    w = [mp.mpf(v) for v in ws]
    # symmetric Nystrom matrix sqrt(w_i) K(x_i,x_j) sqrt(w_j)
    A = mp.matrix(n, n)
    for i in range(n):
        for j in range(n):
            d = x[i] - x[j]
            k = (mp.mpf(c) / mp.pi) if d == 0 else mp.sin(c * d) / (mp.pi * d)
            A[i, j] = mp.sqrt(w[i]) * k * mp.sqrt(w[j])
    E = mp.eigsy(A, eigvals_only=True)
    return max(E)


print("c   1-lambda0 (Nystrom, mpmath)   4 sqrt(pi c) e^-2c   ratio")
for c in [1.0, 2.0, 4.0, 6.0, 8.0, 10.0, 14.0]:
    l0 = lam0_mp(c, n=40 if c < 9 else 56)
    one_minus = 1 - l0
    asym = 4 * mp.sqrt(mp.pi * c) * mp.e ** (-2 * c)
    print(f"{c:4.1f}  {mp.nstr(one_minus, 8):>16}  {mp.nstr(asym, 8):>16}  {mp.nstr(one_minus / asym, 6)}")
