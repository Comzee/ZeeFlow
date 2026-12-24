# SPDX-License-Identifier: MIT
"""One track, several honest upsampling filters: how far do their peaks differ? (8 times, linear phase unless noted)"""
import numpy as np
from scipy.signal import fftconvolve, firwin
import limiter_study, music
FS = 44100; R = 8*FS
def kaiser(lo, hi, A):
    n = int((A-7.95)/(2.285*2*np.pi*(hi-lo)/R))|1
    return 8*firwin(n, (lo+hi)/2, window=("kaiser", 0.1102*(A-8.7)), fs=R)
def scanner(taps):                                    # the crate's design at `taps` per phase
    b = 0.1102*71.3; t = np.arange(-taps*4, taps*4+1)/8
    return np.sinc(t)*np.i0(b*np.sqrt(np.maximum(0, 1-(t/(taps/2))**2)))/np.i0(b)
F = {"20.0 to 22.05 kHz, 120 dB": kaiser(20000, 22050, 120), "21.0 to 22.05 kHz, 120 dB": kaiser(21000, 22050, 120),
     "21.8 to 22.05 kHz, 120 dB": kaiser(21800, 22050, 120), "20.0 to 24.1 kHz, 120 dB": kaiser(20000, 24100, 120),
     "scanner, 96 taps": scanner(96), "scanner, 256 taps": scanner(256), "scanner, 512 taps": scanner(512)}
def top(y):
    y = np.abs(y); i = y.argmax(1); best = 0
    for c in range(2):
        a, b, d = y[c, i[c]-1:i[c]+2]; best = max(best, b+(a-d)**2/(8*(2*b-a-d)))
    return 20*np.log10(best)
tracks = limiter_study.material()
print(f"{'peak re ideal interpolation, dB':32s}" + "".join(f"{n.split(',')[0]:>14s}" for n, _ in tracks))
ideal = [top(music.upsample(x, 8)) for _, x in tracks]
print(f"{'ideal (dBFS)':32s}" + "".join(f"{i:+14.3f}" for i in ideal))
for name, h in F.items():
    row = []
    for (_, x), i in zip(tracks, ideal):
        z = np.zeros((2, x.shape[1]*8)); z[:, ::8] = x; row.append(top(fftconvolve(z, h[None], axes=1))-i)
    print(f"{name:32s}" + "".join(f"{r:+14.3f}" for r in row), flush=True)
