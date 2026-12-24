#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Also: a DC offset of about -63 dBFS added before the ladder (the Philips SAA7220P/B trick for the TDA1541A).
Test of a practitioner's rule ("set DAC bits to SINAD/6 and use a high-order shaper on a NOS R2R DAC; it measurably
improves linearity", GoldenSound's HQPlayer guide) inside our ladder models.  24-bit offset-binary ladder, 705.6k,
997 Hz at -1, -60 and -90 dBFS.  Outputs: 24-bit TPDF; 16-bit TPDF; 16-bit with a 5th-order error-feedback shaper
(NTF (1-z^-1)^5, standing in for a high-order shaper).
Error models applied to the codes: (S) static weight errors, relative sigma 1e-4 or 1e-5 on every bit (R-2R: same
relative tolerance per bit); (I) weight-scaled per-toggle injection (as glitch_models.py, illustrative scale).  In-band 20 Hz-20 kHz error re FS,
tone removed by LS fit, and the level error of the tone itself (dB) for the linearity question.  Model only."""
import numpy as np
rng = np.random.default_rng(11)
NB = 24; HALF = 2**(NB-1); fs = 705600.0; n = 1 << 18; f0 = 997.0
t = np.arange(n)/fs

def ladder(u, e):
    out = np.zeros(len(u))
    for k in range(NB):
        out += ((u >> k) & 1) * (2.0**k) * (1 + e[k])
    return out - HALF

def injection(u, q):
    d = np.zeros(len(u))
    for k in range(NB):
        b = (u >> k) & 1
        d += np.abs(np.diff(b, prepend=b[0])) * q[k]
    return d

def analyse(y, amp):
    M = np.stack([np.sin(2*np.pi*f0*t), np.cos(2*np.pi*f0*t), np.ones(n)], 1)
    c = np.linalg.lstsq(M, y, rcond=None)[0]
    r = y - M @ c
    w = np.blackman(n); P = np.abs(np.fft.rfft(r*w))**2/np.sum(w**2)*2/n
    f = np.fft.rfftfreq(n, 1/fs)
    err = 10*np.log10(P[(f > 20) & (f < 20000)].sum()/(0.5*(HALF-1)**2))
    lvl = 20*np.log10(np.hypot(c[0], c[1])/amp)
    return err, lvl

def quantise(x, bits, order):
    step = 2.0**(NB - bits)
    d = (rng.random(n) - rng.random(n))
    if order == 0:
        q = np.floor(x/step + d + 0.5)*step
    else:
        from math import comb
        coef = np.array([-(-1)**k*comb(order, k) for k in range(1, order+1)], float)  # e-feedback: v = x - sum c_k e[n-k]
        q = np.empty(n); hist = np.zeros(order)
        for i in range(n):
            v = x[i]/step - np.dot(coef, hist)
            qi = np.floor(v + d[i] + 0.5)
            hist = np.roll(hist, 1); hist[0] = qi - v
            q[i] = qi
        q = q*step
    return np.clip(q, -HALF, HALF-1).astype(np.int64)

E = {1e-4: rng.normal(0, 1e-4, NB), 1e-5: rng.normal(0, 1e-5, NB)}
qinj = 10e-12*fs*(2.0**np.arange(NB))      # weight-scaled injection area -> amplitude units (LSB), illustrative
print("level  output      1e-4:err  1e-4:lvl  1e-5:err  1e-5:lvl   I:err   toggles/s")
for amp_db in (-1.0, -60.0, -90.0):
    amp = 10**(amp_db/20)*(HALF-1)
    x = amp*np.sin(2*np.pi*f0*t)
    OFF = round((HALF-1)*10**(-63/20))   # Philips SAA7220P/B-style DC offset: major carry moved to about -63 dB
    for name, bits, order, off in (("24b TPDF", 24, 0, 0), ("24b NS5", 24, 5, 0), ("20b NS5", 20, 5, 0), ("16b TPDF", 16, 0, 0), ("16b NS5", 16, 5, 0), ("24b+offs", 24, 0, OFF)):
        u = quantise(x + off, bits, order) + HALF
        a = analyse(ladder(u, E[1e-4]), amp); b = analyse(ladder(u, E[1e-5]), amp)
        inj = injection(u, qinj); ii = analyse((u - HALF) + inj - inj.mean(), amp)
        tog = sum(np.abs(np.diff((u >> k) & 1)).sum() for k in range(NB))/n*fs
        print(f"{amp_db:5.0f}  {name:9s}  {a[0]:7.1f}  {a[1]:+7.2f}  {b[0]:7.1f}  {b[1]:+7.2f}  {ii[0]:7.1f}  {tog:9.3g}", flush=True)
