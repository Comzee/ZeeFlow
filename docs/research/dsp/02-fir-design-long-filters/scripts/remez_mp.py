# SPDX-License-Identifier: MIT
"""Minimax low-pass by barycentric Remez in mpmath (40 digits), to test the minimax law above the ~185 dB reached in
double (topic 02, computed here).  Type I, N = 2M+1, delta_p = delta_s, cutoff pi/2, D = N*df/fs.
Usage: python3 remez_mp.py M D [D ...]"""
import sys
import mpmath as mp
import numpy as np

mp.mp.dps = 40
M = int(sys.argv[1])
Ds = [float(x) for x in sys.argv[2:]]


def bary_w(x):
    n = len(x)
    w = []
    for k in range(n):
        p = mp.mpf(1)
        for j in range(n):
            if j != k:
                p *= 2 * (x[k] - x[j])
        w.append(1 / p)
    return w


def bary_eval(xi, wi, ci, x):
    num = mp.mpf(0); den = mp.mpf(0)
    for xk, wk, ck in zip(xi, wi, ci):
        d = x - xk
        if d == 0:
            return ck
        t = wk / d
        num += t * ck; den += t
    return num / den


prev = None
for Dt in Ds:
    N = 2 * M + 1
    dw = 2 * mp.pi * Dt / N
    wp, ws = mp.pi / 2 - dw / 2, mp.pi / 2 + dw / 2
    dens = 16 * (M + 1)
    fp = float(wp / (wp + mp.pi - ws))
    n1 = int(dens * fp); n2 = dens - n1
    g = [wp * i / (n1 - 1) for i in range(n1)] + [ws + (mp.pi - ws) * i / (n2 - 1) for i in range(n2)]
    D = [mp.mpf(1)] * n1 + [mp.mpf(0)] * n2
    x = [mp.cos(t) for t in g]
    # init: extremals of a Kaiser design's error, computed in double (as in remez_bary.py)
    import remez_bary as RB
    from scipy.signal import firwin, freqz
    gd = np.array([float(t) for t in g])
    A_est = 14.36 * Dt + 7.95
    h0 = firwin(N, 0.5, window=("kaiser", 0.1102 * (A_est - 8.7) + 0.2), scale=False)
    _, Hg = freqz(h0, worN=gd)
    E0 = np.array([float(d) for d in D]) - np.real(Hg * np.exp(1j * gd * M))
    ext = [int(i) for i in RB.pick_extremals(E0, M + 2, n1)]
    if prev is not None and len(set(ext)) < len(ext):
        # continuation ("reference scaling"): map the previous design's reference into the new bands
        ext = []
        for band, t in prev:
            ext.append(int(round(t * (n1 - 1))) if band == 0 else n1 + int(round(t * (n2 - 1))))
    for it in range(40):
        if len(set(ext)) < len(ext):
            print(f'  it {it}: duplicate reference points ({len(ext)-len(set(ext))}); stopping', flush=True)
            break
        xe = [x[i] for i in ext]
        w = bary_w(xe)
        sg = [(-1) ** i for i in range(M + 2)]
        delta = mp.fsum(wk * D[i] for wk, i in zip(w, ext)) / mp.fsum(wk * s for wk, s in zip(w, sg))
        C = [D[i] - s * delta for i, s in zip(ext, sg)]
        xi, ci = xe[:-1], C[:-1]
        wi = bary_w(xi)
        E = [D[i] - bary_eval(xi, wi, ci, x[i]) for i in range(len(x))]
        emax = max(abs(e) for e in E)
        # new extremals: local extrema per band incl. edges, alternation, keep M+2 largest
        cand = []
        for lo, hi in ((0, n1), (n1, len(E))):
            for i in range(lo, hi):
                l = E[i - 1] if i > lo else None
                r = E[i + 1] if i < hi - 1 else None
                ok = (l is None or r is None) or (abs(E[i]) >= abs(l) and abs(E[i]) >= abs(r))
                if ok:
                    cand.append(i)
        out = [cand[0]]
        for i in cand[1:]:
            if mp.sign(E[i]) == mp.sign(E[out[-1]]):
                if abs(E[i]) > abs(E[out[-1]]):
                    out[-1] = i
            else:
                out.append(i)
        while len(out) > M + 2:
            if abs(E[out[0]]) < abs(E[out[-1]]):
                out.pop(0)
            else:
                out.pop()
        conv = (emax - abs(delta)) / abs(delta)
        if len(out) < M + 2:
            print(f"  it {it}: only {len(out)} alternating extrema (need {M+2}); cand {len(cand)}", flush=True)
        if len(out) < M + 2 or conv < mp.mpf("1e-6"):
            break
        ext = out
    prev = [(0, i / (n1 - 1)) if i < n1 else (1, (i - n1) / (n2 - 1)) for i in ext]
    A = -20 * mp.log10(abs(delta))
    print(f"N={N} D={Dt}: A={float(A):.2f} dB, delta={mp.nstr(abs(delta), 5)}, dense-grid emax/delta-1 = "
          f"{float(conv):.2e}, iterations {it+1}; law (A-14.5)/14.1 -> D={(float(A)-14.5)/14.1:.2f}; "
          f"Kaiser est (A-13)/14.6 -> {(float(A)-13)/14.6:.2f}", flush=True)
