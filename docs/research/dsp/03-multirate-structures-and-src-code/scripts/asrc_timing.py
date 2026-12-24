#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""asrc_timing.py: error of choosing the nearest of 2^b phases (and of a timing step in general).
Closed form: rms error re the tone = 2 pi f T/sqrt(12), T = 1/(2^b fs) (uniform error); the sum over all zero-order-hold images gives the same.
Run: python3 asrc_timing.py > asrc_timing.out"""
import numpy as np
fs = 44100.; f = 20000.
for F, b in ((44100., 16), (50000., 16)):
    T = 1 / (2 ** b * F); a = 20 * np.log10(2 * np.pi * f * T / np.sqrt(12)); r = f * T; im = 10 * np.log10(2 * r * r * sum(1 / k ** 2 for k in range(1, 100000)))
    rng = np.random.default_rng(1); t = rng.random(1 << 20) * 10; e = np.sin(2 * np.pi * f * np.rint(t / T) * T) - np.sin(2 * np.pi * f * t)
    print(f"2^{b} phases at {F:.0f} Hz, 20 kHz tone: step {T*1e12:.1f} ps; closed form {a:.2f} dB, ZOH image sum {im:.2f} dB, simulated {10*np.log10(np.mean(e**2)/.5):.2f} dB; first image pair only {10*np.log10(2*r*r):.2f}")
print("bits of the fractional position (uniform step of 1/2^b input period, 44.1k input, 20 kHz full scale), rms error target -> step, bits")
for E in (-100, -120, -144, -150, -180):
    T = 10 ** (E / 20) * np.sqrt(12) / (2 * np.pi * f); print(f"  {E} dB: rms {T/np.sqrt(12)*1e12:.4f} ps, step {T*1e12:.4f} ps, {-np.log2(T*fs):.1f} bits")
