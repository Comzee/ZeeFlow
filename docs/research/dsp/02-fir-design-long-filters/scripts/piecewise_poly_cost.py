# SPDX-License-Identifier: MIT
"""Piecewise-polynomial (accumulator) realisation of our Kaiser interpolators (topic 02, computed here, after lehto2009).
h[k] = E(k) sin(wc k), E(k) = w(k)/(pi k): E is fitted by M polynomials of degree L per side (Chebyshev nodes, near minimax),
|k| < T by separate taps.  Budget: the summed |tap error| stays under 10^(-A/20), so the stopband error does.
Part 1: smallest M(L+1); what it costs per output sample when only every 16th input is non-zero: the multiplications sit on the
sparse numerator and run at the input rate, the L+1 accumulators per rail run at the output rate and only add.
Rails: 2 (cos and sin of the shifted input), 1 when wc = pi/16.  Word length for exact (modulo 2^W) accumulators:
24 input bits + F, F = log2(sum over pieces of 2 l C(l, L) / budget): coefficient steps of 2^-F keep the error inside the budget.
Part 2: the kernel rebuilt from its pieces, stopband measured.  Part 3: accumulators in double, error against the exact answer.
Usage: python3 piecewise_poly_cost.py"""
import math
import numpy as np
from scipy.signal import oaconvolve
from c1_spec_lib import FS, L as LD, i0l, kai

PI = LD("3.14159265358979323846264338327950288")


def env(k, H, beta):
    r = k / LD(H)
    return i0l(LD(beta) * np.sqrt(np.maximum((1 - r) * (1 + r), 0))) / i0l(np.array([LD(beta)])) / (PI * k)


def nodes(a, b, n):
    return (LD(a) + b) / 2 + (LD(b) - a) / 2 * np.cos(PI * (np.arange(n, dtype=LD) + LD(0.5)) / n)


def basis(n, x):
    """values at x in [-1, 1] of the interpolant through n Chebyshev nodes, as a matrix"""
    t = np.cos(PI * (np.arange(n, dtype=LD) + LD(0.5)) / n)
    V = np.cos(np.arange(n)[:, None] * PI * (np.arange(n, dtype=LD) + LD(0.5)) / n) * LD(2) / n; V[0] /= 2
    X = np.cos(np.arange(n)[:, None] * np.arccos(np.clip(x, -1, 1)))
    return X.T @ V


XT = np.linspace(-1, 1, 41).astype(LD)


def pieces(H, beta, deg, T, bud):
    B = basis(deg + 1, XT); a = T; out = []
    while a < H:
        def err(b):
            f = env(np.concatenate([nodes(a, b, deg + 1), (LD(a) + b) / 2 + (LD(b) - a) / 2 * XT]), H, beta)
            return float(np.max(np.abs(B @ f[:deg + 1] - f[deg + 1:]))) * (b - a)
        lo, hi = a + 1, H
        if err(H) > bud:
            while hi - lo > max(1, lo // 200):
                m = (lo + hi) // 2
                lo, hi = (m, hi) if err(m) <= bud else (lo, m)
            hi = lo
        out.append((a, hi)); a = hi
        if len(out) > 200: return None
    return out


def best(H, beta, A):
    b = None
    for T in (32, 96):
        for deg in (2, 3, 4, 6, 8, 10):
            M = 12
            for _ in range(2):
                p = pieces(H, beta, deg, T, 10 ** (-A / 20) / (4 * M))
                if p is None: break
                M = len(p)
            if p is None: continue
            c = M * (deg + 1) + T
            if b is None or c < b[0]: b = (c, deg, T, p)
            tab.setdefault((H, A), {}).setdefault(deg, []).append((M * (deg + 1) + T, M))
    return b


tab = {}
print("# 1. pieces per side M, degree L, separate taps T per side; multiplications per output sample at x16")
keep = {}
for name, A, df, rails in (("C1", 260.0, 1033.0, 2), ("C1N", 260.0, 2066.0, 1), ("14.64 Hz width", 260.0, 14.64, 2), ("14.64 Hz width", 200.0, 14.64, 2)):
    D, beta = kai.D(A); H = int(D * FS / df) // 2
    c, deg, T, p = best(H, beta, A); M = len(p)
    bud = 10 ** (-A / 20)
    F = math.log2(sum(2 * (b - a) * math.comb(b - a, deg) for a, b in p) / bud)
    mul = rails * (M * (deg + 1) + T) / 16 + rails
    print(f"  {name:16s} {A:.0f} dB, {2*H+1:7d} taps: M = {M}, L = {deg}, T = {T}: {M*(deg+1)+T} coefficients; per output {mul:.1f} multiplications, "
          f"{rails*(deg+1)} accumulator additions of {24+F:.0f} bits; polyphase {2*H/16:.0f}")
    print("      best by degree (coefficients, M): " + "; ".join(f"L={d}: {min(v)[0]}, {min(v)[1]}" for d, v in sorted(tab[(H, A)].items())), flush=True)
    keep[name + str(A)] = (H, beta, deg, T, p)
print("# 2. stopband of the kernel rebuilt from its pieces")
for name, fc in (("C1260.0", 21533.5), ("C1N260.0", 22050.0), ("14.64 Hz width260.0", 21025.0)):
    H, beta, deg, T, p = keep[name]
    k = np.arange(1, H + 1).astype(LD); e = np.zeros(H + 1, LD); e[1:T] = env(k[:T - 1], H, beta)
    for a, b in p:
        kk = np.arange(a, b + (b == H)); n = nodes(a, b, deg + 1)
        e[kk] = basis(deg + 1, (2 * kk.astype(LD) - a - b) / (b - a)) @ env(n, H, beta)
    q = 2 * LD(fc) / LD(FS); ph = q * np.arange(H + 1); ph = ph - 2 * np.round(ph / 2)
    h = np.sin(PI * ph) * e; h[0] = q
    nf = 1 << (22 if H > 1e5 else 18); x = np.zeros(nf); x[:H + 1] = h; x[-H:] = h[:0:-1]
    R = np.fft.rfft(x).real; f = np.arange(len(R)) * FS / nf
    D = kai.D(260.0)[0]; w = D * FS / (2 * H + 1) / 2
    print(f"  {name}: stopband {20*np.log10(np.abs(R[f >= fc + w]).max()):.1f} dB, passband {20*np.log10(np.abs(R[f <= fc - w] - 1).max()):.1f} dB")
print("# 3. accumulators in double: (moving sum)^(L+1), numerator first, then L+1 running sums; error re output rms, dB")
rng = np.random.default_rng(1)
for ell, deg in ((1000, 2), (1000, 4), (100000, 2), (100000, 4)):
    n = 1 << 22
    x = rng.uniform(-1, 1, n)
    s = x.copy(); ref = x.copy()
    for _ in range(deg + 1):
        d = s.copy(); d[ell:] -= s[:-ell]; s = d
        ref = oaconvolve(ref, np.full(ell, 1.0 / ell))[:n]
    s /= float(ell) ** (deg + 1)
    for _ in range(deg + 1): s = np.cumsum(s)
    r = np.sqrt(np.mean(ref ** 2)); e = np.abs(s - ref)
    print(f"  piece length {ell:6d}, degree {deg}: after 0.1 / 1 / 5.9 s at 705.6 kHz "
          + " / ".join(f"{20*math.log10(max(e[int(t*FS)-2000:int(t*FS)].max(),1e-300)/r):7.1f}" for t in (0.1, 1.0, 5.94)), flush=True)
