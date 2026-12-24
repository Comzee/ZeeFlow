# SPDX-License-Identifier: MIT
"""Peak-constrained least squares (PCLS) Type I low-pass, solved exactly on a grid as a QP (topic 02, computed here).

Minimise the integral of (A - D)^2 over passband [0, wp] and stopband [ws, pi] (unit weights, transition free)
subject to |A - D| <= delta on a dense constraint grid of both bands (the QP of Adams 1991 / Selesnick-Lang-Burrus
1996, here solved as a least-distance program by NNLS instead of their multiple exchange; a first try with a naive
exchange without multiplier checks did not converge near the minimax end). Sweep delta from the minimax delta (PCLS = minimax) up to
infinity (PCLS = LS) at fixed N and band edges, and report peak and rms errors: the Adams-Sullivan tradeoff curve for
an audio-like half-band-centred low-pass. A Kaiser window design of the same length and edges is shown for context.
Usage: python3 pcls.py
"""
import sys
import numpy as np
from scipy.signal import firwin, freqz
import remez_bary as R


def basis(M, w):
    return np.cos(np.outer(w, np.arange(M + 1)))


def local_extrema(E, nb):
    """indices of local maxima of |E| within each band (band edges included); nb = first stopband index."""
    out = []
    for lo, hi in ((0, nb), (nb, len(E))):
        e = np.abs(E[lo:hi])
        idx = [0] if e[0] >= e[1] else []
        d = np.diff(e)
        idx += list(np.nonzero((d[:-1] > 0) & (d[1:] <= 0))[0] + 1)
        if e[-1] >= e[-2]:
            idx.append(len(e) - 1)
        out += [lo + i for i in idx]
    return np.array(sorted(set(out)))


def pcls(M, wp, ws, delta, ngrid=40, ncon=12):
    """Exact QP on a grid: min sum q W (A-D)^2 s.t. |A-D| <= delta at ncon*(M+1) constraint points per band pair.
    Solved as a least-distance program (Lawson & Hanson ch. 23) by NNLS: with Q = L L^T and u = L^T a - L^-1 b the
    problem is min |u| s.t. G u >= f; its solution is u = -r[:n]/r[n] where r is the NNLS residual of [G^T; f^T] w = e."""
    from scipy.optimize import nnls
    n1 = ngrid * (M + 1) // 2
    g = np.concatenate([np.linspace(0, wp, n1), np.linspace(ws, np.pi, n1)])
    D = np.concatenate([np.ones(n1), np.zeros(n1)])
    q = np.concatenate([np.full(n1, wp / (n1 - 1)), np.full(n1, (np.pi - ws) / (n1 - 1))])
    q[[0, n1 - 1, n1, -1]] /= 2
    C = basis(M, g)
    Q = C.T @ (q[:, None] * C)
    b = C.T @ (q * D)
    a_ls = np.linalg.solve(Q, b)
    if not np.isfinite(delta):
        return a_ls, g, D, n1, 0
    m1 = ncon * (M + 1) // 2
    gc = np.concatenate([np.linspace(0, wp, m1), np.linspace(ws, np.pi, m1)])
    Dc = np.concatenate([np.ones(m1), np.zeros(m1)])
    Cc = basis(M, gc)
    # constraints  Cc a <= Dc + delta  and  -Cc a <= -(Dc - delta)  ->  written as  Gm a >= hm
    Gm = np.vstack([-Cc, Cc])
    hm = np.concatenate([-(Dc + delta), Dc - delta])
    L = np.linalg.cholesky(Q)
    # a = L^-T (u + L^-1 b) ;  Gm a >= hm  ->  (Gm L^-T) u >= hm - Gm a_ls
    E = np.linalg.solve(L, Gm.T).T          # Gm L^-T
    f = hm - Gm @ a_ls
    n = M + 1
    Amat = np.vstack([E.T, f[None, :]])
    rhs = np.zeros(n + 1)
    rhs[n] = 1.0
    w, _ = nnls(Amat, rhs, maxiter=50 * Amat.shape[1])
    r = Amat @ w - rhs
    if abs(r[n]) < 1e-14:
        raise RuntimeError("infeasible")
    u = -r[:n] / r[n]
    a = a_ls + np.linalg.solve(L.T, u)
    return a, g, D, n1, int(np.count_nonzero(w))


def stats(A, g, D, n1, wp, ws):
    E = A - D
    pk_p = np.max(np.abs(E[:n1]))
    pk_s = np.max(np.abs(E[n1:]))
    rms_s = np.sqrt(np.trapezoid(E[n1:] ** 2, g[n1:]) / (np.pi - ws))
    rms_p = np.sqrt(np.trapezoid(E[:n1] ** 2, g[:n1]) / wp)
    db = lambda v: -20 * np.log10(v)
    return db(pk_p), db(pk_s), db(rms_p), db(rms_s)


def main():
    M = 200
    N = 2 * M + 1
    print("# PCLS tradeoff, N = 401, edges pi/2 -+ D*pi/N; columns in dB below 1 (larger = smaller error)")
    print("# D   design                    active  peak_pass  peak_stop  rms_pass  rms_stop")
    for Dt in (4.0, 6.0):
        dw = 2 * np.pi * Dt / N
        wp, ws = np.pi / 2 - dw / 2, np.pi / 2 + dw / 2
        h, dmm, emax, _ = R.remez_lp(M, wp, ws)
        # minimax coefficients -> cosine coefficients
        amm = np.concatenate([[h[M]], 2 * h[M + 1:]])
        n1 = 40 * (M + 1) // 2
        g = np.concatenate([np.linspace(0, wp, n1), np.linspace(ws, np.pi, n1)])
        D = np.concatenate([np.ones(n1), np.zeros(n1)])
        Bg = basis(M, g)
        print(f"{Dt:4.1f} minimax (Remez)             {'':5s}" +
              "".join(f"{v:10.2f}" for v in stats(Bg @ amm, g, D, n1, wp, ws)))
        for r_db in (0.1, 0.25, 0.5, 1, 2, 3, 6, 12, np.inf):
            dl = dmm * 10 ** (r_db / 20)
            a, g, D, n1, it = pcls(M, wp, ws, dl)
            name = "LS (no constraint)" if not np.isfinite(r_db) else f"PCLS delta = minimax +{r_db:g} dB"
            print(f"{Dt:4.1f} {name:28s} {it:5d}" + "".join(f"{v:10.2f}" for v in stats(basis(M, g) @ a, g, D, n1, wp, ws)))
        best = None
        for beta in np.arange(2, 16, 0.1):
            hk = firwin(N, np.pi / 2 / np.pi, window=("kaiser", beta), scale=False)
            ak = np.concatenate([[hk[M]], 2 * hk[M + 1:]])
            st = stats(Bg @ ak, g, D, n1, wp, ws)
            if best is None or min(st[0], st[1]) > min(best[1][0], best[1][1]):
                best = (beta, st)
        print(f"{Dt:4.1f} Kaiser best beta={best[0]:5.2f}       {'':5s}" + "".join(f"{v:10.2f}" for v in best[1]))
        sys.stdout.flush()


if __name__ == "__main__":
    main()
