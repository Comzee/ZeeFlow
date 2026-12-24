#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Settling and slew of a NOS (ZOH) DAC output as a function of update rate.
(a) Linear exponential settling with a code-independent time constant tau is a linear time-invariant filter:
    H(f) = sinc(f/fs) e^{-j pi f/fs} / (1 + j 2 pi f tau): no distortion, only droop and delay.  Printed: the
    extra droop at 20 kHz for tau = T/4, T/2, T at each rate.
(b) Slew limiting (output stage, I/V op-amp) is nonlinear: a step Delta that slews at S V/s loses area
    Delta*|Delta|/(2S) (when |Delta|/S < T).  As an equivalent sample amplitude: e_n = Delta_n|Delta_n| fs/(2S).
    For a sine, Delta ~ A w T, so e ~ A^2 w^2 T /(2S): falls 6 dB per doubling of the rate.
    Simulated: in-band (20 Hz-20 kHz) error re a full-scale sine, 2.83 V peak (2 V rms) output,
    1 kHz and 6 kHz tones at -1 dBFS (the error's component at the tone itself, a gain/phase change, is removed), S = 2, 10, 50 V/us; plus a -60 dBFS 200-350 kHz noise component.
All "computed here"; model, not a measurement."""
import numpy as np
rng = np.random.default_rng(5)
VPK = 2.83
B = 20000.0

def inband_db(e, fs, ref_rms, f0=None):
    n = len(e); w = np.blackman(n)
    if f0 is not None:  # remove the part of e at the tone frequency (a gain/phase change, not distortion)
        t = np.arange(n)/fs
        M = np.stack([np.sin(2*np.pi*f0*t), np.cos(2*np.pi*f0*t), np.ones(n)], 1)
        e = e - M @ np.linalg.lstsq(M, e, rcond=None)[0]
    X = np.fft.rfft((e - e.mean())*w); P = np.abs(X)**2/np.sum(w**2)*2/n
    f = np.fft.rfftfreq(n, 1/fs)
    p = P[(f > 20) & (f < B)].sum()
    return 10*np.log10(p/ref_rms**2)

print("(a) Linear settling, extra droop at 20 kHz (dB) from a one-pole of time constant tau = c*T")
print("rate      c=0.25     c=0.5      c=1       (ZOH droop for comparison)")
for fs in (44100, 176400, 705600, 768000, 1536000):
    T = 1/fs
    row = []
    for c in (0.25, 0.5, 1.0):
        tau = c*T
        row.append(-10*np.log10(1 + (2*np.pi*2e4*tau)**2))
    print(f"{fs:8d}  " + "  ".join(f"{v:9.5f}" for v in row) + f"   {20*np.log10(np.sinc(2e4/fs)):9.5f}")

print("\n(b) Slew-limited steps: in-band error re full-scale sine (dB)")
print("rate     tone    S(V/us)   sine only   sine+(-60dBFS 200-350k noise)   max|step| V   steps>S*T?")
for fs in (44100, 176400, 352800, 705600, 768000, 1536000):
    n = 1 << 18 if fs > 100000 else 1 << 16
    t = np.arange(n)/fs
    for f0 in (1000.0, 6000.0):
        x = 10**(-1/20)*VPK*np.sin(2*np.pi*f0*t)
        if fs >= 600000:
            W = np.fft.rfft(rng.standard_normal(n)); fr = np.fft.rfftfreq(n, 1/fs)
            W[(fr < 200e3) | (fr > 350e3)] = 0
            u = np.fft.irfft(W, n); u *= 10**(-60/20)*VPK/np.sqrt(2)/np.std(u)
        else:
            u = None
        for S in (2e6, 10e6, 50e6):
            out = []
            for sig in (x, None if u is None else x + u):
                if sig is None:
                    out.append(float('nan')); continue
                d = np.diff(sig, prepend=sig[0])
                e = d*np.abs(d)*fs/(2*S)
                out.append(inband_db(e, fs, VPK/np.sqrt(2), f0))
            d = np.diff(x)
            print(f"{fs:8d} {f0:7.0f} {S/1e6:7.0f}   {out[0]:9.1f}   {out[1]:9.1f}                      {np.abs(d).max():8.4f}   {np.abs(d).max()/S > 1/fs}")
