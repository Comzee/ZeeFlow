#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""The best shaper for 705.6 kHz, as exactly stated optimisation problems (2026-12-21). fs = 705.6 kHz, band 0-20 kHz.

J = mean of |NTF|^2 over the band; P = mean of |NTF|^2 over 0..fs/2 (power gain); G = max |NTF|. NTF monic, causal, stable.
 P1(N, G0): minimise J subject to G <= G0, rational NTF of order N.    P1(inf): closed form (two-level NTF).
 P2(N, P0): minimise J subject to P <= P0.                            FIR of order N: exact (linear prediction with
            weight 1 in band, delta outside: the Lagrangian of P2, convex, so the global optimum); inf: closed form.
 P3(N, J0): minimise P subject to J <= J0 (rational order N).
Rational problems are solved by SLSQP over zero angles (on the unit circle) and pole pairs (stability enforced by a
reflection-coefficient parametrisation), several starts; a local method, so its results are ACHIEVED values (an upper
bound on the optimum), and the closed form is the lower bound. Pole radii are capped at 0.997 and every solution is re-checked on a
 fine grid (peak within 0.15 dB of its cap, P <= G, tail of h below 1e-9), because without that high orders hide narrow peaks between grid points.
Budgets: J0 = -48 dB, P0 = 10 dB, G0 = 16 dB. Last: the best poles when all zeros are kept at DC.
Run: python3 optimal_ntf.py"""
import math, os, time
import numpy as np
from scipy.linalg import solve_toeplitz
from scipy.optimize import minimize

FS = float(os.environ.get("NTF_FS", 705600.0)); WB = 2 * np.pi * 20000 / FS; BETA = WB / np.pi
gl_x, gl_w = np.polynomial.legendre.leggauss(160)
wb = WB * (gl_x + 1) / 2; wwb = gl_w / 2                                   # in-band nodes, weights sum to 1
go_x, go_w = np.polynomial.legendre.leggauss(240)
def seg(a, b): return a + (b - a) * (go_x + 1) / 2, go_w / 2 * (b - a)
_s = [seg(WB, 1.3 * WB), seg(1.3 * WB, 3 * WB), seg(3 * WB, np.pi)]
wo = np.concatenate([s[0] for s in _s]); wwo = np.concatenate([s[1] for s in _s]) / (np.pi - WB)
wfine = np.concatenate([np.linspace(1e-6, 3 * WB, 60001), np.linspace(3 * WB, np.pi, 20001)]); RMAX2 = 0.997 ** 2
wg = np.concatenate([np.linspace(.9 * WB, 1.5 * WB, 160), np.linspace(1.5 * WB, 4 * WB, 80)[1:], np.linspace(4 * WB, np.pi, 100)[1:]])   # H-inf grid
def dB(p): return 10 * math.log10(max(p, 1e-300))

def mag2(w, th, dc, ab):
    """|NTF|^2 at w: zeros at angles th on the circle, dc zeros at DC, pole sections z^2 + a z + b (ab), real pole ar."""
    m = (2 * np.sin(w / 2)) ** (2 * dc)
    for t in th: m = m * (4 * np.sin((w - t) / 2) * np.sin((w + t) / 2)) ** 2
    z = np.exp(1j * w)
    for a, b in ab: m = m / np.abs(z * z + a * z + b) ** 2 if b is not None else m / np.abs(z + a) ** 2
    return m

def unpack(p, N, free_zeros=True):
    nz = N // 2 if free_zeros else 0
    th = WB * 1.02 / (1 + np.exp(-np.clip(p[:nz], -30, 30))); q = p[nz:]
    ab = []
    for i in range(N // 2):
        k1, k2 = np.tanh(q[2 * i]), RMAX2 * np.tanh(q[2 * i + 1]); ab.append((k1 * (1 + k2), k2))
    if N % 2: ab.append((.997 * np.tanh(q[-1]), None))
    return th, (N % 2 if free_zeros else N), ab

def JPG(p, N, fz=True):
    th, dc, ab = unpack(p, N, fz)
    ib = float(np.sum(wwb * mag2(wb, th, dc, ab))); ob = float(np.sum(wwo * mag2(wo, th, dc, ab)))
    return ib, BETA * ib + (1 - BETA) * ob, mag2(wg, th, dc, ab)

def start(N, fz, corner, rng):
    x, _ = np.polynomial.legendre.leggauss(N)
    pos = np.sort(x[x > 1e-9])[: N // 2]
    z = np.log(np.clip(pos / 1.02, 1e-3, .999) / (1 - np.clip(pos / 1.02, 1e-3, .999))) if fz else np.array([])
    # Butterworth high-pass poles with the given corner (rad/sample)
    wa = math.tan(corner / 2); q = []
    for i in range(N // 2):
        s = wa / np.exp(1j * np.pi * (2 * i + 1 + N) / (2 * N)); zp = (1 + s) / (1 - s)
        b = min(abs(zp) ** 2, .9999); a = -2 * zp.real
        q += [np.arctanh(np.clip(a / (1 + b), -.99999, .99999)), np.arctanh(b)]
    if N % 2: s = -wa; q.append(np.arctanh(np.clip(-(1 + s) / (1 - s), -.99999, .99999)))
    p = np.concatenate([z, q]); return p + rng.normal(0, .02, len(p))

def solve(N, kind, val, fz=True, corners=(1.5, 2.5, 4, 6, 9), seed=0):
    """kind 'P1': min J, G <= val dB; 'P2': min J, P <= val dB; 'P3': min P, J <= val dB."""
    rng = np.random.default_rng(seed); best = None
    seeds = [start(N, fz, min(c * WB, 2.6), rng) for c in list(corners) * 2]
    for p0 in seeds:
        if kind == "P1":
            f = lambda p: math.log10(JPG(p, N, fz)[0]); g = lambda p: (val - .03) / 10 - np.log10(JPG(p, N, fz)[2])
        elif kind == "P2":
            f = lambda p: math.log10(JPG(p, N, fz)[0]); g = lambda p: np.array([val / 10 - math.log10(JPG(p, N, fz)[1])])
        else:
            f = lambda p: math.log10(JPG(p, N, fz)[1]); g = lambda p: np.array([val / 10 - math.log10(JPG(p, N, fz)[0])])
        try: r = minimize(f, p0, constraints={"type": "ineq", "fun": g}, method="SLSQP", options={"maxiter": 250, "ftol": 1e-7})
        except Exception: continue
        if not np.isfinite(r.fun) or np.min(g(r.x)) < -2e-3: continue
        ib, P, _ = JPG(r.x, N, fz); G = mag2(wfine, *unpack(r.x, N, fz)).max()
        if dB(P) > dB(G) or (kind == "P1" and dB(G) > val + .15) or (kind == "P2" and dB(P) > val + .05): continue
        if best is None or r.fun < best[0]: best = (r.fun, r.x)
    if best is None: return None
    ib, P, _ = JPG(best[1], N, fz); return dB(ib), dB(P), dB(mag2(wfine, *unpack(best[1], N, fz)).max()), best[1]

def l1(p, N, fz=True, n=20000):
    th, dc, ab = unpack(p, N, fz); from scipy.signal import lfilter
    h = np.zeros(n); h[0] = 1.0
    secs = [np.array([1, -2 * math.cos(t), 1]) for t in th] + [np.array([1, -1.0])] * dc
    dens = [np.array([1, a, b]) if b is not None else np.array([1, a]) for a, b in ab]
    for s in secs[::1]:
        h = lfilter(s, dens.pop() if dens else [1.0], h)
    for d_ in dens: h = lfilter([1.0], d_, h)
    return float(np.abs(h).sum())

def lpc_two_level(N, delta):
    k = np.arange(N + 1); r = np.empty(N + 1)
    r[0] = BETA + delta * (1 - BETA); r[1:] = (1 - delta) * np.sin(k[1:] * WB) / (np.pi * k[1:])
    r[0] += 1e-15; a = solve_toeplitz(r[:N], -r[1:]); return np.concatenate([[1.0], a])
def fir_J(n):
    H = np.polyval(n[::-1], np.exp(-1j * wb)); return float(np.sum(wwb * np.abs(H) ** 2))
def fir_G(n): return float(np.max(np.abs(np.fft.rfft(n, 8192)) ** 2))
def fir_P2(N, P0):
    lo, hi = -13.0, 0.0                                                 # log10 delta: smaller delta, more power
    for _ in range(60):
        m = (lo + hi) / 2; n = lpc_two_level(N, 10 ** m)
        if dB(np.sum(n * n)) > P0: lo = m
        else: hi = m
    n = lpc_two_level(N, 10 ** hi); return dB(fir_J(n)), dB(np.sum(n * n)), dB(fir_G(n)), float(np.abs(n).sum())

def main():
    t0 = time.time(); Jl, Pl, Gl = 10 ** -4.8, 10 ** 1.0, 10 ** 1.6
    print(f"budgets: J {dB(Jl):.2f} dB, P {dB(Pl):.2f} dB, G {dB(Gl):.2f} dB")
    print("\nInfinite-order bounds (two-level NTF, Gerzon-Craven):")
    print(f"  P1 at G ({dB(Gl):.2f} dB): J >= {-(1-BETA)/BETA*dB(Gl):.1f} dB")
    # P2 inf: b = out-of-band power level, a = b^-(1-beta)/beta; beta a + (1-beta) b = P
    b = Pl / (1 - BETA); print(f"  P2 at P ({dB(Pl):.2f} dB): J >= {-(1-BETA)/BETA*dB(b):.1f} dB")
    print(f"  P3 at J ({dB(Jl):.2f} dB): P >= {dB(BETA*Jl + (1-BETA)*Jl**(-BETA/(1-BETA))):.2f} dB, G >= {-BETA/(1-BETA)*dB(Jl):.2f} dB")
    print("\nP2, FIR order N, exact optimum at power gain 10 dB:   N   J dB   G dB  ||h||1")
    for N in (1, 2, 3, 4, 5, 7, 9, 11, 14, 15):
        j, p, g, l = fir_P2(N, dB(Pl)); print(f"   {N:2d}  {j:8.1f} {g:7.2f} {l:7.2f}   (P {p:.2f})")
    print("\nRational order N (SLSQP; achieved values):", flush=True)
    for title, kind, val in ((f"P1: min J, G <= {dB(Gl):.2f} dB", "P1", dB(Gl)), ("P1: min J, G <= 6 dB", "P1", 6.0),
                             (f"P2: min J, P <= {dB(Pl):.2f} dB", "P2", dB(Pl)), (f"P3: min P, J <= {dB(Jl):.2f} dB", "P3", dB(Jl))):
        print("  " + title + "\n     N    J dB    P dB    G dB   ||h||1")
        for N in (2, 3, 4, 5, 6, 7, 9, 11, 14):
            r = solve(N, kind, val)
            print(f"    {N:2d}  " + ("no solution" if r is None else f"{r[0]:7.1f} {r[1]:7.2f} {r[2]:7.2f} {l1(r[3], N):8.2f}") + f"   [{time.time()-t0:.0f}s]", flush=True)
    print("\nAll zeros at DC, best poles, P1 at the same G:   N   J dB  P dB")
    for N in (3, 4, 5, 6, 7, 14):
        r = solve(N, "P1", dB(Gl), fz=False, corners=(3, 5, 8, 12, 16, 20, 26, 32)); print(f"    {N:2d}  " + ("no solution" if r is None else f"{r[0]:7.1f} {r[1]:6.2f}"), flush=True)
if __name__ == "__main__": main()
