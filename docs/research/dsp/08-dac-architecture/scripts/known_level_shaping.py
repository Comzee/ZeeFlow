#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Idea test: a noise shaper that knows the ladder's real bit weights ("known-level" or mismatch-aware noise shaping).
A binary ladder with weight errors e_k has output L(c) = sum_k b_k(c) 2^k (1+e_k) (offset binary). An ordinary
noise shaper feeds back e = Q(v) - v computed with NOMINAL levels, so the ladder's INL L(c) - c reaches the output
unshaped. If the shaper instead quantises to the nearest ACTUAL level and feeds back e = L(c) - v, the INL becomes
part of the shaped error and leaves the audio band.  Residual: errors in our knowledge of e_k are not shaped.
Model: 24-bit offset-binary ladder, untrimmed Gaussian weight errors sigma; 705.6 kHz; 997 Hz tone; NTF (1-z^-1)^3;
TPDF dither inside the loop.  In-band (20 Hz-20 kHz) THD+N re full-scale sine, fundamental removed by LS fit.
Memory: a 2^24 table of levels (128 MB) and its sort order.  Computed here; a model, not a measurement."""
import numpy as np
rng = np.random.default_rng(3)
NB = 24; HALF = 2**(NB-1); FSC = HALF - 1
fs = 705600.0; n = 1 << 17; f0 = 997.0; B = 20000.0

def level_table(e):
    codes = np.arange(2**NB, dtype=np.int64)
    L = np.zeros(2**NB)
    for k in range(NB):
        L += ((codes >> k) & 1) * (2.0**k) * (1 + e[k])
    return L - HALF   # indexed by offset-binary code u = c + HALF

def thdn(y, fs):
    t = np.arange(len(y))/fs
    M = np.stack([np.sin(2*np.pi*f0*t), np.cos(2*np.pi*f0*t), np.ones(len(y))], 1)
    r = y - M @ np.linalg.lstsq(M, y, rcond=None)[0]
    w = np.blackman(len(r)); X = np.fft.rfft(r*w); P = np.abs(X)**2/np.sum(w**2)*2/len(r)
    f = np.fft.rfftfreq(len(r), 1/fs)
    return 10*np.log10(P[(f > 20) & (f < B)].sum()/(0.5*FSC**2))

def run(x, Lreal, mode, Lknown=None, sortidx=None, Lsorted=None):
    """mode: 'tpdf' (no shaping), 'ns' (nominal-level shaping), 'kl' (known-level shaping using Lknown)."""
    a1, a2, a3 = -3.0, 3.0, -1.0
    e1 = e2 = e3 = 0.0
    out = np.empty(len(x))
    d = rng.random(len(x)) - rng.random(len(x))
    for i in range(len(x)):
        if mode == 'tpdf':
            c = int(np.floor(x[i] + d[i] + 0.5))
            c = min(max(c, -HALF), FSC); out[i] = Lreal[c + HALF]; continue
        v = x[i] + a1*e1 + a2*e2 + a3*e3
        if mode == 'ns':
            c = int(np.floor(v + d[i] + 0.5)); c = min(max(c, -HALF), FSC)
            yq = float(c)                        # what the shaper believes it output
        else:
            tgt = v + d[i]
            j = int(np.searchsorted(Lsorted, tgt))
            j = min(max(j, 1), len(Lsorted) - 1)
            j = j if abs(Lsorted[j] - tgt) < abs(Lsorted[j-1] - tgt) else j - 1
            u = int(sortidx[j]); c = u - HALF
            yq = Lknown[u]                       # the level the shaper believes the ladder makes
        e3, e2, e1 = e2, e1, yq - v
        out[i] = Lreal[c + HALF]
    return out

t = np.arange(n)/fs
print("sigma_w   level    ideal-TPDF   TPDF      NS3-nominal   NS3-known-exact   NS3-known(0.1ppm err)   NS3-known(1ppm err)")
for sigma in (1e-5, 1e-4):
    e = rng.normal(0, sigma, NB)
    Lreal = level_table(e)
    rows = {}
    for amp in (-1.0, -20.0, -60.0):
        x = 10**(amp/20)*FSC*np.sin(2*np.pi*f0*t)
        r = []
        ideal = np.arange(-HALF, HALF, dtype=float)  # ideal ladder table indexed by u
        r.append(thdn(run(x, ideal, 'tpdf'), fs))
        r.append(thdn(run(x, Lreal, 'tpdf'), fs))
        r.append(thdn(run(x, Lreal, 'ns'), fs))
        for kerr in (0.0, 1e-7, 1e-6):
            ek = e + rng.normal(0, kerr, NB) if kerr else e
            Lk = level_table(ek) if kerr else Lreal
            idx = np.argsort(Lk, kind='stable'); Ls = Lk[idx]
            r.append(thdn(run(x, Lreal, 'kl', Lk, idx, Ls), fs))
            del idx, Ls
        print(f"{sigma:7.0e}  {amp:6.0f}   " + "  ".join(f"{v:10.1f}" for v in r), flush=True)
