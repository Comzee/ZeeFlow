# SPDX-License-Identifier: MIT
"""A small dense convex solver: minimise x'Px/2 + q'x subject to A x <= b.
SOURCE: common | Mehrotra predictor-corrector primal-dual interior-point method for quadratic programs
        (Nocedal & Wright, "Numerical Optimization", chapter on quadratic programming)
"""
import numpy as np

def solve_qp(P, q, A, b, iters=200, tol=1e-13):
    n, m = len(q), len(b)
    scale = np.maximum(np.linalg.norm(A, axis=1), 1e-300)
    A = A / scale[:, None]; b = b / scale
    x = np.linalg.lstsq(P + 1e-12 * np.trace(P) / n * np.eye(n), -q, rcond=None)[0]
    s = np.maximum(b - A @ x, 1.0); z = np.ones(m)
    for _ in range(iters):
        rd = P @ x + q + A.T @ z; rp = A @ x + s - b; mu = s @ z / m
        if mu < tol and abs(rp).max() < 1e-12 and abs(rd).max() < 1e-10 * max(1, abs(q).max()): break
        K = P + (A.T * (z / s)) @ A
        K = K + 1e-15 * np.trace(K) / n * np.eye(n)
        def step(rc):
            rhs = -rd - A.T @ ((-rc + z * rp) / s)
            dx = np.linalg.solve(K, rhs); dx += np.linalg.solve(K, rhs - K @ dx)
            ds = -rp - A @ dx; dz = (-rc - z * ds) / s
            return dx, ds, dz
        def length(v, dv):
            neg = dv < 0
            return min(1.0, (-v[neg] / dv[neg]).min()) if neg.any() else 1.0
        dx, ds, dz = step(s * z)
        ap, ad = length(s, ds), length(z, dz)
        sigma = ((s + ap * ds) @ (z + ad * dz) / m / mu) ** 3
        dx, ds, dz = step(s * z + ds * dz - sigma * mu)
        ap, ad = 0.995 * length(s, ds), 0.995 * length(z, dz)
        x = x + ap * dx; s = s + ap * ds; z = z + ad * dz
    return x, (A @ x - b).max(), mu
