# SPDX-License-Identifier: MIT
"""What a filter without overshoot must cost, and the overshoot/passband trade.
1. Non-negative kernels: if h >= 0 and H(f) = 0 for f >= B, then |H(f)| <= cos(pi/(ceil(B/f)+1)) (Boas-Kac/Fejer; proof in
   ringing-and-gibbs.md section 4). Checked by linear programming.
2. Linear phase, stopband -80 dB from 22.05 kHz, flat (+-0.1 dB) to fp: the smallest possible step overshoot.
Grid 176.4 kHz, symmetric kernels, scipy HiGHS.   Run: python3 overshoot_bounds.py
"""
import numpy as np
from scipy.optimize import linprog
OUT = []
def P(s):
    print(s, flush=True); OUT.append(s)
FS, B = 176400.0, 22050.0


def cosm(f, M, fs=FS):
    c = 2 * np.cos(2 * np.pi * np.outer(f, np.arange(M + 1)) / fs); c[:, 0] = 1
    return c


def main():
    P("# overshoot_bounds.py output (computed here)")
    P("\n## 1. Largest gain at f of any non-negative kernel (no overshoot for any input) with nothing above 22.05 kHz")
    P("  The bound is for continuous time. A sampled kernel has images at multiples of its rate, which relax it a little: hence two grids.")
    for f in (1000, 2000, 5000, 7000, 10000, 11025, 15000, 20000):
        r = []
        for fs, M in ((176400.0, 64), (176400.0, 256), (352800.0, 512)):
            S = cosm(np.linspace(B, fs / 2, 3 * M), M, fs)
            q = linprog(-cosm(np.array([f]), M, fs)[0], A_ub=np.vstack([S, -S]), b_ub=np.full(2 * len(S), 1e-5),
                        A_eq=cosm(np.zeros(1), M, fs), b_eq=[1], bounds=(0, None), method="highs")
            r.append(f"{20*np.log10(-q.fun):7.3f}" if q.status == 0 else "   fail")
        P(f"  {f:6d} Hz: bound {20*np.log10(np.cos(np.pi/(np.ceil(B/f)+1))):7.3f} dB; LP optimum {r[0]} (129 taps, 176.4k) {r[1]} (513 taps, 176.4k) {r[2]} (1025 taps, 352.8k)")
    P("\n## 2. Linear phase: smallest step overshoot when the passband is flat to fp (+-0.1 dB) and the stopband is -80 dB from fst")
    M = 90
    d = 10 ** (.1 / 20) - 1
    for fst in (22050.0, 24100.0, 28200.0, 40000.0):
        row = []
        for fp in (2000, 5000, 10000, 15000, 18000, 20000):
            fpb = np.linspace(0, fp, 80); fs_ = np.linspace(fst, FS / 2, 300)
            Cp, Cs = cosm(fpb, M), cosm(fs_, M)
            # step s[n] = sum_{m<=n} h[m], h symmetric; variables a[0..M], x
            n = np.arange(-M, M + 1)
            T = np.zeros((2 * M + 1, M + 1))
            for j in range(M + 1):
                T[:, j] = (n >= j).astype(float) + ((n >= -j).astype(float) if j else 0)
            z = lambda A, s: np.hstack([A, np.full((A.shape[0], 1), s)])
            A = np.vstack([z(Cp, 0), z(-Cp, 0), z(Cs, 0), z(-Cs, 0), z(T, -1), z(-T, -1)])
            b = np.concatenate([np.full(80, 1 + d), np.full(80, -(1 - d)), np.full(600, 1e-4), np.ones(2 * M + 1), np.zeros(2 * M + 1)])
            Aeq = np.hstack([cosm(np.zeros(1), M), [[0]]])
            c = np.zeros(M + 2); c[-1] = 1
            r = linprog(c, A_ub=A, b_ub=b, A_eq=Aeq, b_eq=[1], bounds=[(None, None)] * (M + 1) + [(0, None)], method="highs")
            row.append(f"{100*r.fun:5.2f}" if r.status == 0 else "  inf")
        P(f"  stopband from {fst/1e3:5.2f}k: overshoot % for fp = 2/5/10/15/18/20 kHz: " + "  ".join(row))
    P("  ('inf': no 181-tap filter at 176.4k meets the two bands)")
    open(__file__.replace(".py", ".out"), "w").write("\n".join(OUT) + "\n")


if __name__ == "__main__":
    main()
