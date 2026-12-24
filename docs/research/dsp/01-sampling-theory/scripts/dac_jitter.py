#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""White (edge-independent) clock jitter at an NRZ DAC: multibit PCM vs 1-bit streams (computed here, topic 01).
Model (derived in converter-chain.md section 6): each output edge m carries an error pulse of area dx_m * tau_m,
tau_m iid with std s. The error is an impulse train at rate fs with two-sided PSD fs*E[dx^2]*s^2, so the power in
a two-sided band of 2B is 2B*fs*E[dx^2]*s^2.
 - multibit, oversampled smooth signal: dx ~ x'(t)/fs -> in-band power = (2B/fs) E[x'^2] s^2 (sampling-jitter law
   times the in-band share). Pass 2: the multibit rows now use the exact step power of a full-scale sine,
   E[dx^2] = 1 - cos(2 pi f/fs), instead of the derivative approximation (2 pi f/fs)^2/2, which overstated the
   error at 44.1k by 3.2 dB for a 20 kHz tone (exact at 705.6k to 0.01 dB).
 - 1-bit +-1 stream with transition probability p: E[dx^2] = 4p (p = 0.5 assumed). Signal: sine at 50 %% modulation.
Run: python3 dac_jitter.py"""
import math
B = 20e3
for s_ps in (100.0, 10.0, 1.0):
    s = s_ps * 1e-12
    print(f"white jitter {s_ps:g} ps rms per edge:")
    for fs in (44100.0, 705600.0):
        for f in (10e3, 20e3):
            P = 2 * B * fs * (1 - math.cos(2 * math.pi * f / fs)) * s * s
            snr = 10 * math.log10(0.5 / P)
            print(f"   multibit PCM at {fs/1e3:7.1f}k, full-scale {f/1e3:g} kHz sine: in-band SNR {snr:6.1f} dB")
    for name, fs in (("DSD64", 2.8224e6), ("DSD128", 5.6448e6), ("DSD256", 11.2896e6), ("DSD1024", 45.1584e6)):
        P = 2 * B * fs * (4 * 0.5) * s * s
        sig = 0.5 * 0.5 ** 2
        print(f"   1-bit {name:7s} ({fs/1e6:6.3f} MHz), -6 dB sine: in-band SNR {10*math.log10(sig/P):6.1f} dB")
