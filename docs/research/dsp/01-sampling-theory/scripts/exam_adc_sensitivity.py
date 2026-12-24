#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""How much do the alias and Wiener numbers of oversampling-and-reconstruction.md section 4 and
research-front.md Idea 1 depend on the ADC-filter and source models?
For each last-stage decimator (2 fs -> fs, 44.1k): alias/true power in 20-22.05k; MSE against the ideally low-passed
source over 19-22.05k relative to the target, for pass-through, 1/H (consistent), cut above 20k, the flat-prior
filter H/(|H|^2+|Ha|^2) (minimax regret, Eldar) and the Wiener filter; gain of Wiener over pass and over 1/H;
cos(theta) = min |H|/sqrt(|H|^2+|Ha|^2) below fs/2."""
import numpy as np
from scipy.signal import remez, freqz, firwin, kaiserord
fs = 44100.
def eq(p, s, A):
    for N in range(41, 700, 4):
        h = remez(N, [0, p*fs, s*fs, fs], [1, 0], fs=2*fs, maxiter=100)
        w, H = freqz(h, worN=1 << 14, fs=2*fs)
        if 20*np.log10(np.max(np.abs(H[w >= s*fs]))) <= -A: return h
def ka(p, s, A):
    N, b = kaiserord(A, (s-p)); N |= 1
    return firwin(N, (p+s)/2*fs, window=("kaiser", b), fs=2*fs)
M = (("half-band .453/.547 equiripple 100 dB", eq(.453, .547, 100)), ("half-band .453/.547 Kaiser 100 dB", ka(.453, .547, 100)),
     ("asymmetric .47/.58 (Cirrus) 95 dB", eq(.47, .58, 95)), ("asymmetric .458/.581 (AKM) 100 dB", eq(.458, .581, 100)),
     ("wide half-band .42/.58 Kaiser 100 dB", ka(.42, .58, 100)), ("sharp .465/.500 (SRC) Kaiser 120 dB", ka(.465, .5, 120)))
f = np.linspace(19000, 22049, 3000); db = lambda x: 10*np.log10(x)
for nm, h in M:
    w, Hc = freqz(h, worN=1 << 15, fs=2*fs); H = lambda x: np.interp(x, w, np.abs(Hc))
    H1, H2 = H(f), H(fs-f)
    ct = np.min(H1/np.hypot(H1, H2))
    print(f"\n{nm}: {len(h)} taps, H(fs/2) {20*np.log10(H(fs/2)):.2f} dB, cos(theta) {ct:.3f} (error of 1/H at most {20*np.log10(1/ct):.1f} dB above the orthogonal projection)")
    for sl in (0., -24., -48., -96.):
        S = lambda x: (x/20000.)**(sl/3.0103)
        S1, S2, N0 = S(f), S(fs-f), 1e-9
        mse = lambda G: np.abs(G*H1-1)**2*S1+np.abs(G*H2)**2*S2+np.abs(G)**2*N0
        G = dict(pas=np.ones_like(f), inv=1/np.maximum(H1, 1e-2), cut=(f < 20000)*1., flat=H1/(H1**2+H2**2+N0), wie=H1*S1/(H1**2*S1+H2**2*S2+N0))
        r = {k: db(np.sum(mse(g))/np.sum(S1)) for k, g in G.items()}
        b = f >= 20000; al = db(np.sum((H2**2*S2)[b])/np.sum((H1**2*S1)[b]))
        print(f"  slope {sl:4.0f} dB/oct: alias/true {al:6.1f} | pass {r['pas']:6.1f}  1/H {r['inv']:6.1f}  cut {r['cut']:5.1f}  flat-prior {r['flat']:6.1f}  Wiener {r['wie']:6.1f} dB | Wiener gains {r['pas']-r['wie']:4.1f} on pass, {r['inv']-r['wie']:4.1f} on 1/H (10log(1+mean alpha) = {db(1+10**(al/10)):.1f})")
