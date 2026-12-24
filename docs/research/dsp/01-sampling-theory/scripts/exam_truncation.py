#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Truncation of the cardinal series.  (error-bounds.md section 2)
1. Is the Yao-Thomas constant attained?  Tone at r*Nyquist, plain sinc, N terms each side: sup error over phase and
   position against M|sin|/(2 pi cos(pi r/2)) (1/N1+1/N2).
2. Helms-Thomas 1962 self-truncating kernel, best integer power, against a Kaiser window and the minimax exponent:
   fitted decay per unit q*N (N terms each side, q = 1-r); theory pi/e, pi, pi."""
import numpy as np
from scipy.special import i0e
def sup_err(kern, r, N, tones=None):
    u = np.linspace(0, 1, 41)[1:-1]; k = np.arange(-N+1, N+1); best = 0
    d = u[:, None]-k[None, :]; K = kern(d)
    for a in (tones if tones is not None else [r]):
        z = np.exp(1j*np.pi*a*k)
        best = max(best, np.max(np.abs(np.exp(1j*np.pi*a*u)-K@z)))
    return best
print("1. sup error of the plain sinc for the tone at r, over the Yao-Thomas bound")
for r in (0.5, 0.75, 20/22.05, 21/22.05):
    out = []
    for N in (64, 512, 4096):
        out.append(sup_err(np.sinc, r, N)/((2/N)/(2*np.pi*np.cos(np.pi*r/2))))
    print(f"  r={r:.4f}: " + "  ".join(f"N={N}: {o:.3f}" for N, o in zip((64, 512, 4096), out)))
print("2. error against q*N, tones 0..r (r = 0.75)")
r = .75; q = 1-r; tones = np.linspace(0, r, 31); rows = []
for N in (16, 24, 32, 40):
    ht = min(sup_err(lambda d, m=m: np.sinc(d)*np.sinc(q*d/m)**m, r, N, tones) for m in range(1, 40))
    best = min(sup_err(lambda d, b=b: np.sinc(d)*np.exp(b*(np.sqrt(np.clip(1-(d/N)**2, 0, 1))-1))*i0e(b*np.sqrt(np.clip(1-(d/N)**2, 0, 1)))/i0e(b), r, N, tones)
               for b in np.linspace(.85, 1.1, 26)*np.pi*q*N)
    rows.append((q*N, ht, best))
    print(f"  N={N} qN={q*N:4.1f} D=2qN={2*q*N:4.1f}: self-truncating {20*np.log10(ht):7.1f} dB (1962 bound {20*np.log10(1.48/np.sqrt(q*N-1.74)*3.2**(-q*N)):6.1f}), Kaiser {20*np.log10(best):7.1f} dB, exp(-pi D/2)/(pi sqrt D) {20*np.log10(np.exp(-np.pi*q*N)/(np.pi*np.sqrt(2*q*N))):7.1f}")
x = np.array([a for a, _, _ in rows])
for j, nm in ((1, "self-truncating"), (2, "Kaiser")):
    print(f"  fitted decay exponent per unit qN, {nm}: {-np.polyfit(x, np.log([w[j] for w in rows]), 1)[0]:.2f}  (pi/e = {np.pi/np.e:.2f}, pi = {np.pi:.2f})")
