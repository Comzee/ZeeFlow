#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Which kind of ladder is compatible with the Gustard R26's published measurements (L7Audiolab, 2022, APx555)?
Data used: THD+N at 0 dBFS 1 kHz = -95.0 / -96.3 dB; AES17 dynamic range (tone at -60 dBFS, unweighted) = 116.1 /
116.7 dB, so noise + distortion at -60 dBFS is at most -116 dBFS; stepped linearity read off the graph (below).
Part 1: the linearity curve against two hypotheses, a constant COHERENT addition a (level error 20log(1+a/A)) and
constant NOISE in the analyser's band (10log(1+p/A^2)).
Part 2: a coherent constant addition is what a step of height h LSB at the zero crossing gives (a square wave in
phase with the tone, fundamental 2h/pi): the step the curve corresponds to.
Part 3: Monte Carlo, 300 ladders per class and tolerance: the static in-band error at 0 and -60 dBFS and the level
error at -90 and -100 dBFS, and the share of ladders that meet all the R26 data.  Models only; no noise, no analog
stage, so a class is excluded when it is TOO BAD, not when it is too good at 0 dBFS."""
import numpy as np
from ladderlib import NB, HALF, ob, sm, seg
rng = np.random.default_rng(26)
# read off Linearity-20-2.jpg, mean of the two noise-corrected (NBW) traces, +-0.05 dB above -105 dBFS
L = np.array([-60, -70, -80, -85, -90, -95, -100, -105, -110, -115, -120.0])
E = np.array([.02, .04, .08, .11, .17, .27, .44, .57, 1.08, 1.75, 2.10])
A = 10**(L/20)
print("1. level error (dB): measured, best coherent addition, best noise addition")
aa = 10**(np.arange(-140, -110, .1)/20); m = L >= -110
co = min(aa, key=lambda a: np.sum((20*np.log10(1+a/A[m]) - E[m])**2)); no = min(aa, key=lambda a: np.sum((10*np.log10(1+(a/A[m])**2) - E[m])**2))
for l, e, a in zip(L, E, A): print(f"   {l:6.0f}  {e:5.2f}   {20*np.log10(1+co/a):5.2f}   {10*np.log10(1+(no/a)**2):5.2f}")
print(f"   coherent: a = {20*np.log10(co):.1f} dBFS, rms misfit {np.sqrt(np.mean((20*np.log10(1+co/A[m])-E[m])**2)):.3f} dB (levels >= -110)")
print(f"   noise:    p = {20*np.log10(no):.1f} dBFS, rms misfit {np.sqrt(np.mean((10*np.log10(1+(no/A[m])**2)-E[m])**2)):.3f} dB")
h = co*HALF*np.pi/2
print(f"2. equivalent zero-crossing step: {h:.1f} LSB of 24 bits = {h/HALF*1e6:.2f} ppm of the MSB weight (one-sided excess)")
n = 1 << 14; cyc = 41; fs = 997.0*n/cyc; ph = 2*np.pi*cyc*np.arange(n)/n
def code(db): return np.round(10**(db/20)*(HALF-1)*np.sin(ph)).astype(np.int64)
C = {db: code(db) for db in (0, -60, -90, -100)}
def stat(err, c, lev):
    X = np.fft.rfft(err)*2/n; a = 10**(lev/20)*HALF
    f1 = X[cyc]; hs = np.abs(X[2*cyc:int(20000/997)*cyc+1:cyc])
    g = 20*np.log10(abs(1 + f1/(-1j*a)))
    return 10*np.log10(np.sum(hs**2)/HALF**2 + 1e-30), g
print(f"3. fs {fs/1e3:.0f} kHz; medians over 300 ladders: H2-H20 at 0 dBFS, at -60 dBFS (dBFS); |level error| at -90, -100; share meeting"
      "\n   (a) error at -60 <= -116 dBFS, (b) also |level error| <= 0.3 dB at -90 and <= 0.7 at -100, (c) also error at 0 dBFS <= -94")
for kind in ("OB", "SEG6", "SM"):
    for s in (1e-6, 3e-6, 1e-5, 3e-5, 1e-4, 3e-4):
        R = []
        for _ in range(300):
            if kind == "OB": e = rng.normal(0, s, NB); fn = lambda c: ob(c, e)
            elif kind == "SM": p, q = rng.normal(0, s, NB-1), rng.normal(0, s, NB-1); fn = lambda c: sm(c, p, q)
            else: t, bb = rng.normal(0, s, 63), rng.normal(0, s, NB-6); fn = lambda c: seg(c, t, bb)
            r = {db: stat(fn(c), c, db) for db, c in C.items()}
            g0 = r[0][1]
            R.append((r[0][0], r[-60][0], abs(r[-90][1]-g0), abs(r[-100][1]-g0)))
        R = np.array(R); a = R[:, 1] <= -116; b = a & (R[:, 2] <= .3) & (R[:, 3] <= .7); c = b & (R[:, 0] <= -94)
        md = np.median(R, 0)
        print(f"   {kind:5s} {s*1e6:5.0f} ppm   {md[0]:7.1f} {md[1]:7.1f}   {md[2]:6.2f} {md[3]:6.2f}    {a.mean():5.2f} {b.mean():5.2f} {c.mean():5.2f}", flush=True)
