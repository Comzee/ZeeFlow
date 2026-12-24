#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""In-band error from white (random) clock jitter on an NRZ or RTZ DAC, by output format and rate.
Model (derived in jitter-and-error-mechanisms.md section 2): an NRZ DAC whose n-th edge is late by d_n
adds an impulse of area (x_n - x_{n-1}) d_n.  With d_n white (rms s), independent of x, the error PSD is
flat, two-sided fs*s^2*E[dx^2]; in-band power (|f|<B) = 2*B*fs*s^2*E[dx^2].  RTZ: both edges of every pulse
carry x_n, error area x_n (d_rise - d_fall): power 2*B*fs*2*s^2*E[x^2] for independent edge jitter.
Results are in dB relative to a full-scale sine of the format (PCM: amplitude 1; DSD: 0.5 of the rail, the
SACD 0 dB level).  A Monte-Carlo check of the formula is printed at the end."""
import numpy as np
from math import comb
B = 20000.0
sigmas = (1e-12, 10e-12, 100e-12)

def report(name, fs, Edx2, Psig):
    out = []
    for s in sigmas:
        P = 2*B*fs*s*s*Edx2
        out.append(10*np.log10(P/Psig))
    print(f"{name:58s} fs={fs/1e3:8.1f}k E[dx^2]={Edx2:10.3e}  " + "  ".join(f"{v:7.1f}" for v in out))

print("In-band (20 kHz) jitter error relative to a full-scale sine, dB, for white jitter rms = 1 ps / 10 ps / 100 ps")
f0 = 10000.0
q24 = 2.0/2**24
for fs in (44100, 88200, 176400, 352800, 705600, 768000, 1536000):
    w = 2*np.pi*f0/fs
    Edx2_sig = 2*0.5*(2*np.sin(w/2))**2/2  # A=1: dx amplitude 2 sin(w/2) -> mean square 2 sin^2(w/2)
    Edx2_sig = 2*np.sin(w/2)**2
    report(f"PCM NRZ, 10 kHz 0 dBFS sine only", fs, Edx2_sig, 0.5)
print()
for fs in (705600, 768000):
    w = 2*np.pi*f0/fs
    sig = 2*np.sin(w/2)**2
    tpdf = 2*(q24**2/4)               # TPDF-dithered 24-bit requantisation: total noise q^2/4, white
    report("PCM NRZ 24-bit TPDF: dither term only", fs, tpdf, 0.5)
    for N in (3, 5, 9):
        v = (q24**2/4)*comb(2*N+2, N+1)  # (1-z^-1)^N shaped TPDF noise, then one more difference
        report(f"PCM NRZ 24-bit binomial (1-z^-1)^{N} shaped noise term", fs, v, 0.5)
    # shaped noise of -60 dBFS rms concentrated 200-350 kHz (a stress case)
    rms = 10**(-60/20)*1/np.sqrt(2)  # dBFS relative to full-scale sine rms
    f = np.linspace(200e3, 350e3, 1000)
    gain = np.mean(4*np.sin(np.pi*f/fs)**2)
    report("PCM NRZ, -60 dBFS shaped noise in 200-350 kHz (a stress case)", fs, rms**2*gain, 0.5)
    report("PCM RTZ (independent edges), 10 kHz 0 dBFS sine", fs, 2*0.5, 0.5)
print()

def dsm2(x):
    """second-order 1-bit delta-sigma (Boser-Wooley style), returns +-1 sequence"""
    i1 = i2 = 0.0; y = np.empty_like(x)
    for n, xn in enumerate(x):
        v = 1.0 if i2 >= 0 else -1.0
        y[n] = v
        i1 += xn - v
        i2 += i1 - 2*v
    return y

rng = np.random.default_rng(1)
for k, name in ((64, "DSD64"), (128, "DSD128"), (256, "DSD256"), (512, "DSD512")):
    fs = 44100*k
    n = 200000
    t = np.arange(n)/fs
    x = 0.5*np.sin(2*np.pi*1000*t)
    y = dsm2(x)
    dy = np.diff(y)
    report(f"{name} 1-bit NRZ, 2nd-order DSM, 1 kHz at 0 dB SACD", fs, np.mean(dy**2), 0.125)
    for M in (8, 32):
        h = np.ones(M)/M
        z = np.convolve(y, h, mode="valid")
        report(f"{name} through {M}-tap boxcar semi-digital FIR (same clock)", fs, np.mean(np.diff(z)**2), 0.125)
    print(f"   transition density {np.mean(dy!=0):.3f}")
print()
# multibit 64fs, 5-level 3rd-order DS LSB = FS/64 (PCM1792-like), approximate as (1-z^-1)^3 shaped uniform noise
q = 2.0/64
report("64fs multibit, 3rd-order shaped, step FS/64 (PCM1792-like)", 64*44100, (q*q/12)*comb(8, 4), 0.5)
report("128fs multibit, 3rd-order shaped, step FS/64", 128*44100, (q*q/12)*comb(8, 4), 0.5)

# Monte-Carlo check of the formula: PCM 705.6k sine, compute error sequence a_n = dx_n d_n and its in-band power
fs = 705600; n = 1 << 20; s = 100e-12
t = np.arange(n)/fs
x = np.sin(2*np.pi*f0*t)
dx = np.diff(x, prepend=x[0])
d = rng.normal(0, s, n)
a = dx*d*fs           # impulse areas expressed as sample amplitudes (area/T)
A = np.fft.rfft(a*np.hanning(n))/np.sqrt(np.sum(np.hanning(n)**2))
fr = np.fft.rfftfreq(n, 1/fs)
P_inband = 2*np.sum(np.abs(A[fr < B])**2)/n   # mean-square in band of the sequence
pred = 2*B*fs*s*s*np.mean(dx**2)
# the sequence a (amplitude units, rate fs) carries power mean(a^2); its in-band share is 2B/fs
print(f"\nMC check (100 ps, 705.6k, 10 kHz): simulated in-band {10*np.log10(P_inband/0.5):.2f} dB, formula {10*np.log10(pred/0.5):.2f} dB")
