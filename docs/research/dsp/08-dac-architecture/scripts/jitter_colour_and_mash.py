#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Jitter with a spectrum instead of one rms number.
A. Two jitter processes with the SAME rms and the SAME density respectively, at 44.1k and 705.6k: the rate law of
   white jitter comes from holding the rms fixed while its bandwidth fs/2 grows; at fixed density (s/rtHz) the in-band
   error of an NRZ PCM tone does not depend on the rate.
B. The CM4's PCM bit clock through the BCM2711 clock manager's MASH-1 fractional divider (PLLD 750 MHz): edge k falls
   on PLLD cycle floor(k D + phase), D = DIVI + DIVF/4096; the word clock is every 64th edge.  Exact sequence, and the in-band
   error of an NRZ ladder clocked by it.  Also: DIVF rounded to a multiple of 64 (whole PLLD cycles per frame).
C. What the R26's raised NOS floor in L7Audiolab's 20 kHz FFT would mean as white jitter."""
import numpy as np
from math import gcd
rng = np.random.default_rng(3); B = 2e4
def err_db(dt, fs, f0, det=True):
    n = len(dt); x = np.sin(2*np.pi*f0*np.arange(n)/fs); a = -np.diff(x, prepend=np.sin(-2*np.pi*f0/fs))*dt*fs
    w = np.blackman(n); X = np.abs(np.fft.rfft(a*w))**2/np.sum(w**2)*2/n; f = np.fft.rfftfreq(n, 1/fs)
    m = (f > 20) & (f < B) & (np.abs(f - f0) > 40)
    return 10*np.log10(X[m].sum()/.5 + 1e-30), X, f
print("A. 10 kHz 0 dBFS, in-band error dB")
for lab, dens in (("same rms 100 ps, white to fs/2", None), ("same density 100 ps in 22.05 kHz (0.673 ps/rtHz)", 100e-12/np.sqrt(22050))):
    r = []
    for fs, n in ((44100., 1 << 16), (176400., 1 << 18), (705600., 1 << 20)):
        s = 100e-12 if dens is None else dens*np.sqrt(fs/2)
        r.append(f"{fs/1e3:.1f}k {err_db(rng.normal(0, s, n), fs, 1e4)[0]:7.1f} (rms {s*1e12:.0f} ps)")
    print(f"   {lab:50s} " + "   ".join(r))
print("B. MASH-1 bit clock from 750 MHz: word-clock error and in-band error of an NRZ ladder latched by it")
F = 750e6
def lr(DI, DF, n):
    N = DI*4096 + DF; k = 64*np.arange(n, dtype=np.int64); e = k*N//4096; return e/F, F*4096/N/64   # edge times, average rate
def run(DI, DF, lab):
    n = 1 << 18; t, fs = lr(DI, DF, n); dt = t - np.arange(n)/fs; dt -= dt.mean(); step = 64*DF % 4096; per = 4096//gcd(step, 4096) if step else 1
    o = [f"{f0/1e3:.0f}k {err_db(dt, fs, f0)[0]:7.1f}" for f0 in (997., 1e4, 19e3)]
    e, X, f = err_db(dt, fs, 1e4); pk = np.argsort(np.where((f > 20) & (f < B) & (np.abs(f-1e4) > 40), X, 0))[-1]; sp = 10*np.log10(X[max(0, pk-3):pk+4].sum()/.5+1e-30)
    print(f"   {lab:26s} D={DI}+{DF}/4096 fs {fs:11.2f}  rms {dt.std()*1e12:6.1f} ps  pattern {per:3d} frames, lines every {fs/per/1e3:7.3f} kHz   in band: " + " ".join(o) + f"   worst line (10k tone) {f[pk]/1e3:.2f} kHz {sp:.1f} dB")
for lab, a in (("44.1k", (265, 2995)), ("176.4k", (66, 1772)), ("352.8k", (33, 886)), ("384k", (30, 2120)), ("705.6k stock", (16, 2491)), ("768k stock", (15, 1060)),
               ("705.6k, DIVF 2496 (x64)", (16, 2496)), ("352.8k, DIVF 896 (x64)", (33, 896)), ("705.6k, DIVF 2496-32", (16, 2464))): run(*a, lab)
print("C. white jitter that gives a 20 kHz 0 dBFS tone at 48k an in-band error of X dB:")
for X in (-100, -97, -94, -90): print(f"   {X} dB: {np.sqrt(10**(X/10)*.5/(2*B*48000*2*np.sin(np.pi*2e4/48e3)**2))*1e12:.0f} ps rms")
