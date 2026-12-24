#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Idea 1 of research-front.md, first numbers (computed here, topic 01).
Target: the acoustic signal ideally low-passed at fs/2 = 22.05 kHz. Observation in the band f < fs/2 (ADC-direct
44.1k file, decimator H as in adc_band_edge.py, PCM1804-class): Y(f) = H(f) S(f) + H(fs - f) S(fs - f) (+ noise N).
Signal model: independent components, power spectrum S(f) ~ (f/20k)^(slope/3.01) (slope in dB/oct), plus a white
noise floor N (dBFS/Hz-relative, given below). Playback gain G(f) on 19-22.05 kHz; MSE(f) = |G H(f) - 1|^2 S(f)
+ |G H(fs-f)|^2 S(fs-f) + |G|^2 N. Compare, integrated over 19-22.05 kHz and relative to the target energy there:
  (a) Nyquist pass-through G = 1, (b) passband-corrected G = 1/H (capped at +20 dB), (c) cut G = 0 above 20 kHz
  (G = 1 below), (d) Wiener G = conj(H) S / (|H|^2 S + |H(fs-f)|^2 S(fs-f) + N).
Run: python3 wiener_transition.py"""
import numpy as np
from scipy.signal import remez, freqz
fs = 44100.0
h = remez(131, [0, 0.453*fs, 0.547*fs, fs], [1, 0], fs=2*fs)
w, Hc = freqz(h, worN=1 << 16, fs=2*fs)
H = lambda f: np.interp(f, w, np.abs(Hc))
f = np.linspace(19000, 22049, 4000)
for slope in (0.0, -12.0, -24.0):
    for Ndb in (-60.0, -90.0):
        S = lambda x: (x/20000.0) ** (slope/3.0103)
        N = 10 ** (Ndb/10) * np.ones_like(f)      # relative to S(20k) = 1
        S1, S2, H1, H2 = S(f), S(fs - f), H(f), H(fs - f)
        def mse(G):
            return np.abs(G*H1 - 1)**2*S1 + np.abs(G*H2)**2*S2 + np.abs(G)**2*N
        Ga = np.ones_like(f)
        Gb = np.minimum(1/np.maximum(H1, 1e-12), 10.0)
        Gc = (f < 20000).astype(float)
        Gd = H1*S1/(H1**2*S1 + H2**2*S2 + N)
        tgt = np.sum(S1)
        r = {k: 10*np.log10(np.sum(mse(G))/tgt) for k, G in (("pass", Ga), ("1/H", Gb), ("cut20k", Gc), ("Wiener", Gd))}
        hi = f >= 21000
        r2 = {k: 10*np.log10(np.sum(mse(G)[hi])/np.sum(S1[hi])) for k, G in (("pass", Ga), ("1/H", Gb), ("cut20k", Gc), ("Wiener", Gd))}
        print(f"slope {slope:+.0f} dB/oct, noise {Ndb:.0f} dB: error re target, 19-22.05k: " +
              ", ".join(f"{k} {v:6.1f} dB" for k, v in r.items()) + " | 21-22.05k: " +
              ", ".join(f"{k} {v:6.1f}" for k, v in r2.items()))
