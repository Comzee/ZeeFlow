#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Known-level shaping re-examined: a fifth-order shaper, (1-z^-1)^5, with the ladder's levels in the feedback, 24-bit word, 705.6k, and what breaks it.
Ladder: sign-magnitude 60 ppm (an R26-like class: about -95 dB at full scale, clean at low level) and offset binary 60 ppm.
Cases: naive; known exact; weights known to 1 ppm; known, plus NON-superposing error (each pair of adjacent upper bits
interacts by 1 or 5 ppm of the smaller weight); known but the ladder drifted 1/5 ppm per bit since the measurement; and the
same with an analog noise floor of -118 dBFS in band added, the level at which the R26's dynamic range sits."""
import numpy as np
from ladderlib import *
f0 = 997.0; n = 1 << 17; t = np.arange(n)/FS; rng = np.random.default_rng(8)
idl = 2.0**np.arange(NB)
def out(c, wp, wn, kind, inter=0.0):
    if kind == 0: u = c + HALF; s = np.ones(n); base = -float(HALF); wa = [(u, wp, s)]
    else: m = np.abs(c); base = 0.0; wa = [(m*(c >= 0), wp, 1.0), (m*(c < 0), wn, -1.0)]
    y = np.full(n, base)
    for u, w, sg in wa:
        b = [((u >> k) & 1).astype(float) for k in range(NB)]
        for k in range(NB):
            y += sg*b[k]*w[k]
            if inter and k >= 12 and k + 1 < NB: y += sg*b[k]*b[k+1]*inter*idl[k]*(1 if k % 2 else -1)
    return y
def add_noise(e): return 10*np.log10(10**(e/10) + 10**(-118/10))
print("kind       level   naive | known: exact   1 ppm   exact+interact 1/5 ppm   drift 1/5 ppm | with -118 dBFS analog noise: naive, exact, 1 ppm")
for kind, nm in ((1, "SM 60ppm"), (0, "OB 60ppm")):
    M = []
    for draw in range(8):
        e = rng.normal(0, 6e-5, 2*NB); w = np.concatenate([idl, idl])*(1+e); w1 = np.concatenate([idl, idl])*(1+e+rng.normal(0, 1e-6, 2*NB))
        d1 = w + np.concatenate([idl, idl])*rng.normal(0, 1e-6, 2*NB); d5 = w + np.concatenate([idl, idl])*rng.normal(0, 5e-6, 2*NB)
        R = []
        for db in (-1, -20, -60):
            x = 10**(db/20)*(HALF-1)*np.sin(2*np.pi*f0*t)
            cn = shape(x, rng, 24, 5); ck = shape(x, rng, 24, 5, w, kind); c1 = shape(x, rng, 24, 5, w1, kind)
            f = lambda c, ww, i=0.0: inband(out(c, ww[:NB], ww[NB:], kind, i), f0)[0]
            R.append([f(cn, w), f(ck, w), f(c1, w), f(ck, w, 1e-6), f(ck, w, 5e-6), f(ck, d1), f(ck, d5)])
        M.append(R)
    M = np.median(np.array(M), 0)
    for i, db in enumerate((-1, -20, -60)):
        v = M[i]; print(f"{nm}  {db:4d}  {v[0]:7.1f} |  {v[1]:7.1f} {v[2]:7.1f}    {v[3]:7.1f} {v[4]:7.1f}         {v[5]:7.1f} {v[6]:7.1f} |  {add_noise(v[0]):7.1f} {add_noise(v[1]):7.1f} {add_noise(v[2]):7.1f}", flush=True)
