# SPDX-License-Identifier: MIT
"""Study 4. How much a recording converter folds back, for the adaptive filter's table.

Model: the last decimation stage of a widespread kind of converter, from datasheet numbers (AKM AK5552..AK5578, sharp
roll-off, as listed in the Sautium atlas, Method, model M2, and in docs/research/dsp/12-.../adc-and-decimation-chains.md
section 3): pass band to 0.46 fs, ripple 0.06 dB, stop band from 0.5813 fs, 85 dB. An equiripple design at 2 fs.
d = distance from the source Nyquist, in source Nyquists. A tone at 1+d lands at 1-d.
Run: python3 -I 04_converter_leak.py
"""
import numpy as np
from scipy.signal import remez, freqz
for n in range(31, 80, 2):
    h = remez(n, [0, .46, .5813, 1], [1, 0], weight=[1, 60], fs=2)
    w, H = freqz(h, worN=np.linspace(0, 1, 8001), fs=2); m = 20 * np.log10(np.abs(H) + 1e-12)
    if m[w >= .5813].max() < -85: break
f = lambda x: np.interp(x / 2, w, m)
print(f"{n} taps at 2 fs; ripple {np.ptp(m[w <= .46]):.3f} dB, stop band {m[w >= .5813].max():.1f} dB, at Nyquist {f(1):.2f} dB, -6 dB at {w[np.argmax(m < -6.02)]:.4f} fs (datasheet 0.5083)")
d = np.arange(0, .17, .02)
print("d      ", *(f"{x:7.2f}" for x in d)); print("leak dB", *(f"{f(1 + x):7.1f}" for x in d))
print("\ncut (in source Nyquists) where the folded tone is 40 dB below the wanted one, by slope of the music in dB per Nyquist")
g = np.linspace(0, .16, 1601)
for b in (0, -20, -40, -77, -120):
    print(f"  slope {b:5}: {1 - g[np.argmax(np.interp(g, d, f(1 + d)) + 2 * b * g <= -40)]:.3f}")
