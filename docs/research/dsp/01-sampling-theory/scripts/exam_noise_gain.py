#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Noise gain of generalised and nonuniform sampling, exactly, in a periodic band-limited model
(K harmonics, no truncation error).  (generalised-sampling.md sections 2-4)
Rows of A have unit norm, so uniform Nyquist sampling gives A unitary and gain 1.
rms gain = sqrt(trace((A^H A)^-1)/K); worst gain = 1/sigma_min(A)."""
import numpy as np
def gains(t, K, extra=None):
    f = np.arange(K)-(K-1)/2
    A = np.exp(2j*np.pi*np.outer(t, f)/K)/np.sqrt(K)
    if extra is not None:
        A = extra(A, f)
    s = np.linalg.svd(A, compute_uv=False)
    return np.sqrt(np.sum(s**-2.)/K), 1/s[-1], s
K = 600
print("1. two interleaved streams, offset u Nyquist intervals: rms gain, 1/sin(pi u/2), worst gain")
for u in (1., .99, .9, .5, .1, .01):
    j = np.arange(K//2)*2.
    r, w, _ = gains(np.concatenate([j, j+u]), K)
    print(f"  u={u:5.2f}: rms {r:8.3f} ({20*np.log10(r):5.1f} dB)  1/sin {1/np.sin(np.pi*u/2):8.3f}   worst {w:8.3f}, 1/sqrt(1-cos(pi u/2)) {1/np.sqrt(1-abs(np.cos(np.pi*u/2))):8.3f}")
print("2. value + derivative at half rate; derivative row = kappa * T_N * f'")
for kap, nm in ((1., "noise sigma/T_N on f'"), (np.sqrt(3)/np.pi, "same SNR on f' as on f (white signal)"), (.1, "poor derivative")):
    j = np.arange(K//2)*2.
    f = np.arange(K)-(K-1)/2
    A = np.exp(2j*np.pi*np.outer(j, f)/K)/np.sqrt(K)
    s = np.linalg.svd(np.vstack([A, A*(2j*np.pi*f/K*kap)[None, :]]), compute_uv=False)
    g = np.sum(s**-2.)/K
    print(f"  kappa={kap:.3f} ({nm}): noise power gain {g:7.3f}, formula 2/3+2/(pi k)^2 = {2/3+2/(np.pi*kap)**2:7.3f}, {10*np.log10(g):5.2f} dB; worst {20*np.log10(1/s[-1]):.1f} dB")
print("3. one sample moved a fraction e towards its neighbour: rms gain, worst gain (relative to the unmoved grid)")
K = 601
for R, N in ((1., 601), (1.1, 661), (1.25, 751)):
    r0, w0, _ = gains(np.arange(N)*K/N, K)
    for e in (.5, .9, .99, .999):
        t = np.arange(N)*K/N; t[N//2] += e*K/N
        r, w, _ = gains(t, K)
        print(f"  R={N/K:4.2f} e={e:5.3f}: rms x{r/r0:9.3f}  worst x{w/w0:9.3f}")
    if N > K:
        print(f"  R={N/K:4.2f}: sample deleted, theory worst x sqrt(R/(R-1)) = {np.sqrt(N/(N-K)):.3f}")
print("4. all samples jittered uniformly in +-a (units of the grid step), 5 draws: worst gain relative to uniform")
rng = np.random.default_rng(5)
for N in (601, 751):
    w0 = gains(np.arange(N)*K/N, K)[1]
    print(f"  R={N/K:.2f}: " + "  ".join(f"a={a}: x{np.median([gains((np.arange(N)+rng.uniform(-a, a, N))*K/N, K)[1] for _ in range(5)])/w0:.2f}" for a in (.1, .24, .4, .5)))
