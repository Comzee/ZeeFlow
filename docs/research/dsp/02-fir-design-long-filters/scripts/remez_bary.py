# SPDX-License-Identifier: MIT
"""Minimax (equiripple) Type I low-pass by a barycentric Remez exchange in double precision (topic 02, computed here).

Purpose: the transition factor D = N*df/fs that the best possible (minimax, delta_p = delta_s) filter needs for a
given attenuation A, to compare with windowed sincs (winlaw.py) and to bound what a million-tap filter
could do.  A(w) = sum_{k=0}^{M} a_k cos(k w), N = 2M+1 taps.  Barycentric Lagrange form as in Parks-McClellan
(1972) and Filip (2016); extremals initialised from a Kaiser design's error (Filip's advice); weights 1.

Usage: python3 remez_bary.py            (scan of N and transition widths, prints D and A)
"""
import sys
import numpy as np
from scipy.signal import firwin, freqz


def bary_weights(x):
    # b_k = 1 / prod_{j!=k} (x_k - x_j), computed in log form with sign, normalised to max |b| = 1
    n = len(x)
    lg = np.zeros(n)
    sg = np.ones(n)
    for k in range(n):
        d = x[k] - np.delete(x, k)
        lg[k] = -np.sum(np.log(np.abs(d)))
        sg[k] = np.prod(np.sign(d))
    lg -= lg.max()
    return sg * np.exp(lg)


def remez_lp(M, wp, ws, density=24, maxit=60, tol=1e-7, verbose=False, K=1.0):
    """K = stopband weight / passband weight = delta_p / delta_s."""
    nb = density * (M + 1)
    fp = wp / (wp + np.pi - ws)
    n1 = max(int(nb * fp), 8)
    n2 = max(nb - n1, 8)
    g = np.concatenate([np.linspace(0, wp, n1), np.linspace(ws, np.pi, n2)])
    D = np.concatenate([np.ones(n1), np.zeros(n2)])
    Wt = np.concatenate([np.ones(n1), K * np.ones(n2)])
    x = np.cos(g)
    # initial extremals from a Kaiser-windowed sinc of the same length
    N = 2 * M + 1
    A_est = 14.36 * N * (ws - wp) / (2 * np.pi) + 7.95
    beta = 0.1102 * (A_est - 8.7) + 0.2 if A_est > 50 else 4.0
    h = firwin(N, (wp + ws) / 2 / np.pi, window=("kaiser", beta), scale=False)
    _, Hg = freqz(h, worN=g)
    E = Wt * (D - np.real(Hg * np.exp(1j * g * M)))
    ext = pick_extremals(E, M + 2, n1)
    delta = 0
    for it in range(maxit):
        xe = x[ext]
        b = bary_weights(xe)
        sgn = (-1.0) ** np.arange(M + 2)
        delta = np.sum(b * D[ext]) / np.sum(b * sgn / Wt[ext])
        C = D[ext] - sgn * delta / Wt[ext]
        # barycentric interpolation through the first M+1 points
        xi = xe[:-1]
        bi = bary_weights(xi)
        Ci = C[:-1]
        Ag = bary_eval(xi, bi, Ci, x)
        E = Wt * (D - Ag)
        emax = np.max(np.abs(E))
        if verbose:
            print(it, delta, emax)
        newext = pick_extremals(E, M + 2, n1)
        if (emax - abs(delta)) / abs(delta) < tol:
            break
        ext = newext
    # coefficients from the final interpolant on a cosine grid (DCT of samples)
    K = 4 * (M + 1)
    th = np.pi * (np.arange(K) + 0.5) / K
    Av = bary_eval(xi, bi, Ci, np.cos(th))
    a = np.array([2.0 / K * np.sum(Av * np.cos(k * th)) for k in range(M + 1)])
    a[0] /= 2
    hfull = np.concatenate([a[:0:-1] / 2, [a[0]], a[1:] / 2])
    return hfull, abs(delta), emax, it


def bary_eval(xi, bi, Ci, x):
    d = x[:, None] - xi[None, :]
    hit = np.abs(d) < 1e-15
    d[hit] = 1e-15
    t = bi[None, :] / d
    out = (t @ Ci) / t.sum(axis=1)
    rows, cols = np.nonzero(hit)
    out[rows] = Ci[cols]
    return out


def pick_extremals(E, need, n1):
    # local extrema within each band, including band edges
    idx = []
    for lo, hi in ((0, n1), (n1, len(E))):
        e = E[lo:hi]
        for i in range(len(e)):
            l = e[i - 1] if i > 0 else -np.inf * np.sign(e[i])
            r = e[i + 1] if i < len(e) - 1 else -np.inf * np.sign(e[i])
            if (e[i] >= 0 and e[i] >= l and e[i] >= r) or (e[i] < 0 and e[i] <= l and e[i] <= r):
                if i == 0 or i == len(e) - 1 or abs(e[i]) > 0:
                    idx.append(lo + i)
    idx = np.array(sorted(set(idx)))
    # merge same-sign neighbours keeping the larger
    out = [idx[0]]
    for i in idx[1:]:
        if np.sign(E[i]) == np.sign(E[out[-1]]):
            if abs(E[i]) > abs(E[out[-1]]):
                out[-1] = i
        else:
            out.append(i)
    out = list(out)
    while len(out) > need:
        # drop the smaller of the two ends, or the smallest adjacent pair
        if abs(E[out[0]]) < abs(E[out[-1]]):
            out.pop(0)
        else:
            out.pop()
    while len(out) < need:  # should not happen near convergence; pad by splitting
        out.append(out[-1])
    return np.array(out)


def weighted_scan():
    print("# weighted minimax: delta_p = K*delta_s.  N=801.  A_s=-20log10 delta_s, A_p=-20log10 delta_p")
    print("#  D     K       A_s     A_p    Kaiser-est D from (A_s+A_p)/2   ratio D/that")
    M = 400
    N = 2 * M + 1
    for Dt in (6, 8, 10, 12):
        for K in (1.0, 1e2, 1e4, 1e6):
            dw = 2 * np.pi * Dt / N
            wp, ws = np.pi / 2 - dw / 2, np.pi / 2 + dw / 2
            try:
                h, d, emax, it = remez_lp(M, wp, ws, K=K)
            except Exception as e:
                print(f"{Dt:4d} {K:7.0e}  Remez failed in double precision ({type(e).__name__})")
                continue
            As = -20 * np.log10(d / K)
            Ap = -20 * np.log10(d)
            est = ((As + Ap) / 2 - 13) / 14.6
            print(f"{Dt:4d} {K:7.0e} {As:8.2f} {Ap:8.2f} {est:10.2f} {Dt/est:8.3f}  it={it}")
            sys.stdout.flush()


def ls_scan():
    from scipy.signal import firls
    print("# least squares (firls, unit weights): peak error A_peak and the D a minimax/Kaiser needs for it. N=801")
    N = 801
    for Dt in (4, 6, 8, 10, 12):
        dw = Dt / N  # in cycles/sample * 2 -> firls uses fs=2 normalisation
        fp, fs_ = 0.5 - Dt / N, 0.5 + Dt / N
        h = firls(N, [0, fp, fs_, 1], [1, 1, 0, 0])
        wv = np.concatenate([np.linspace(0, fp * np.pi, 40 * N), np.linspace(fs_ * np.pi, np.pi, 40 * N)])
        _, H = freqz(h, worN=wv)
        Hr = np.abs(H)
        ep = np.max(np.abs(Hr[:40 * N] - 1))
        es = np.max(Hr[40 * N:])
        print(f"  D={Dt:3d}: LS peak passband err {-20*np.log10(ep):7.2f} dB, peak stopband {-20*np.log10(es):7.2f} dB,"
              f" rms stopband {-10*np.log10(np.mean(Hr[40*N:]**2)):7.2f} dB")
        sys.stdout.flush()


if __name__ == "__main__" and len(sys.argv) > 1 and sys.argv[1] == "weighted":
    weighted_scan()
    ls_scan()
    sys.exit(0)

if __name__ == "__main__":
    print("# minimax Type I low-pass, delta_p = delta_s; D = N*df/fs; A = -20log10(delta)")
    print("#    N     D_target   A(dB)   D_kaiser_formula(A)  check_emax_dense  iters")
    for M in (200, 400, 800):
        N = 2 * M + 1
        for Dt in (4, 6, 8, 10, 12, 14, 16, 18):
            dw = 2 * np.pi * Dt / N
            wc = np.pi / 2
            wp, ws = wc - dw / 2, wc + dw / 2
            try:
                h, d, emax, it = remez_lp(M, wp, ws)
            except Exception as e:
                print(N, Dt, "fail", e)
                continue
            # dense verification
            wv = np.concatenate([np.linspace(0, wp, 40 * N), np.linspace(ws, np.pi, 40 * N)])
            _, H = freqz(h, worN=wv)
            Hr = np.abs(H)
            err = np.max(np.abs(np.concatenate([Hr[:40 * N] - 1, Hr[40 * N:]])))
            A = -20 * np.log10(d)
            print(f"{N:6d} {Dt:8.2f} {A:8.2f} {(A - 7.95) / 14.36:10.2f} {err:12.3e} {it:4d}")
            sys.stdout.flush()
