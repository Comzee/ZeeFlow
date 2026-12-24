#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""US 10,892,774 (Yoneya, Nagoya Institute of Technology), numerical example repeated.  Script for frontier-quantisation.md section 3.

Patent: y = round(u) + w, w from {-m..m}, chosen by moving horizon N = 4 to minimise the filtered error; 44.1 kHz, 10 bits, sine of
-0.19 dBFS near 17.7 kHz.  Reported: total unweighted error 0.72 LSB rms (m = 1) against 1.89 for the ordinary error-feedback shaper.
Not reported: the weighted error, the quantity both schemes minimise.  The target (Fig. 5) is rebuilt from its zeros: 0, 4.5, 11 kHz,
FIR, 5th order (peak 23 dB; predicted total 1.86 LSB).  Zero radius 0.9995 keeps 1/NTF stable; it is a choice made here.
Weighted error: mean r^2, r = e/NTF; 1/12 = rounding in the loop; 1/(2 pi e) = sphere bound.
Run: python3 yoneya_lookahead.py
"""
import numpy as np
fs = 44100.; T = 16384; R = .9995
z = [R]
for f in (4500., 11000.): z += [R * np.exp(2j * np.pi * f / fs), R * np.exp(-2j * np.pi * f / fs)]
c = np.real(np.poly(z)); p = len(c) - 1                       # e = NTF r  ->  r_n = e_n - sum c_k r_{n-k}
print("NTF", np.round(c, 4), f" power gain {10*np.log10(np.sum(c**2)):.2f} dB, predicted total of plain shaper {np.sqrt(np.sum(c**2)/12):.2f} LSB rms")
u = 511.5 * 10 ** (-.19 / 20) * np.sin(2 * np.pi * 17700.37 * np.arange(T) / fs)
d0 = np.random.default_rng(1).uniform(-.5, .5, T) + np.random.default_rng(2).uniform(-.5, .5, T)

def run(m, N, d=None):
    """m = None: any integer (the 4 nearest to the target per node); else round(u) + {-m..m}"""
    d = np.zeros(T) if d is None else d
    h = np.zeros(p); E = np.empty(T); r_ = np.empty(T); ru = np.round(u); w = None if m is None else np.arange(-m, m + 1.)
    for n in range(T):
        H = h[None, :]; cost = np.zeros(1); first = None
        for j in range(min(N, T - n)):
            s = -H @ c[1:]                                        # r if e = 0
            if w is None:
                y0 = np.floor(u[n + j] - s - d[n + j]); y = (y0[:, None] + np.arange(-1, 3)) if N > 1 else np.round(u[n + j] - s - d[n + j])[:, None]
            else: y = np.tile(ru[n + j] + w, (len(H), 1))
            e = y - u[n + j]; r = e + s[:, None]; K = y.shape[1]
            cost = (cost[:, None] + (r + d[n + j]) ** 2).ravel()
            first = y.ravel() if first is None else np.repeat(first, K)
            H = np.column_stack([r.ravel(), np.repeat(H[:, :-1], K, axis=0)])
        y = first[np.argmin(cost)]; e = y - u[n]; r = e - h @ c[1:]
        h = np.concatenate([[r], h[:-1]]); E[n] = e; r_[n] = r
    return E, r_

win = np.blackman(T - 1000); f = np.fft.rfftfreq(T - 1000, 1 / fs)
def bands(e):
    X = np.abs(np.fft.rfft(e[1000:] * win)) ** 2 * 2 / np.sum(win ** 2) / (T - 1000)
    return [10 * np.log10(X[(f >= a) & (f < b)].sum()) for a, b in ((0, 6000), (6000, 12000), (12000, 15000), (15000, 22051))]

print(f"{'scheme':44s} total rms  peak |e|   weighted mean r^2 (dB re 1/12)   error power dB re 1 LSB^2 in 0-6 / 6-12 / 12-15 / 15-22 kHz")
base = None
for lab, m, N, d in (("plain shaper (N = 1, any integer)", None, 1, None), ("any integer, N = 4", None, 4, None),
                     ("patent: w in -1..1, N = 4", 1, 4, None), ("patent: w in -2..2, N = 4", 2, 4, None), ("patent: w in -4..4, N = 4", 4, 4, None),
                     ("w in -1..1, N = 8", 1, 8, None), ("plain shaper, TPDF dither", None, 1, d0), ("w in -1..1, N = 4, TPDF in the cost", 1, 4, d0)):
    e, r = run(m, N, d); q = np.mean(r[1000:] ** 2)
    print(f"{lab:44s} {np.sqrt(np.mean(e[1000:]**2)):8.2f}  {np.abs(e[1000:]).max():7.2f}   {q:8.4f} ({10*np.log10(12*q):6.2f} dB)      " + " / ".join(f"{b:6.1f}" for b in bands(e)), flush=True)

# Does an ordinary shaper with a gentler curve reach the same trade?  Best linear NTF for "weighted + lam * total" error: with
# V = 1/|T|^2 + lam, |NTF|^2 = exp(mean log V)/V (Gerzon-Craven: mean log |NTF|^2 = 0).  Seed noise 1/12, no overload.
ph = 2 * np.pi * (np.arange(200000) + .5) / 400000
T2 = np.abs(np.polyval(c, np.exp(1j * ph))) ** 2
print("best ordinary (linear) shaper with a limit on total noise, same weighting:")
for lam in (0, .003, .01, .03, .06, .1, .2, .4):
    V = 1 / T2 + lam; G = np.exp(np.mean(np.log(V))) / V
    print(f"  lam {lam:5.3f}: total {np.sqrt(G.mean()/12):5.2f} LSB rms, weighted {10*np.log10(np.mean(G/T2)):5.2f} dB re 1/12")
