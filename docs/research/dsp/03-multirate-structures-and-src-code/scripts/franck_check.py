#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""franck_check.py: farrow_design.py against A. Franck's thesis (TU Ilmenau 2011), and the cost split.
 1 the same design rule at his band edge (0.75 pi): kernels alone against his Oversampling+OIB / joint / upper-bound figures
 2 odd numbers of pieces (his parity rule: pieces - 1 and the degree should have the same parity), which farrow_design.py never tried
 3 images of 20-22.05 kHz content, which the design leaves free
 4 cheapest split between a fixed xL stage and the kernel, 44.1k in, ratio near 1, one channel
Multiplies count the coefficient symmetry AND Horner's M steps. Run: python3 franck_check.py > franck_check.out
"""
import numpy as np
from math import ceil
X, WQ = np.polynomial.legendre.leggauss(200); db = lambda v: 20 * np.log10(np.max(np.abs(v)) + 1e-300)
def basis(N, M, f):
    """even kernel of N unit pieces, powers of the local variable x in [-1,1]; for odd N the centre piece has even powers only"""
    c = []
    if N % 2:
        C = np.cos(np.pi * np.outer(f, X)); c += [C @ (WQ / 2 * X ** m) for m in range(0, M + 1, 2)]
        starts = [s + .5 for s in range(N // 2)]
    else: starts = range(N // 2)
    for s in starts:
        C = np.cos(2 * np.pi * np.outer(f, s + (X + 1) / 2)); c += [C @ (WQ * X ** m) for m in range(M + 1)]
    return np.stack(c, 1)
def mults(N, M): return (M + 1) * N // 2 + M if N % 2 == 0 else sum((N + 1) // 2 if m % 2 == 0 else N // 2 for m in range(M + 1)) + M
def design(N, M, b, MB=12, wp=1e-2, it=60, n=50):
    p = b * np.sin(np.linspace(0, np.pi / 2, n)); s = np.concatenate([m + b * np.cos(np.linspace(np.pi, 0, n)) for m in range(1, MB + 1)])
    A = np.vstack([basis(N, M, p), basis(N, M, s)]); d = np.r_[np.ones(n), np.zeros(len(s))]; w = np.r_[np.full(n, wp), np.ones(len(s))]
    lam = np.ones(len(d)) / len(d); best = (9e9, None)
    for _ in range(it):
        W = w * np.sqrt(lam); c = np.linalg.lstsq(A * W[:, None], d * W, rcond=1e-15)[0]; e = np.abs(A @ c - d) * w
        if e.max() < best[0]: best = (e.max(), c)
        lam = np.maximum(lam * e / (lam @ e), 1e-9 / len(lam))
    return best[1]
def net(N, M, c, b, MB=30):
    """worst image re the pass-band gain at the same input frequency: what is left once the fixed stage has flattened the band"""
    o = np.linspace(0, b, 60); P = np.abs(basis(N, M, o) @ c); return max(db(basis(N, M, np.abs(k + s * o)) @ c / P) for k in range(1, MB + 1) for s in (-1, 1))
def loose(N, M, b, droop=.3, it=40):
    """his OIB rule: maximise image rejection, let the pass band sag by up to `droop`; gain 1 at DC; best net rejection over a few weights"""
    best = (9e9, None)
    for wp in (1e-2, 1e-3, 1e-4, 1e-5, 1e-6, 1e-7, 1e-8, 1e-9, 1e-10, 1e-11):
        c = design(N, M, b, wp=wp, it=it); c = c / (basis(N, M, np.array([0.])) @ c)[0]
        if np.max(np.abs(basis(N, M, np.linspace(0, b, 40)) @ c - 1)) > droop: break
        q = net(N, M, c, b)
        if q < best[0]: best = (q, c)
    return best[1] if best[1] is not None else c
def images(N, M, c, lo, hi, MB=30):
    o = np.linspace(lo, hi, 60); f = np.concatenate([np.r_[m - o, m + o] for m in range(1, MB + 1)]); return db(basis(N, M, f) @ c)
print("1 band edge 0.75 pi, worst image of the band (dB); Franck: Nint, OIB fixed kernel with his longest prefilter / upper bound of the joint design")
for L, N, his in ((4, 4, "95.7 / 97.7"), (4, 5, "124.0 / 129.3"), (4, 6, "146.3 / 157.2"), (2, 6, "115.1 / 126.6"), (3, 6, "134.4 / 145.4")):
    b = .75 / (2 * L); c = design(N, N - 1, b); l = loose(N, N - 1, b); print(f"   L={L} pieces {N} degree {N-1}: passband held to 100x the image error (farrow_design.py) {images(N, N-1, c, 0, b):7.1f}, passband free, net {net(N, N-1, l, b):7.1f} (droop {20*np.log10(abs((basis(N,N-1,np.array([b]))@l)[0])):+.2f} dB)   Franck {his}")
print("2 passband free, made good in the fixed stage (net rejection); band 0-20 kHz at K x 44.1 kHz: worst image / passband deviation at the edge (dB)")
R = {}
for K in (2, 4, 8, 16):
    b = 20 / (44.1 * K)
    for N in range(3, 17):
        for M in range(2, 10):
            if M > N or N > 12 or M > 8 or M < N // 2 - 1: continue
            c = loose(N, M, b); R[K, N, M] = (net(N, M, c, b), 20 * np.log10(abs((basis(N, M, np.array([b])) @ c)[0])), c)
for N, M in ((4, 3), (5, 4), (6, 5), (7, 6), (8, 7), (6, 4), (7, 4), (7, 5), (8, 5), (9, 6), (10, 5)):
    print(f"   {N:2d} pieces, degree {M}, {mults(N, M):2d} multiplies: " + " | ".join(f"K={K} {R[K,N,M][0]:7.1f} / {R[K,N,M][1]:+.2f}" for K in (2, 4, 8, 16)))
for K in (4, 8):
    print(f"   K={K}, net rejection by degree 2..8:")
    for N in range(4, 11): print(f"      {N:2d} pieces: " + " ".join(f"{R[K,N,M][0]:7.1f}" if (K, N, M) in R else "      -" for M in range(2, 9)))
print("   largest pass-band deviation anywhere in the band, not only at 20 kHz (dB), K = 4, 8, 16:")
for N, M in ((4, 3), (5, 4), (6, 5), (7, 6)): print(f"      {N} pieces, degree {M}: " + " ".join(f"{20*np.log10(1+np.max(np.abs(basis(N, M, np.linspace(0, 20/(44.1*K), 80)) @ R[K,N,M][2] - 1))):.2f}" for K in (4, 8, 16)))
print("3 the same kernels, worst image of content at 20-22.05 kHz (dB)")
for N, M in ((4, 3), (5, 4), (6, 5), (7, 6)): print(f"   {N:2d} pieces, degree {M}: " + " | ".join(f"K={K} {images(N, M, R[K,N,M][2], 20/(44.1*K), .5/K):7.1f}" for K in (2, 4, 8, 16)))
print("4 multiplies per output, 44.1k, 0-20 kHz, one output per input; fixed stage by the equiripple length rule (his eq. 6.4), passband ripple 1e-4")
dw = (24.1 - 20) / 44.1
FL = {}                              # flat kernels for an untouched half-band: pass-band deviation at most 1e-4 (0.001 dB) anywhere in 0-20 kHz
for N in range(7, 17):
    for M in range(4, 9):
        b = 20 / 88.2; q = 0
        for wp in (1e-2, 1e-3, 1e-4, 1e-5):
            c = design(N, M, b, wp=wp); c = c / (basis(N, M, np.array([0.])) @ c)[0]
            if np.max(np.abs(basis(N, M, np.linspace(0, b, 60)) @ c - 1)) <= 1e-4: q = min(q, images(N, M, c, 0, b))
        FL[N, M] = q
for A in (120, 144, 170):
    T = ceil(((A + 80) / 2 - 13) / (14.6 * dw)); H = ceil((A - 13) / (14.6 * dw))
    print(f"   {A} dB: {T} taps per phase; half-band x2 has one trivial phase and one symmetric phase of {H} taps = {ceil(H/2)} multiplies")
    flat = min((mults(n, m), n, m) for (n, m), v in FL.items() if v <= -A) if any(v <= -A for v in FL.values()) else None
    print(f"      half-band x2 left untouched (kernel must be flat): " + (f"kernel {flat[1]} pieces degree {flat[2]} = {flat[0]}, total {ceil(H/2)+flat[0]}" if flat else "no kernel up to 16 pieces"))
    for K in (2, 4, 8, 16):
        ok = sorted((mults(n, m), n, m) for (k, n, m), v in R.items() if k == K and v[0] <= -A)
        if not ok: print(f"      L={K:2d}: no kernel up to 12 pieces"); continue
        q, n, m = ok[0]; ph = min(K, n) * T
        print(f"      L={K:2d}: kernel {n} pieces degree {m} = {q:3d}; fixed stage, needed phases only {ph:4d}; total {ph+q:4d}")
    print(f"      no fixed stage, table with cubic coefficient interpolation: {T} taps, {3*T} per instant + {T} per channel = {4*T} (1 channel), {5*T//2} per channel (2)")
