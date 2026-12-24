# SPDX-License-Identifier: MIT
"""Fixed-shape windows as sinc windows: D(A), and the tap efficiency of each against the true minimax filter (computed here).   Usage: python3 window_efficiency.py"""
import sys
import numpy as np
sys.argv = [sys.argv[0], "8192", "64"]
import winlaw as W
from ultra_limit import Fam, limit_D

M = W.M
HFT = {k: W.fixed[k] for k in ("HFT144D", "HFT196D", "HFT223D", "HFT248D")}


wins = {
    "Nuttall4b": W.fixed["Nuttall4b"],
    **HFT,
    "Hann": W.fixed["hann"], "Lanczos": W.fixed["lanczos (sinc main lobe)"],
}
AS = [60, 80, 100, 120, 140, 160, 180, 200, 220, 240, 260]
kai = Fam(1.0)
Dk = {A: kai.D(A)[0] for A in AS}
Dm = {A: limit_D(A, 1) for A in AS}
tails = {n: W.tail(w) for n, w in wins.items()}


def Dint(n, A):
    b, T = tails[n]
    d = 10 ** (-A / 20)
    bad = np.nonzero(np.abs(T) > d)[0]
    i = bad[-1]
    if b[i] > 0.2 * b[-1]:
        return np.inf
    f = np.log(abs(T[i]) / d) / np.log(abs(T[i]) / abs(T[i + 1]))
    return 2 * (b[i] + f * (b[i + 1] - b[i]))


print("# D(A) and tap efficiency eta = D_minimax(A)/D(A) in % (100 % = no filter of that length does better)")
print("# minimax: exp(-pi D/2)/(pi sqrt D)" + " " * 3 + "".join(f"{A:>12d}" for A in AS))
print(f"{'minimax':22s}" + "".join(f"{Dm[A]:7.2f}     " for A in AS))
print(f"{'Kaiser, best beta':22s}" + "".join(f"{Dk[A]:7.2f} {100*Dm[A]/Dk[A]:3.0f}%" for A in AS))
for n in wins:
    r = [Dint(n, A) for A in AS]
    e = [Dm[A] / v for A, v in zip(AS, r)]
    fine = np.arange(40, 271, 1.0)
    ee = [(limit_D(A, 1) / Dint(n, A), A) for A in fine]
    be, bA = max(ee)
    print(f"{n:22s}" + "".join((f"{v:7.2f} {100*q:3.0f}%" if v < 1000 else "     -     ") for v, q in zip(r, e))
          + f"   best {100*be:4.1f}% at {bA:.0f} dB")
