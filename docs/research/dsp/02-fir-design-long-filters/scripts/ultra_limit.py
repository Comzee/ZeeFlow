# SPDX-License-Identifier: MIT
"""The ultraspherical family in the large-N limit is one closed-form family that contains Kaiser and Dolph-Chebyshev
(computed here; window-method.md s.4.2-4.3).

    w(x) = (1-x^2)^((mu-1)/2) I_{mu-1}(beta sqrt(1-x^2)) / I_{mu-1}(beta),  |x| <= 1
    K(b) = c * F(sqrt((pi b)^2 - beta^2)),  F(z) = J_{mu-1/2}(z) / z^(mu-1/2),   mu=0 Dolph (Taylor limit), mu=1 Kaiser
Tail law T(b) = int_b^inf K; for each A: beta is solved so that the LARGEST extremum of |T| past the main lobe equals
delta, D = 2 b(delta).  (For mu >= 1 that is the first one.  For mu < 1 the extrema first grow: their envelope is
z^(1-mu)/sqrt(z^2+beta^2), z^2 = (pi b)^2 - beta^2, with its maximum at z^2 = beta^2 (1-mu)/mu, at infinity for mu = 0.)  No parameter grid, so differences of 0.01 % are resolved.  Also DPSS (N = 4097, root-solved
NW) and the asymptotic theorem  delta_Kaiser = 2 exp(-pi D/2)/(pi sqrt D),  delta_minimax = half of that.
Usage: python3 ultra_limit.py"""
import numpy as np
from scipy.special import ive, jv, jn_zeros
from scipy.optimize import brentq, minimize_scalar
from numpy.polynomial.legendre import leggauss

GX, GW = leggauss(24)


def F(z2, nu):
    """J_nu(z)/z^nu as a function of z^2 (z^2 < 0: I_nu), scaled by exp(-sqrt(-z2)) for negative z2."""
    z2 = np.asarray(z2, float)
    out = np.empty_like(z2)
    p = z2 > 1e-12
    z = np.sqrt(z2[p]); out[p] = jv(nu, z) / z ** nu
    q = z2 < -1e-12
    y = np.sqrt(-z2[q]); out[q] = ive(nu, y) * np.exp(y) / y ** nu
    r = ~(p | q)
    from scipy.special import gamma
    out[r] = 1 / (2 ** nu * gamma(nu + 1))
    return out


def seg(a, b, beta, nu):
    t = 0.5 * (b - a) * GX + 0.5 * (a + b)
    return 0.5 * (b - a) * np.dot(GW, F(t * t - beta * beta, nu))


def zeros(nu, n):
    # zeros of J_nu for half-integer-ish nu in [-1/2, 2]: McMahon start, Newton by brentq
    out = []
    for s in range(1, n + 1):
        z0 = (s + nu / 2 - 0.25) * np.pi
        lo, hi = z0 - 0.7, z0 + 0.7
        lo = max(lo, 0.05)
        out.append(brentq(lambda z: jv(nu, z), lo, hi))
    return np.array(out)


class Fam:
    def __init__(self, mu):
        self.mu, self.nu = mu, mu - 0.5
        self.z = zeros(self.nu, 60)

    def peak(self, beta):
        """largest |T| past the main lobe: exact over the first 30 extrema, analytic envelope beyond them"""
        t = np.sqrt(self.z ** 2 + beta ** 2)
        s = np.array([seg(t[i], t[i + 1], beta, self.nu) for i in range(len(t) - 1)])
        T, _ = self.tailzero(beta)
        best = abs(T)
        for i in range(30):
            T -= s[i]
            best = max(best, abs(T))
        env = lambda z: np.sqrt(2 / np.pi) * z ** (1 - self.mu) / np.sqrt(z * z + beta * beta)
        zs = beta * np.sqrt(max(1 - self.mu, 0) / self.mu) if self.mu > 1e-9 else 1e12
        if self.mu < 1 and zs > self.z[29]:
            best = max(best, env(zs))
        return best

    def tailzero(self, beta):
        """T at the first zero of K past the main lobe (first extremum), by Euler-accelerated half-period sums."""
        t = np.sqrt(self.z ** 2 + beta ** 2)
        s = np.array([seg(t[i], t[i + 1], beta, self.nu) for i in range(len(t) - 1)])
        ps = np.cumsum(s)
        while len(ps) > 1:                       # repeated averaging of the alternating partial sums
            ps = 0.5 * (ps[1:] + ps[:-1])
        return ps[0], t[0]

    def c(self, beta):
        # 1 / (sqrt(2 pi) I_{mu-1}(beta) beta^(1-mu))
        i = ive(self.mu - 1, beta) if self.mu > 0 else ive(1, beta)
        return beta ** (self.mu - 1) / (np.sqrt(2 * np.pi) * i) * np.exp(-beta)

    def D(self, A):
        d = 10 ** (-A / 20)
        f = lambda be: np.log(self.peak(be) * self.c(be) / d)
        beta = brentq(f, 2.0, 60.0, xtol=1e-12)
        T1, t1 = self.tailzero(beta)
        c = self.c(beta)

        def T(t):                                 # T from t (inside the main lobe) to infinity
            n = 40
            g = np.linspace(t, t1, n + 1)
            return c * (sum(seg(g[i], g[i + 1], beta, self.nu) for i in range(n)) + T1)
        t = brentq(lambda t: T(t) - d, max(beta * 0.5, 1e-3), t1, xtol=1e-12)
        return 2 * t / np.pi, beta


def dpss_D(A, M=4096, P=64):
    import sys
    sys.argv = [sys.argv[0], str(M), str(P)]
    import winlaw as W
    from scipy.signal.windows import dpss
    d = 10 ** (-A / 20)

    def first(nw):
        b, T = W.tail(dpss(M + 1, nw, sym=True))
        i0 = np.nonzero(T <= 0)[0][0]
        j = i0 + np.argmin(T[i0:i0 + 3 * P])
        y0, y1, y2 = T[j - 1], T[j], T[j + 1]
        return -(y1 - (y0 - y2) ** 2 / (8 * (y0 - 2 * y1 + y2))), b, T, i0
    nw = brentq(lambda x: np.log(first(x)[0] / d), 1.2, 12, xtol=1e-6)
    _, b, T, i0 = first(nw)
    k = np.nonzero(T[:i0] > d)[0][-1]
    return 2 * (b[k] + (b[k + 1] - b[k]) * np.log(T[k] / d) / np.log(T[k] / T[k + 1])), nw


def limit_D(A, k):
    d = 10 ** (-A / 20)
    return brentq(lambda D: k * np.exp(-np.pi * D / 2) / (np.pi * np.sqrt(D)) - d, 0.5, 40)


if __name__ == "__main__":
    AS = [80, 100, 120, 140, 160, 180, 200, 220, 240, 260, 280]
    mus = [0, 0.25, 0.5, 0.6, 0.7, 0.8, 0.9, 1.0, 1.25, 1.5, 2.0]
    print("# D(A) of the limit family; mu = 1 is the Kaiser window (and Saramaki's), mu = 0 Dolph-Chebyshev")
    print("#   A   " + "".join(f" mu={m:<5g}" for m in mus) + "  best mu   D     DPSS    (NW)   minimax-limit  Kaiser-limit")
    fam = {m: Fam(m) for m in mus}
    for A in AS:
        row = [fam[m].D(A)[0] for m in mus]
        o = minimize_scalar(lambda m: Fam(m).D(A)[0], bounds=(0.0, 1.2), method="bounded", options={"xatol": 1e-3})
        dd, nw = dpss_D(A) if A <= 270 else (float("nan"), float("nan"))
        print(f"{A:5d}  " + "".join(f"{v:9.4f}" for v in row) + f"   {o.x:5.3f} {o.fun:8.4f} {dd:8.4f} {nw:7.4f}"
              f" {limit_D(A, 1):9.4f} {limit_D(A, 2):9.4f}", flush=True)
    print("# design parameters: beta and beta/(pi D/2), Kaiser (mu=1); beta for mu=0.5 and mu=0.8")
    for A in AS:
        D, b = fam[1.0].D(A); D5, b5 = fam[0.5].D(A); D8, b8 = fam[0.8].D(A)
        print(f"{A:5d}  Kaiser beta {b:8.4f} ratio {b/(np.pi*D/2):.4f}; mu=0.5 beta {b5:8.4f} ratio {b5/(np.pi*D5/2):.4f};"
              f" mu=0.8 beta {b8:8.4f}")
