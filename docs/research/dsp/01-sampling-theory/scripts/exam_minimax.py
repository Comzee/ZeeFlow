#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""How exact is delta = exp(-pi D/2)/(pi sqrt D)?  (time-frequency-limits.md section 2)
1. The polynomial theorem (Eremenko-Yuditskii 2007 Thm 1) for a filter with its edge at fs/4: N = 4m+3 taps,
   a = sin(pi df/fs), delta = L_m(a)/2 = (1-a)/(2 sqrt(pi a m)) ((1-a)/(1+a))^m; against the isolated-edge form with
   D = (N-1) df/fs, against scipy's Remez, and against the best Kaiser window (asymptotically twice the optimum,
   Fuchs-Kaiser-Landau in Shen-Strang 1999).
2. An edge anywhere: the exponent is the critical value of the Green function of the complement of the two bands in
   x = cos w (Fuchs; Shen-Strang 1999; Eremenko-Yuditskii 2011).  Ratio to the isolated-edge value for our filters."""
import numpy as np
from scipy.signal import remez, freqz
from scipy.integrate import quad
from scipy.special import i0
db = lambda x: 20*np.log10(x)
print("1. edge at fs/4: theorem, isolated-edge formula, Remez, best Kaiser (dB)")
for N in (203, 403):
    m = (N-3)//4
    for D in (4., 6., 8., 10.):
        df = D/(N-1); a = np.sin(np.pi*df)
        thm = (1-a)/(2*np.sqrt(np.pi*a*m))*((1-a)/(1+a))**m
        iso = np.exp(-np.pi*D/2)/(np.pi*np.sqrt(D))
        fp, fs = 0.25-df/2, 0.25+df/2
        w = np.concatenate([np.linspace(0, fp, 6000), np.linspace(fs, .5, 6000)])
        want = (w <= fp).astype(float); n = np.arange(N)-(N-1)/2
        C = np.cos(2*np.pi*np.outer(w[::3], n))
        try:
            h = remez(N, [0, fp, fs, .5], [1, 0], fs=1.0, maxiter=200, grid_density=32)
            pm = db(np.max(np.abs(C@h-want[::3])))
        except Exception:
            pm = float('nan')
        best = 0
        for b in np.linspace(.94, 1.04, 41)*np.pi*D/2:
            k = np.sinc(.5*n)*.5*i0(b*np.sqrt(np.clip(1-(2*n/(N-1))**2, 0, 1)))/i0(b)
            best = min(best, db(np.max(np.abs(C@k-want[::3]))))
        print(f"  N={N} D={D:4.1f}: theorem {db(thm):7.2f}  isolated {db(iso):7.2f}  Remez {pm:7.2f}  Kaiser {best:7.2f}  Kaiser-isolated {best-db(iso):5.2f}")
print("2. exponent beta/(dw/2) for real filters, and dB error at 200 dB from using pi D/2")
def beta(fp, fs):
    xp, xs = np.cos(2*np.pi*fp), np.cos(2*np.pi*fs)
    # g'(x) = (c-x)/sqrt((xp-x)(x-xs)(1-x)(1+x)) on the gap; x = mid + half sin(t)
    mid, hal = (xp+xs)/2, (xp-xs)/2
    r = lambda t: 1/np.sqrt((1-(mid+hal*np.sin(t)))*(1+(mid+hal*np.sin(t))))
    I0 = quad(r, -np.pi/2, np.pi/2, epsabs=0, epsrel=1e-12)[0]
    I1 = quad(lambda t: np.sin(t)*r(t), -np.pi/2, np.pi/2, epsabs=1e-16)[0]
    s = I1/I0
    return hal*quad(lambda t: (s-np.sin(t))*r(t), -np.pi/2, np.arcsin(s), epsrel=1e-12)[0]
for name, p, s, F in (("20-22.05k at 88.2k", 20e3, 22.05e3, 88.2e3), ("20-22.05k at 705.6k", 20e3, 22.05e3, 705.6e3),
                      ("21-22.05k at 705.6k", 21e3, 22.05e3, 705.6e3), ("20-24.1k at 705.6k", 20e3, 24.1e3, 705.6e3),
                      ("20-60k at 705.6k", 20e3, 60e3, 705.6e3), ("quarter-band 0.2-0.3", .2, .3, 1.)):
    q = beta(p/F, s/F)/(np.pi*(s-p)/F)
    print(f"  {name:22s}: ratio {q:.6f}  -> {200*(q-1):+.2f} dB at 200 dB")
