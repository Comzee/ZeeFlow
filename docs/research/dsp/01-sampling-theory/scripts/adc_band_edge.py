#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""What is in the top of a 44.1 kHz file? (computed here, topic 01)
Model the ADC's last decimation stage (2x, 88.2k -> 44.1k) as an equiripple low-pass with the
PCM1804-class spec (pass edge 0.453 fs, stop edge 0.547 fs, 100 dB; TI datasheet, see sources).
A source tone at f in (22.05k, 24.1k) aliases to fs - f in (20.0k, 22.05k), attenuated by |H(f)|.
For a source spectrum S(f) (flat, or falling at a given dB/octave) compute, for each output
frequency f' in 19-22.05k, the ratio alias/true = |H(fs-f')|^2 S(fs-f') / (|H(f')|^2 S(f')).
Also: total alias-to-signal ratio in 20-22.05k.
Run: python3 adc_band_edge.py"""
import numpy as np
from scipy.signal import remez, freqz

fs_out = 44100.0
fs_in = 2 * fs_out
fp, fst = 0.453 * fs_out, 0.547 * fs_out
# find length meeting ~100 dB
for N in range(61, 400, 2):
    h = remez(N, [0, fp, fst, fs_in / 2], [1, 0], weight=[1, 1], fs=fs_in)
    w, H = freqz(h, worN=1 << 15, fs=fs_in)
    sb = np.max(np.abs(H[w >= fst]))
    if 20 * np.log10(sb) <= -100:
        break
print(f"decimator: {N} taps at 88.2k, stopband {20*np.log10(sb):.1f} dB, |H(22.05k)| = "
      f"{20*np.log10(np.abs(H[np.argmin(np.abs(w-22050))])):.2f} dB")
Hm = lambda f: np.abs(np.interp(f, w, np.abs(H)))
for slope in (0.0, -12.0, -24.0):
    S = lambda f: (f / 20000.0) ** (slope / (20 * np.log10(2)) * 2 / 2) if slope else np.ones_like(f)
    # power spectrum slope in dB/oct: S ~ f^(slope/3.0103)
    S = lambda f, s=slope: (f / 20000.0) ** (s / 3.0103)
    print(f"\nsource spectrum slope {slope:+.0f} dB/octave (power):")
    for fo in (19000, 20000, 20500, 21000, 21500, 22000):
        fa = fs_out - fo
        r = (Hm(fa) ** 2 * S(fa)) / (Hm(fo) ** 2 * S(fo))
        print(f"   output {fo/1e3:5.1f} kHz: true gain {20*np.log10(Hm(fo)):7.2f} dB, alias from {fa/1e3:5.2f} kHz "
              f"gain {20*np.log10(Hm(fa)):7.2f} dB, alias/true {10*np.log10(r):7.1f} dB")
    fo = np.linspace(20000, 22049, 2000)
    fa = fs_out - fo
    tot = np.sum(Hm(fa) ** 2 * S(fa)) / np.sum(Hm(fo) ** 2 * S(fo))
    print(f"   whole 20-22.05k band: alias/true power {10*np.log10(tot):.1f} dB")
