#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""valenzuela_check.py: the closed form used in theory_calc.py section A (HIIR's formulas) against the printed designs of
Valenzuela & Constantinides 1983, their reviewer's estimate (eq. 43a) far outside its range, and coefficient word lengths.
Run: python3 valenzuela_check.py > valenzuela_check.out"""
import os, sys
import numpy as np
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import theory_calc as T
def design(tr, K):
    k, q = T.trans_param(tr); n = 2 * K + 1; return [T.coef(i, k, q, n) for i in range(K)], T.atten_for(q, n)
def stop(cs, tr):
    w = 2 * np.pi * np.r_[np.linspace(.25 + tr / 2, .5, 200001), np.linspace(.25 + tr / 2, .25 + tr, 200001)]
    return 20 * np.log10(np.abs(T.iir_hb_response(cs, w)).max())
print("1. printed designs (transition as a fraction of the output rate)")
for tr, K, printed, att in ((.2, 2, (.157606, .614840), 52.99), (.075, 5, (.065227, .223697, .448685, .667661, .884131), 77.4)):
    cs, a = design(tr, K); print(f"   dF={tr} K={K}: ours " + " ".join(f"{c:.6f}" for c in cs) + f", {a:.2f} dB (evaluated {-stop(cs, tr):.2f}) | paper " + " ".join(f"{c:.6f}" for c in printed) + f", {att} dB | largest coefficient difference {max(abs(x - y) for x, y in zip(cs, printed)):.1e}")
pr = [.065227, .223697, .448685, .667661, .884131]
for v in (.223697, .233697): pr[1] = v; print(f"   printed five-coefficient set with a2 = {v}: {-stop(pr, .075):.2f} dB")
print("2. eq. 43a, A = 72 (K + 0.53)(dF + 0.13) - 6, against the exact optimum")
for tr in (4100 / 88200, .075, .2):
    print(f"   dF={tr:.4f}: " + "  ".join(f"K={K}: {72*(K+.53)*(tr+.13)-6:.1f}/{design(tr, K)[1]:.1f}" for K in (1, 2, 3, 4, 5, 8, 10, 12, 14)))
print("3. 44.1->88.2k, 20/24.1 kHz: worst stopband (dB) with coefficients rounded to b fractional bits, or to float32; and the passband ripple that goes with it")
tr = 4100 / 88200
for K in (5, 8, 10, 12, 14):
    cs, a = design(tr, K); r = []
    for b in (8, 12, 16, 20, 24, 28, 32): r.append(f"{b}b {-stop([np.round(c * 2 ** b) / 2 ** b for c in cs], tr):.1f}")
    print(f"   K={K} exact {-stop(cs, tr):.1f}: " + "  ".join(r) + f"  float32 {-stop([float(np.float32(c)) for c in cs], tr):.1f} | passband ripple {10/np.log(10)*10**(-a/10):.1e} dB | max coef {max(cs):.4f}")
