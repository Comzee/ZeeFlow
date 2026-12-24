# SPDX-License-Identifier: MIT
"""Eigenfilters against least squares, minimax and Kaiser, and what the conditioning depends on (computed here, 500-bit arithmetic).  Type I low-pass A(w) = sum_{k<=M} b_k cos kw, edges pi/2 -+ pi D/N.
Eigenfilter (Vaidyanathan-Nguyen 1987): minimise b^T P b / b^T b, P = alpha P_stop + (1-alpha) P_pass,
P_stop = int_stop c c^T, P_pass = int_pass (1-c)(1-c)^T (reference frequency 0); scaled to A(0) = 1.
Usage: python3 eigen_ls.py"""
import sys
import math
from flint import arb, arb_mat, ctx
ctx.prec = 500
pi = arb.pi()
mid = lambda x: arb(x.mid())
db = lambda x: -20 * math.log10(abs(float(x)))


def ints(a, b, n):
    return [((k * b).sin() - (k * a).sin()) / k if k else b - a for k in range(n)]


def run(M, D, alpha=0.5):
    N = 2 * M + 1
    wp, ws = pi / 2 - pi * arb(D) / N, pi / 2 + pi * arb(D) / N
    Ip, Is = ints(arb(0), wp, 2 * M + 1), ints(ws, pi, 2 * M + 1)
    n = M + 1
    cc = lambda I, i, j: (I[abs(i - j)] + I[i + j]) / 2
    Ps = arb_mat(n, n, [cc(Is, i, j) for i in range(n) for j in range(n)])
    Pp = arb_mat(n, n, [Ip[0] - Ip[i] - Ip[j] + cc(Ip, i, j) for i in range(n) for j in range(n)])
    P = arb_mat(n, n, [arb(alpha) * Ps[i, j] + (1 - arb(alpha)) * Pp[i, j] for i in range(n) for j in range(n)])
    # inverse iteration
    v = arb_mat(n, 1, [arb(1) / (i + 1) for i in range(n)])
    inv = P.inv()
    for _ in range(12):
        v = inv * v
        s = sum((v[i, 0] * v[i, 0] for i in range(n)), arb(0)).sqrt()
        v = arb_mat(n, 1, [mid(v[i, 0] / s) for i in range(n)])
    lam = (v.transpose() * (P * v))[0, 0]
    g = sum((v[i, 0] for i in range(n)), arb(0))
    be = arb_mat(n, 1, [mid(v[i, 0] / g) for i in range(n)])
    Q = arb_mat(n, n, [cc(Is, i, j) + cc(Ip, i, j) for i in range(n) for j in range(n)])
    bl = Q.solve(arb_mat(n, 1, [Ip[i] for i in range(n)]))
    # smallest eigenvalue of the LS matrix Q by inverse iteration
    q = arb_mat(n, 1, [arb((-1) ** (i // 2)) if i % 2 == 0 else arb(0) for i in range(n)]); Qi = Q.inv()
    for _ in range(12):
        q = Qi * q
        s = sum((q[i, 0] * q[i, 0] for i in range(n)), arb(0)).sqrt()
        q = arb_mat(n, 1, [mid(q[i, 0] / s) for i in range(n)])
    lq = (q.transpose() * (Q * q))[0, 0]

    def stat(b):
        G = 12 * M
        pk = [0.0, 0.0]; e2 = [0.0, 0.0]
        for band, (lo, hi, d) in enumerate(((arb(0), wp, 1), (ws, pi, 0))):
            rows = []
            for i in range(G + 1):
                w = lo + (hi - lo) * i / G
                c = 2 * w.cos(); r = [arb(1), w.cos()]
                for _ in range(M - 1):
                    r.append(mid(c * r[-1] - r[-2]))
                rows.append(r)
            y = arb_mat(rows) * b
            for i in range(G + 1):
                e = abs(float(y[i, 0] - d)); pk[band] = max(pk[band], e); e2[band] += e * e / (G + 1)
        return [db(pk[0]), db(pk[1]), db(math.sqrt(e2[0])), db(math.sqrt(e2[1]))]
    return stat(be), stat(bl), float(lam), float(lq)


print("#  N    D   | eigenfilter: peak pass/stop, rms pass/stop | least squares: same | lambda_min(P)  lambda_min(Q)")
for M, D in ((50, 6.0), (100, 6.0), (100, 13.5), (150, 13.5), (100, 17.8)):
    e, l, lam, lq = run(M, D)
    print(f"{2*M+1:5d} {D:5.1f} | " + " ".join(f"{v:7.2f}" for v in e) + " | " + " ".join(f"{v:7.2f}" for v in l)
          + f" | {lam:.2e}  {lq:.2e}", flush=True)
print("# alpha (stopband weight) as the eigenfilter's only trade: N = 201, D = 13.5")
for al in (0.01, 0.5, 0.99, 0.9999):
    e, _, lam, _ = run(100, 13.5, al)
    print(f"   alpha {al:g}: " + " ".join(f"{v:7.2f}" for v in e), flush=True)
