# SPDX-License-Identifier: MIT
"""Linear programming at 200 dB, and designs with time-domain and Nyquist constraints (computed here).
An LP solver works to about 1e-9.  Iterative refinement removes that limit: with the current design a0, solve the same LP
for the correction, its right-hand side being the residual computed in 80-bit arithmetic and scaled up to order 1.
Part 1 checks the refined LP against the quad-precision Remez.  Part 2: Nyquist (4th-band) constraints.  Part 3: a hard
limit on the pre-ringing.  Part 4: a limit on the step overshoot.   Usage: python3 convex_design.py"""
import os
import subprocess
import numpy as np
from scipy.optimize import linprog

L = np.longdouble
PI = L("3.14159265358979323846264338327950288")
db = lambda x: -20 * np.log10(float(x)) if x > 0 else 999.0


def grid(M, fp, fs, dens):
    """cosine-clustered grid at both band edges, cycles/sample"""
    n1, n2 = int(dens * M * 2 * fp) + 40, int(dens * M * (1 - 2 * fs)) + 40
    u = lambda n: (1 - np.cos(np.pi * np.linspace(0, 1, n))) / 2
    mix = lambda n: 0.6 * np.linspace(0, 1, n) + 0.4 * u(n)
    return np.concatenate([fp * mix(n1), fs + (0.5 - fs) * mix(n2)]), n1


def cosm(M, g):
    n = np.arange(M + 1).astype(L)
    a = np.outer(L(1) * g, n); a = a - np.round(a)
    C = 2 * np.cos(2 * PI * a); C[:, 0] = 1
    return C


def design(M, fp, fs, K=1.0, dens=10, fixed0=(), box=None, extra=None, passes=6, stop_tol=1e-4):
    """minimise t: |H-1| <= K t on [0,fp], |H| <= t on [fs,1/2].  h[k], k=0..M (symmetric).
    fixed0: indices forced to 0.  box: array of bounds |h[k]| <= box[k].  extra(h0, scale) -> (A, b) rows A d <= b."""
    g, n1 = grid(M, fp, fs, dens)
    C = cosm(M, g)
    D = np.concatenate([np.ones(n1), np.zeros(len(g) - n1)]).astype(L)
    W = np.concatenate([np.full(n1, 1 / K), np.ones(len(g) - n1)]).astype(L)
    free = np.array([k for k in range(M + 1) if k not in set(fixed0)])
    CW = (W[:, None] * C[:, free]).astype(float)
    n = np.arange(M + 1).astype(L)
    fc = L(fp + fs) / 2
    h = np.empty(M + 1, L); h[0] = 2 * fc; h[1:] = np.sin(2 * PI * fc * n[1:]) / (PI * n[1:])
    be = np.pi * (2 * M + 1) * (fs - fp) / 2
    h = h * np.i0(be * np.sqrt(1 - (np.arange(M + 1) / (M + 1)) ** 2)) / np.i0(be)
    h[list(fixed0)] = 0
    if box is not None:
        h = np.clip(h, -box, box)
    last = None
    for p in range(passes):
        r = W * (D - C @ h)                                  # weighted residual, 80 bit
        s = np.max(np.abs(r))
        rs = (r / s).astype(float)
        m = len(free)
        one = np.ones((len(g), 1))
        A = [np.hstack([CW, -one]), np.hstack([-CW, -one])]; b = [rs, -rs]
        if extra is not None:
            Ae, bee = extra(h, s, free); A.append(np.hstack([Ae, np.zeros((len(bee), 1))])); b.append(bee)
        if box is None:
            bd = [(None, None)] * m
        else:
            bd = [(float((-box[k] - h[k]) / s), float((box[k] - h[k]) / s)) for k in free]
        c = np.zeros(m + 1); c[-1] = 1
        res = linprog(c, A_ub=np.vstack(A), b_ub=np.concatenate(b), bounds=bd + [(0, None)], method="highs",
                      options={"primal_feasibility_tolerance": 1e-9, "dual_feasibility_tolerance": 1e-9})
        if res.x is None:
            return None, 1.0, res.message
        h2 = h.copy(); h2[free] += s * res.x[:m].astype(L)
        e = np.max(np.abs(W * (D - C @ h2)))
        if last is not None and e > last * (1 - stop_tol):
            if e < last:
                h = h2; last = e
            break
        h, last = h2, e
    return h, last, p + 1


def remez(M, fp, fs, K):
    exe = os.environ.get("SCRATCH", "/tmp") + "/remez_quad"
    o = subprocess.run([exe, str(M), repr(fp), repr(fs), repr(K), "24"], capture_output=True, text=True).stdout
    return float(o.split("As=")[1].split()[0])


def pre(h, lvl):
    a = np.abs(h) / abs(h[0]); j = np.nonzero(a > lvl)[0]
    return int(j[-1])


print("# 1. LP with iterative refinement against quad Remez (stopband depth As, dB)")
for M, D, K in ((60, 6, 1.0), (60, 10, 1.0), (60, 13.5, 1.0), (60, 12.0, 1e6), (100, 13.5, 1.0), (100, 17.0, 1.0)):
    N = 2 * M + 1; fp, fs = 0.25 - D / N / 2, 0.25 + D / N / 2
    h, e, p = design(M, fp, fs, K)
    print(f"   N={N} D={D} K={K:g}: LP {db(e):8.2f} dB after {p} passes; Remez {remez(M, fp, fs, K):8.2f}", flush=True)

print("# 2. 4th-band (Nyquist) constraint h[4j] = 0, cutoff fs/8")
for M, D in ((99, 6), (99, 10), (99, 13.5)):
    N = 2 * M + 1; fp, fs = 0.125 - D / N / 2, 0.125 + D / N / 2
    nyq = [k for k in range(4, M + 1, 4)]
    for K in (1.0, 1e4):
        a = db(design(M, fp, fs, K)[1]); b = db(design(M, fp, fs, K, fixed0=nyq)[1])
        print(f"   N={N} D={D}, passband weight 1/{K:g}: free {a:7.2f} dB stopband, with the Nyquist zeros {b:7.2f}", flush=True)

print("# 3. pre-ringing limited to |h[n]| <= 1e-5 h[0] beyond T: 44.1k source, x2 stage at 88.2k, passband 20 kHz")
FS = 88200.0
for f2 in (22050.0, 24100.0):
    fp, fs = 20000 / FS, f2 / FS
    M = 140
    Dk = {120: 7.80, 100: 6.41}
    from ultra_limit import Fam
    for A in (100, 120):
        Dd, be = Fam(1.0).D(float(A)); Nk = int(np.ceil(Dd / (fs - fp))) | 1
        n = np.arange(Nk // 2 + 1); hk = 2 * ((fp + fs) / 2) * np.sinc((fp + fs) * n) * np.i0(be * np.sqrt(1 - (2 * n / Nk) ** 2)) / np.i0(be)
        ek = pre(hk, 1e-5)
        lo, hi = 2, ek + 1
        while hi - lo > 1:
            mid = (lo + hi) // 2
            box = np.full(M + 1, 1.0); box[mid + 1:] = 1e-5 * (fp + fs)
            h, e, p = design(M, fp, fs, 1.0, dens=8, box=box, passes=3)
            if h is not None and db(e) >= A - 0.05:
                hi = mid; hb = h
            else:
                lo = mid
        # shortest filter at all that meets the depth (minimax length)
        print(f"   stopband {f2:.0f} Hz, {A} dB: Kaiser (N={Nk}) rings above -100 dB for {ek/FS*1e3:.3f} ms; best possible "
              f"with 281 taps {hi/FS*1e3:.3f} ms; at -60 dB {pre(hk, 1e-3)/FS*1e3:.3f} against {pre(hb, 1e-3)/FS*1e3:.3f} ms",
              flush=True)

print("# 4. smallest step overshoot with passband 0-20 kHz to 1e-4 and stopband 1e-4 from f2, 88.2k, N = 121")
M = 60
for f2 in (22050.0, 24100.0, 28000.0, 34000.0, 40000.0, 44000.0):
    fp, fs = 20000 / FS, f2 / FS
    g, n1 = grid(M, fp, fs, 10)
    C = cosm(M, g).astype(float); De = np.concatenate([np.ones(n1), np.zeros(len(g) - n1)])
    # step s[n] = sum_{k<=n} h[k], symmetric h: matrix over h[0..M]
    S = np.zeros((2 * M + 1, M + 1))
    for n in range(-M, M + 1):
        for k in range(-M, n + 1):
            S[n + M, abs(k)] += 1
    A = np.vstack([np.hstack([C, 0 * C[:, :1]]), np.hstack([-C, 0 * C[:, :1]]), np.hstack([S, -np.ones((2 * M + 1, 1))])])
    b = np.concatenate([De + 1e-4, -(De - 1e-4), np.ones(2 * M + 1)])
    r = linprog(np.r_[np.zeros(M + 1), 1], A_ub=A, b_ub=b, bounds=[(None, None)] * (M + 1) + [(0, None)], method="highs")
    if r.x is None:
        print(f"   f2 = {f2:.0f}: infeasible at N = 121"); continue
    print(f"   f2 = {f2:.0f} Hz: smallest overshoot {100*r.x[-1]:.2f} %", flush=True)
