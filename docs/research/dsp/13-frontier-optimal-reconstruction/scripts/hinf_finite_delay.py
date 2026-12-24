#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Sampled-data H-infinity against H2 (Wiener) reconstruction with a FIXED zero-order hold, finite and unlimited delay.
Script for sampled-data-hinf-and-wiener.md section 3 (when is the Wiener filter H-infinity optimal?).

Error operator on the alias family nu_k = f + k fs (one base frequency f):
    E(f) = diag(F_k e^{-j2 pi nu_k m h}) - g c^T,   g_k = P_k H0_k K(e^{j 2 pi nu_k h/L}),  c_k = Fa_k F_k,
    H0(nu) = (1/L) sinc(nu h/L) e^{-j pi nu h/L}    (hold at rate L fs).
(1) Unlimited delay: K takes L free values per family.  Two-sided Parrott: with U1 = range(P H0 selection), u = c*/|c|,
    min sigma_max = max(||(I-U1U1*) D||, ||D (I-uu*)||).  H2 picks the projection; is it also H-inf optimal?
(2) Finite delay m: K FIR, causal.  H2 by least squares; H-inf by minimising the p-norm of all singular values over a
    frequency grid (convex), p up to 400; the true optimum lies between phi_p/(count)^(1/p) and max sigma.
Set-ups: Yamamoto et al. 2012 (IEEE TSP): L=2, P=1, Fa=1, m=4; their ACM 2012 overview: L=4, P=1/(0.05s+1), Fa=1/(0.01s+1).
F(s) = 1/((Ts+1)(0.1Ts+1)), T = 7.0187 h (1 kHz and 10 kHz at 44.1 kHz).
Run: python3 hinf_finite_delay.py   (about two minutes, small arrays)
"""
import numpy as np
from scipy.optimize import minimize

T = 7.0187
KM = 12                                    # family members -KM..KM
NF = 96
f = np.concatenate([np.linspace(0.002, 0.44, 60), np.linspace(0.445, 0.5, NF - 60)])   # cycles per input sample
wq = np.gradient(f)
ks = np.arange(-KM, KM + 1)
nu = f[:, None] + ks[None, :]
s = 2j * np.pi * nu
F = 1 / ((T * s + 1) * (0.1 * T * s + 1))


def setup(L, Pc, Fac):
    P = 1 / (Pc * s + 1)
    Fa = 1 / (Fac * s + 1)
    H0 = np.sinc(nu / L) * np.exp(-1j * np.pi * nu / L) / L
    return P * H0, Fa * F


def unlimited(L, Pc, Fac):
    PH, c = setup(L, Pc, Fac)
    j2 = jw = jh2 = 0.0
    p2 = 0.0
    fl = np.zeros(NF); s2 = np.zeros(NF)
    for i in range(NF):
        D = np.diag(F[i])
        B = np.zeros((len(ks), L), complex)
        for r in range(L):
            m = (ks % L) == r
            B[m, r] = PH[i, m]
        Q, _ = np.linalg.qr(B)
        u = np.conj(c[i]) / np.linalg.norm(c[i])
        R1 = D - Q @ (Q.conj().T @ D)
        R2 = D - np.outer(D @ u, u.conj())
        fl[i] = max(np.linalg.norm(R1, 2), np.linalg.norm(R2, 2))
        E = D - np.outer(Q @ (Q.conj().T @ (D @ u)), u.conj())
        s2[i] = np.linalg.norm(E, 2)
        p2 += 2 * wq[i] * np.linalg.norm(E) ** 2
    return fl, s2, p2


def basis(L, Pc, Fac, m, ntap):
    PH, c = setup(L, Pc, Fac)
    n = np.arange(ntap)
    B = PH[:, :, None] * np.exp(-2j * np.pi * nu[:, :, None] * n / L)    # NF x K x ntap
    Dm = F * np.exp(-2j * np.pi * nu * m)
    return B, c, Dm


def errs(k, B, c, Dm):
    g = B @ k
    E = -g[:, :, None] * c[:, None, :]
    i = np.arange(len(ks))
    E[:, i, i] += Dm
    return E


def solve_h2(B, c, Dm):
    # || Dm diag - g c^T ||_F^2 = |c|^2 |g|^2 - 2 Re sum conj(Dm_k) g_k c_k + const
    n = B.shape[2]
    cc = np.sum(np.abs(c) ** 2, axis=1)
    A = np.zeros((n, n)); b = np.zeros(n)
    for i in range(NF):
        A += wq[i] * cc[i] * np.real(B[i].conj().T @ B[i])
        b += wq[i] * np.real(B[i].conj().T @ (Dm[i] * np.conj(c[i])))
    return np.linalg.lstsq(A, b, rcond=1e-13)[0]


def solve_hinf(k0, B, c, Dm, ps=(8, 20, 60, 150, 400)):
    k = k0.copy()
    for p in ps:
        def fun(k):
            E = errs(k, B, c, Dm)
            U, S, Vh = np.linalg.svd(E, full_matrices=False)
            m = S.max()
            r = (S / m) ** p
            tot = r.sum()
            phi = m * tot ** (1 / p)
            W = phi * (S / m) ** (p - 1) / (m * tot)            # d phi / d sigma
            G = (U * W[:, None, :]) @ Vh                        # d phi = Re tr(G^H dE)
            Gc = np.einsum("fkj,fj->fk", G, np.conj(c))         # sum_j G_kj conj(c_j)
            grad = -np.real(np.einsum("fk,fkn->n", np.conj(Gc), B))
            return phi, grad
        r = minimize(fun, k, jac=True, method="BFGS", options=dict(maxiter=400, gtol=1e-9))
        k = r.x
    p = ps[-1]
    S = np.linalg.svd(errs(k, B, c, Dm), compute_uv=False)
    low = fun(k)[0] / S.size ** (1 / p)
    return k, low


def report(k, B, c, Dm):
    E = errs(k, B, c, Dm)
    S = np.linalg.svd(E, compute_uv=False)[:, 0]
    return S.max(), f[S.argmax()], 2 * np.sum(wq * np.sum(np.abs(E) ** 2, axis=(1, 2)))


db = lambda x: 20 * np.log10(x)
for name, L, Pc, Fac in [("TSP 2012: L=2, P=1, Fa=1", 2, 0.0, 0.0), ("ACM 2012: L=4, P=1/(.05s+1), Fa=1/(.01s+1)", 4, 0.05, 0.01),
                         ("16x hold, P=1", 16, 0.0, 0.0)]:
    fl, s2, p2 = unlimited(L, Pc, Fac)
    ex = db(s2 / fl)
    print(f"\n=== {name}")
    print(f"unlimited delay: H-inf optimum {fl.max():.5f} = {db(fl.max()):.2f} dB at f = {f[fl.argmax()]:.3f} fs;  H2 filter's worst case "
          f"{s2.max():.5f} = {db(s2.max()):.2f} dB at {f[s2.argmax()]:.3f};  H2 mean square {10*np.log10(p2):.3f} dB")
    print(f"   per-family excess of the H2 filter over the H-inf floor: max {ex.max():.3f} dB at f = {f[ex.argmax()]:.3f}, "
          f"median {np.median(ex):.4f} dB  (0 everywhere would mean 'Wiener is H-inf optimal family by family')")
    if L == 16:
        continue
    print("   m   H-inf: worst case (bracket)            H2 filter: worst case @f      excess dB | mean square dB: H-inf / H2")
    for m in (0, 1, 2, 4, 8):
        nt = L * (m + 9)
        B, c, Dm = basis(L, Pc, Fac, m, nt)
        k2 = solve_h2(B, c, Dm)
        w2, f2, e2 = report(k2, B, c, Dm)
        ki, low = solve_hinf(k2, B, c, Dm)
        wi, fi, ei = report(ki, B, c, Dm)
        print(f"  {m:2d}   {db(low):7.2f} .. {db(wi):7.2f} dB @{fi:.3f}      {db(w2):7.2f} dB @{f2:.3f}   {db(w2/wi):7.2f}   |  "
              f"{10*np.log10(ei):7.3f} / {10*np.log10(e2):7.3f}")
        if m == 4:
            ff = np.array([20, 1000, 5000, 10000, 15000, 18000, 20000, 22050]) / 44100
            for lab, k in (("H-inf", ki), ("H2", k2)):
                Hh = np.sinc(ff / L) * np.abs(np.exp(-2j * np.pi * np.outer(ff, np.arange(nt)) / L) @ k) / L / np.abs(1 + 2j*np.pi*ff*Pc)
                print(f"        response with hold, dB re 20 Hz ({lab}, m=4) at 1/5/10/15/18/20/22.05 kHz: " +
                      " ".join(f"{db(x / Hh[0]):.2f}" for x in Hh[1:]))
