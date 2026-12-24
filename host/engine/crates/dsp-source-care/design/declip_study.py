# SPDX-License-Identifier: MIT
"""Which declipper? Autoregressive interpolation with the one-sided constraint against A-SPADE, on clipped test music.

usage: declip_study.py KIND[,KIND..]   prints, per source and drive: share of samples clipped, error on the clipped
samples before (the clipped file) and after each method, in dB relative to the true signal on those samples.
SOURCE: A-SPADE: public | Kitic, Bertin, Gribonval 2015, arXiv 1506.01830; Zaviska et al. 2021, arXiv 2007.07663, Alg. 2
SOURCE: AR interpolation: public | Janssen, Veldhuis, Vries 1986, as cited in Zaviska et al. 2021, section K
"""
import sys, time
import numpy as np
import corpus as c
from scipy.linalg import solve_toeplitz, cho_factor, cho_solve


def runs(mask):
    d = np.diff(np.concatenate([[0], mask.astype(int), [0]]))
    return np.flatnonzero(d == 1), np.flatnonzero(d == -1)


def ar_fill(y, miss, sign, ceil, order=40, rounds=3):
    """Least-squares AR interpolation of y[miss], constrained to |x| >= ceil on the clipped side."""
    x = y.copy()
    n = len(x)
    idx = np.flatnonzero(miss)
    w = np.hanning(n + 2)[1:-1]
    for _ in range(rounds):
        v = x * w
        r = np.array([np.dot(v[: n - k], v[k:]) for k in range(order + 1)])
        r[0] *= 1 + 1e-9
        r[0] += 1e-14
        a = np.concatenate([[1.0], -solve_toeplitz(r[:-1], r[1:])])
        b = np.array([np.dot(a[: order + 1 - k], a[k:]) for k in range(order + 1)])     # B = A'A away from the ends
        free = np.ones(len(idx), bool)
        for _ in range(4):
            u = idx[free]
            if len(u) == 0:
                break
            D = np.abs(u[:, None] - u[None, :])
            B = np.where(D <= order, b[np.minimum(D, order)], 0.0)
            z = x.copy()
            z[u] = 0
            pad = np.concatenate([np.zeros(order), z, np.zeros(order)])
            rhs = -np.array([np.dot(np.concatenate([b[:0:-1], b]), pad[i: i + 2 * order + 1]) for i in u])
            s = cho_solve(cho_factor(B + 1e-12 * b[0] * np.eye(len(u))), rhs)
            x[u] = s
            bad = s * sign[u] < ceil
            if not bad.any():
                break
            k = np.flatnonzero(free)[bad]
            x[idx[k]] = sign[idx[k]] * ceil
            free[k] = False
    return x


def aspade(y, miss, sign, ceil, red=2, s=1, eps=0.1, maxit=250):
    n = len(y)
    m = red * n
    up = miss & (sign > 0)
    dn = miss & (sign < 0)
    x = y.copy()
    z = np.fft.rfft(x, m, norm="ortho")
    u = np.zeros_like(z)
    k = s
    for i in range(maxit):
        t = np.fft.rfft(x, m, norm="ortho") + u
        a = np.abs(t)
        zb = np.where(a >= np.partition(a, -k)[-k], t, 0) if k < len(a) else t
        v = np.fft.irfft(zb - u, m, norm="ortho")[:n]
        x = np.where(miss, v, y)
        x[up] = np.maximum(x[up], ceil)
        x[dn] = np.minimum(x[dn], -ceil)
        ax = np.fft.rfft(x, m, norm="ortho")
        if np.linalg.norm(ax - zb) <= eps * np.linalg.norm(ax) * 0.01 + 1e-9:
            break
        u = u + ax - zb
        k += s
    return x


def process(y, ceil, method, frame, hop):
    n = len(y)
    miss = np.abs(y) >= ceil * (1 - 1e-9)
    sign = np.sign(y)
    win = np.hanning(frame + 1)[:-1]
    out = np.zeros(n)
    nor = np.zeros(n)
    for a in range(0, n - frame + 1, hop):
        m = miss[a:a + frame]
        if m.any():
            f = method(y[a:a + frame], m, sign[a:a + frame], ceil)
            out[a:a + frame] += win * f
            nor[a:a + frame] += win
    r = np.where(nor > 1e-9, out / np.maximum(nor, 1e-9), y)
    return np.where(miss, r, y), miss


if __name__ == "__main__":
    taps = c.converters()["sharp_full_src"]
    for kind in sys.argv[1].split(","):
        x = c.to_44k1(c.cached(kind, 0)[: c.HI * 12], taps)[44100 * 4: 44100 * 8]
        x = x / np.max(np.abs(x)) * 0.97
        for drive in (3.0, 6.0):
            t = x * 10 ** (drive / 20)
            y = np.clip(t, -0.97, 0.97)
            line = f"{kind:10s} +{drive:.0f} dB"
            for name, m, fr, hop in (("ar32", lambda *q: ar_fill(*q, order=32), 1024, 512), ("ar64", lambda *q: ar_fill(*q, order=64), 1024, 512), ("ar64/2048", lambda *q: ar_fill(*q, order=64), 2048, 1024), ("a-spade", aspade, 2048, 512)):
                t0 = time.time()
                z, miss = process(y, 0.97, m, fr, hop)
                e = lambda q: 10 * np.log10(np.sum((q - t)[miss] ** 2) / np.sum(t[miss] ** 2))
                if name == "ar32":
                    line += f"  clipped {100 * miss.mean():5.2f} %  before {e(y):6.1f}"
                line += f"  {name} {e(z):6.1f} ({time.time() - t0:.1f}s)"
            print(line, flush=True)
