# SPDX-License-Identifier: MIT
"""The peak-against-rms frontier at 100, 200 and 260 dB in extended precision (computed here).
Half-band-centred Type I low-pass, N = 4m-1 taps, edges pi/2 -+ pi D/N.  By symmetry (the problem is convex and its
optimum unique) the best design satisfies A(w) + A(pi-w) = 1, so only m unknowns and the stopband matter:
    E(phi) = 1/2 - sum_j c_j cos((2j-1) phi),  phi = pi - w in [0, phi_s],
minimise int E^2 subject to |E| <= delta: a QP solved by the Goldfarb-Idnani dual active-set method,
in 500-bit arithmetic (python-flint).  Also: minimax, least squares, and the windows Kaiser (mu=1), mu=0.5, DPSS-like
mu=0.8, each tuned to its best peak.   Usage: python3 pcls_mp.py [m]"""
import sys
import math
import numpy as np
from flint import arb, arb_mat, ctx
from scipy.special import ive
ctx.prec = 500
m = int(sys.argv[1]) if len(sys.argv) > 1 else 50
N = 4 * m - 1
pi = arb.pi()
mid = lambda x: arb(x.mid())
db = lambda x: -20 * math.log10(float(x))


def setup(D):
    ps = pi / 2 - pi * arb(D) / N
    S = [(k * ps).sin() / k if k else ps for k in range(0, 4 * m)]
    Q = arb_mat(m, m, [(S[abs(2 * i - 2 * j)] + S[2 * i + 2 * j + 2]) / 2 for i in range(m) for j in range(m)])
    b = arb_mat(m, 1, [S[2 * j + 1] / 2 for j in range(m)])
    G = 24 * m
    # grid: uniform plus refinement towards the band edge
    g = [ps * i / G for i in range(G + 1)]
    C = []
    for p in g:                                       # cos((2j-1)p) by recurrence on step 2p
        c1, c2 = p.cos(), 2 * (2 * p).cos()
        r = [c1, c2 * c1 - c1]
        for _ in range(m - 2):
            r.append(c2 * r[-1] - r[-2])
        C.append([mid(v) for v in r])
    C = arb_mat(C)
    return ps, Q, b, C


def ev(C, c):
    v = C * c
    return [mid(arb(0.5) - v[i, 0]) for i in range(v.nrows())]


def rms(c, Q, b, ps):
    e = ps / 4 - 2 * (b.transpose() * c)[0, 0] + (c.transpose() * (Q * c))[0, 0]
    return (e / ps).sqrt()


def extrema(E):
    a = [abs(e) for e in E]
    n = len(E)
    return [i for i in range(n) if (i == 0 or a[i] >= a[i - 1]) and (i == n - 1 or a[i] > a[i + 1])]


def prep(st):
    """Q^-1 C^T once, for the dual method below"""
    ps, Q, b, C = st
    return Q.solve(b), Q.solve(C.transpose())


def pcls(delta, st, pre):
    """Goldfarb-Idnani dual active-set QP: minimise int E^2 subject to s E(phi_i) <= delta at every grid point.
    Starts from least squares, adds the worst violated constraint, takes partial steps; finite and exact."""
    ps, Q, b, C = st
    cls, Y = pre
    c = cls
    if delta is None:
        return c, 0
    act, u = [], []                                   # (grid index, sign), multipliers >= 0
    dot = lambda i, k: sum((C[i, j] * Y[j, k] for j in range(m)), arb(0))
    tab = {}

    def g(i, k):
        if (i, k) not in tab:
            tab[(i, k)] = tab[(k, i)] = mid(dot(i, k))
        return tab[(i, k)]
    for it in range(4000):
        E = ev(C, c)
        r0 = [float(abs(e) / delta) for e in E]
        p = int(np.argmax(r0))
        if r0[p] <= 1 + 1e-10:
            return c, len(act)
        s = 1 if float(E[p] / delta) > 0 else -1
        up = arb(0)
        while True:
            k = len(act)
            if k:
                Mx = arb_mat([[arb(a[1] * e[1]) * g(a[0], e[0]) for e in act] for a in act])
                v = arb_mat(k, 1, [arb(a[1] * s) * g(a[0], p) for a in act])
                r = Mx.solve(v)
            z = arb_mat(m, 1, [mid(s * Y[j, p] - sum((arb(act[q][1]) * r[q, 0] * Y[j, act[q][0]] for q in range(k)), arb(0)))
                               for j in range(m)])
            zn = sum((s * C[p, j] * z[j, 0] for j in range(m)), arb(0))
            viol = s * (arb(0.5) - sum((C[p, j] * c[j, 0] for j in range(m)), arb(0))) - delta
            t2 = mid(viol / zn) if float(zn / g(p, p)) > 1e-60 else None
            t1, d = None, None
            for q in range(k):
                if float(r[q, 0].mid()) > 0 or r[q, 0].mid() > 0:
                    t = mid(u[q] / r[q, 0])
                    if t1 is None or t < t1:
                        t1, d = t, q
            full = t2 is not None and (t1 is None or t2 <= t1)
            t = t2 if full else t1
            assert t is not None, "infeasible"
            if t2 is not None:
                c = arb_mat(m, 1, [mid(c[j, 0] + t * z[j, 0]) for j in range(m)])
            u = [mid(u[q] - t * r[q, 0]) for q in range(k)]
            up = mid(up + t)
            if full:
                act.append((p, s)); u.append(up)
                break
            del act[d], u[d]
    return c, -1


def window(mu, beta):
    out = []
    M = arb(2 * m)
    for j in range(1, m + 1):
        x = (2 * j - 1) / M
        q = (1 - x * x).sqrt()
        w = q ** (arb(mu) - 1) * (arb(beta) * q).bessel_i(arb(mu) - 1) / arb(beta).bessel_i(arb(mu) - 1)
        out.append(mid(2 * w * (-1) ** (j + 1) / (pi * (2 * j - 1))))
    return arb_mat(m, 1, out)


def remez_peak(D):
    import subprocess, os
    exe = os.environ.get("SCRATCH", "/tmp") + "/remez_quad"
    o = subprocess.run([exe, str(2 * m - 1), repr(0.25 - D / N / 2), repr(0.25 + D / N / 2), "1", "32"],
                       capture_output=True, text=True).stdout
    return float(o.split("As=")[1].split()[0])


print(f"# N = {N}; peak = worst error of either band (dB), rms = rms error over each band (dB); larger is better")
for D in (6.4, 13.5, 17.8):
    st = setup(D)
    ps, Q, b, C = st
    pre = prep(st)
    A0 = remez_peak(D)
    print(f"## D = {D}: minimax peak {A0:.2f} dB (quad Remez)", flush=True)
    rows = []
    for name, off in (("PCLS +0.05 dB", 0.05), ("PCLS +0.25", 0.25), ("PCLS +1", 1.0), ("PCLS +2", 2.0), ("PCLS +3", 3.0),
                      ("PCLS +4.5", 4.5), ("PCLS +6", 6.0), ("PCLS +9", 9.0), ("PCLS +12", 12.0), ("least squares", None)):
        dl = None if off is None else arb(10) ** (arb(-(A0 - off)) / 20)
        c, k = pcls(dl, st, pre)
        E = ev(C, c)
        pk, r = max(float(abs(e)) for e in E), float(rms(c, Q, b, ps))
        rows.append((db(pk), db(r)))
        print(f"   {name:16s} active {k:3d}  peak {db(pk):8.2f}  rms {db(r):8.2f}", flush=True)
    for name, mu in (("Kaiser (mu=1)", 1.0), ("mu=0.8", 0.8), ("mu=0.5", 0.5)):
        best = None
        for be in np.linspace(0.94, 1.03, 37) * np.pi * D / 2:
            c = window(mu, float(be)); E = ev(C, c)
            pk = db(max(float(abs(e)) for e in E))
            if best is None or pk > best[0]:
                best = (pk, db(float(rms(c, Q, b, ps))), be)
        cf, k = pcls(arb(10) ** (arb(-best[0]) / 20), st, pre)
        fr = db(float(rms(cf, Q, b, ps)))
        print(f"   {name:16s} beta {best[2]:.3f}  peak {best[0]:8.2f}  rms {best[1]:8.2f}   best possible rms at that peak "
              f"{fr:8.2f} (gap {fr-best[1]:.2f} dB, active {k})", flush=True)
