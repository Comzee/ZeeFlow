#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Every published upper bound on the largest intersample peak C1(L) = K(beta), L = 1/beta, evaluated at audio's band limits and
compared with the value of exam_peak_closed_form.py.
  cos    1/cos(pi/2L)                Ehlich-Zeller 1964; Boche-Wunder 2002 (Wunder 2003, Theorem 6)
  D10s   sqrt((L+1)/(L-1))           Wunder 2003, Theorem 10 (bounds C2(L) >= C1(L))
  D10l   (2/pi) ln(2L/(L-1)) + 4/pi + 8/pi^2 + (L+1)/2L      same theorem
  root   sqrt(L/(L-1))               Jetter-Pfander-Zimmermann 2001 / Wunder 2003 Thm 8 (polynomials), Sheil-Small 2008; band-limited: Wunder 2016 eq. 9
  T5     max_t 1/(2(n+m)) sum_{l=0}^{2(n+m)-1} |sum_{k=-n}^{n} exp(jk(pi t/n - pi l/(n+m)))|, L = (n+m)/n, m = 1/2, 1, 2...   Wunder 2016 Thm 5
C1 falls as L grows, so T5 at the largest admissible L' <= L also bounds C1(L).
Usage: exam_published_bounds.py"""
import numpy as np
db = lambda v: 20 * np.log10(v)


def t5(n, m):
    N1 = int(round(2 * (n + m))); l = np.arange(N1); best = (0, 0)
    for frac in np.linspace(0, 0.5, 51):  # position between two samples; samples are pi/(n+m) apart in theta
        th = np.pi * (frac - l) / (n + m)
        s = np.sin(th / 2); d = np.where(np.abs(s) < 1e-12, 2 * n + 1, np.sin((n + .5) * th) / np.where(np.abs(s) < 1e-12, 1, s))
        best = max(best, (np.abs(d).sum() / N1, frac))
    return best


def closed(T):
    return np.sum(1 / np.sin((2 * np.arange(T) + 1) * np.pi / (2 * T))) / T


if __name__ == "__main__":
    print("1. Wunder 2016 Theorem 5 against the closed form at beta = 1 - 1/T (m = 1: n = T - 1; m = 1/2: n = (T - 1)/2, odd T)")
    for T in (2, 3, 4, 5, 6, 10, 11, 21, 40, 101):
        a, fa = t5(T - 1, 1); r = f"  T={T:3d}: closed {closed(T):.9f} ({db(closed(T)):+.4f} dB)  T5(m=1) {a:.9f} at {fa:.2f} of a sample"
        if T % 2: b, fb = t5((T - 1) // 2, .5); r += f"  T5(m=1/2) {b:.9f} at {fb:.2f}"
        print(r)
    print("2. equality cases of Theorem 6 (whole L), and sqrt(L/(L-1))")
    for L in (2, 3, 4): print(f"  L={L}: 1/cos {1/np.cos(np.pi/2/L):.6f} ({db(1/np.cos(np.pi/2/L)):+.4f} dB), root {np.sqrt(L/(L-1)):.6f}")
    print("3. at audio's band limits, dB")
    for name, f, fs in (("20k@44.1k", 20, 44.1), ("20k@48k", 20, 48), ("21k@44.1k", 21, 44.1), ("16k@44.1k", 16, 44.1), ("20k@88.2k", 20, 88.2), ("20k@96k", 20, 96), ("20k@192k", 20, 192)):
        L = fs / 2 / f
        v = {"cos": 1 / np.cos(np.pi / 2 / L), "D10s": np.sqrt((L + 1) / (L - 1)), "D10l": 2 / np.pi * np.log(2 * L / (L - 1)) + 4 / np.pi + 8 / np.pi ** 2 + (L + 1) / 2 / L, "root": np.sqrt(L / (L - 1))}
        best = min((t5(n, m)[0], n, m) for m in (.5, 1, 1.5 + .5, 3, 4, 5, 6) for n in range(max(1, int(np.ceil(m / (L - 1) - 1e-9))), max(1, int(np.ceil(m / (L - 1) - 1e-9))) + 3))
        print(f"  {name:10s} L={L:.4f}: " + "  ".join(f"{k} {db(x):+.2f}" for k, x in v.items()) + f"  T5 {db(best[0]):+.3f} (n={best[1]}, m={best[2]}, L'={(best[1]+best[2])/best[1]:.4f})")
