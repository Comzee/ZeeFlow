#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Two clicks in a 44.1 kHz file: when can they be told apart?  (finite-rate-of-innovation.md)
Model: tau-periodic, K = 2 Diracs through a Dirichlet kernel of band 20 kHz (B tau = 2M+1 harmonics), sampled at 44.1k,
white noise of TPDF-dithered quantisation (sigma = q/2).  Click peak -20 dBFS each.
1. Cramer-Rao bound on the spacing with positions and amplitudes unknown, against spacing (16 and 24 bit).
2. Annihilating filter (total least squares) with Cadzow denoising against the bound."""
import numpy as np
fs = 44100.; Ns = 441; tau = Ns/fs; W = 20000.; M = int(W*tau); m = np.arange(-M, M+1); L = 2*M+1
n = np.arange(Ns)/fs
def model(t, a):
    return np.real(np.exp(2j*np.pi*np.outer(n, m)/tau)@(np.exp(-2j*np.pi*np.outer(m, t)/tau)@a))/L
def jac(t, a):
    E = np.exp(2j*np.pi*np.outer(n, m)/tau)/L
    V = np.exp(-2j*np.pi*np.outer(m, t)/tau)
    return np.real(np.hstack([E@(V*(-2j*np.pi*m/tau)[:, None])*a[None, :], E@V]))
def crb(t, a, s):
    J = jac(t, a); sc = np.linalg.norm(J, axis=0); C = np.linalg.inv((J/sc).T@(J/sc))*s*s/np.outer(sc, sc)
    d = np.array([-1, 1, 0, 0.])
    return np.sqrt(d@C@d), np.sqrt(C[2, 2]), np.sqrt(C[0, 0])
a = np.array([.1, .1]); t0 = tau*.4
print(f"harmonics {L}, 1/(2W) = {1e6/(2*W):.0f} us; one click alone: position bound, 16 bit:", end=" ")
J = jac(np.array([t0]), a[:1]); print(f"{(1/65536)/np.linalg.norm(J[:, 0])*1e9:.2f} ns")
print("1. bound on the spacing (std) and on one amplitude (relative), two equal clicks of -20 dBFS")
for D in (100, 50, 25, 12.5, 6, 3, 1.5, .75):
    row = f"  spacing {D:6.2f} us:"
    for b in (16, 24):
        s = 1/2**b; sd, sa, _ = crb(np.array([t0, t0+D*1e-6]), a, s)
        row += f"  {b}-bit std {sd*1e9:11.3f} ns ({100*sd/(D*1e-6):9.4f} %), amplitude {100*sa/.1:9.4f} %;"
    print(row)
for b in (16, 24):
    lo, hi = .01, 100.
    for _ in range(60):
        mid = np.sqrt(lo*hi); sd = crb(np.array([t0, t0+mid*1e-6]), a, 1/2**b)[0]/(mid*1e-6)
        lo, hi = (lo, mid) if sd < .1 else (mid, hi)
    print(f"  smallest spacing known to 10 %, {b}-bit: {hi:.2f} us")
rng = np.random.default_rng(4)
def est(y, K=2, it=8):
    Y = np.array([y@np.exp(-2j*np.pi*k*n/tau) for k in m])/Ns*L
    P = M
    T = lambda v: np.array([v[i:i+P+1][::-1] for i in range(L-P)])
    idx = T(np.arange(L))
    for _ in range(it):
        U, s, Vh = np.linalg.svd(T(Y), full_matrices=False); A = (U[:, :K]*s[:K])@Vh[:K]
        Y = (np.bincount(idx.ravel(), A.real.ravel())+1j*np.bincount(idx.ravel(), A.imag.ravel()))/np.bincount(idx.ravel())
    A = np.array([Y[i:i+K+1][::-1] for i in range(L-K)])
    h = np.linalg.svd(A)[2][-1].conj(); z = np.roots(h)
    return np.sort(np.mod(-np.angle(z)*tau/(2*np.pi), tau))
print("2. annihilating filter + 8 Cadzow iterations, 60 trials: rms error of the spacing / bound (share of trials within 50 % of the true spacing)")
for b in (16, 12, 8):
    s = 1/2**b; out = []
    for D in (50, 25, 12.5, 6):
        t = np.array([t0, t0+D*1e-6]); e = []
        for _ in range(60):
            r = est(model(t, a)+rng.normal(0, s, Ns)); e.append((r[1]-r[0])-D*1e-6)
        e = np.array(e); good = np.abs(e) < .5e-6*D
        out.append(f"{D:5.1f} us: x{np.sqrt(np.mean(e[good]**2))/crb(t, a, s)[0] if good.any() else np.nan:5.2f} ({100*good.mean():3.0f} %)")
    print(f"  noise of {b:2d} bits: " + "   ".join(out))
