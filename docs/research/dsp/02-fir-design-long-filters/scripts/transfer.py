# SPDX-License-Identifier: MIT
"""Design once at 10^3 taps, use at 10^4 or 10^6: the limit kernel of any isolated-edge design (computed here; optimal-design-methods.md s.9).
Any symmetric low-pass h with cutoff wc can be written  pi n h[n] = p(x) sin(wc n) + q(x) cos(wc n), x = n/(N/2): p is
the "window", q (odd in x) carries unequal ripple.  A design made at wc = pi/2 gives p on its odd taps and q on its even
ones.  Interpolating p and q (smooth, independent of N and wc in the large-N limit) builds the filter of any length and
cutoff at the same D and depth.  Demonstrated for weighted least squares (stopband weight W^2 >> passband weight), i.e. a
relaxed-passband design at 260 dB, which no window can express.
Usage: python3 transfer.py"""
import sys
import numpy as np
from flint import arb, arb_mat, ctx
ctx.prec = 400
pi = arb.pi()
L = np.longdouble
mid = lambda x: arb(x.mid())


def tol(x):
    s = x.mid().str(30, radius=False)
    return L(s)


def wls(M, D, W):
    """weighted LS, cutoff pi/2, energy weight 1 in the passband and W^2 in the stopband"""
    N = 2 * M + 1
    wp, ws = pi / 2 - pi * arb(D) / N, pi / 2 + pi * arb(D) / N
    I = lambda a, b, k: ((k * b).sin() - (k * a).sin()) / k if k else b - a
    Ip = [I(arb(0), wp, k) for k in range(2 * M + 1)]; Is = [I(ws, pi, k) for k in range(2 * M + 1)]
    J = [Ip[k] + arb(W) ** 2 * Is[k] for k in range(2 * M + 1)]
    n = M + 1
    Q = arb_mat(n, n, [(J[abs(i - j)] + J[i + j]) / 2 for i in range(n) for j in range(n)])
    a = Q.solve(arb_mat(n, 1, Ip[:n]))
    return np.array([tol(a[0, 0])] + [tol(a[k, 0]) / 2 for k in range(1, n)], dtype=L)


def lagr(xs, ys, x, deg=17):
    """local Lagrange interpolation of degree deg on the uniform grid xs, in 80-bit"""
    h = xs[1] - xs[0]
    k = np.clip(np.floor((x - xs[0]) / h).astype(int) - deg // 2, 0, len(xs) - deg - 1)
    t = (x - xs[k]) / h
    out = np.zeros(len(x), L)
    for j in range(deg + 1):
        l = np.ones(len(x), L)
        for m in range(deg + 1):
            if m != j:
                l *= (t - m) / L(j - m)
        out += l * ys[k + j]
    return out


def edge(h, fs, fc, nf):
    """peak pass and stop errors as a function of the distance from fc; h symmetric, returns H real, f"""
    N = len(h); H = np.fft.rfft(np.concatenate([h[N // 2:], np.zeros(nf - N), h[:N // 2]])).real
    return np.arange(len(H)) * fs / nf, H


PI = L("3.14159265358979323846264338327950288")
M0 = 300
for D, W in ((13.0, 1e6), (14.0, 1e6), (17.8, 1.0)):
    a = wls(M0, D, W)
    n = np.arange(M0 + 1)
    N0 = 2 * M0 + 1
    p = np.zeros(M0 + 1, L); q = np.zeros(M0 + 1, L)
    p[1::2] = PI * n[1::2] * a[1::2] * (1 - 2 * ((n[1::2] - 1) // 2 % 2))
    q[2::2] = PI * n[2::2] * a[2::2] * (1 - 2 * (n[2::2] // 2 % 2))
    c0 = a[0]                                      # centre tap = 1/2 + slope of q at 0
    xo, xe = L(2) * n[1::2] / N0, L(2) * n[0::2] / N0
    # even/odd extension through 0 so that the interpolation is central there
    xo2 = np.concatenate([-xo[::-1], xo]); po2 = np.concatenate([p[1::2][::-1], p[1::2]])
    xe2 = np.concatenate([-xe[:0:-1], xe]); qe2 = np.concatenate([-q[0::2][:0:-1], q[0::2]])

    def build(N, fc):
        M = N // 2
        k = np.arange(1, M + 1).astype(L)
        x = 2 * k / N
        P, Qx = lagr(xo2, po2, x), lagr(xe2, qe2, x)
        ph = L(2) * L(fc) * k; ph = ph - 2 * np.round(ph / 2)
        t = (P * np.sin(PI * ph) + Qx * np.cos(PI * ph)) / (PI * k)
        dq = lagr(xe2, qe2, np.array([L(1e-3)]))[0] / L(1e-3)
        t0 = 2 * L(fc) * lagr(xo2, po2, np.array([L(0)]))[0] + dq * 2 / (N * PI)
        return np.concatenate([t[::-1], [t0], t]).astype(float)

    def report(tag, h, fs, fc, nf):
        N = len(h)
        f, H = edge(h, fs, fc, nf)
        bn = fs / N
        ps, ss = f <= fc - D / 2 * bn, f >= fc + D / 2 * bn
        ep, es = np.abs(H[ps] - 1), np.abs(H[ss])
        print(f"  {tag:34s} N={N:8d} D={D}: pass peak {-20*np.log10(ep.max()):7.2f} dB, stop peak {-20*np.log10(es.max()):7.2f} dB,"
              f" stop rms {-10*np.log10(np.mean(es**2)):7.2f}, transition {D*bn:9.3f} Hz", flush=True)
    print(f"# weighted LS, D = {D}, stopband/passband amplitude weight {W:g}")
    h0 = np.concatenate([a[:0:-1], a]).astype(float)
    report("designed directly, fc = fs/4", h0, 1.0, 0.25, 1 << 18)
    report("transferred, C1's place", build(int(np.ceil(D * 705600 / 1033)) | 1, 21533.5 / 705600), 705600.0, 21533.5, 1 << 21)
    report("transferred to a million taps", build(1048559, 21025 / 705600), 705600.0, 21025.0, 1 << 23)
