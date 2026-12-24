# SPDX-License-Identifier: MIT
"""Choice of the noise-filter corners: noise left after each candidate, from the linear model of three DSD64 modulators.

Run: python3 design/study_params.py
Noise model: NTF with Legendre zeros in 20 kHz and Butterworth poles (Schreier & Temes, "Understanding Delta-Sigma Data
Converters"), white quantisation error of power 0.36 (measured on simulated loops: mean of e^2 for these loops is
0.35 to 0.4).  Levels: 0 dBFS = full-scale sine power 0.5; +6 dB is NOT applied.
"""
import numpy as np
from numpy.polynomial.legendre import leggauss
from scipy import signal

FS = 2822400.0
f = np.linspace(0, FS / 2, 1 << 17)
z1 = np.exp(-2j * np.pi * f / FS)


def ntf(order, hinf, band=20000.0):
    r = leggauss(order)[0]
    z = np.exp(2j * np.pi * r * band / FS)
    lo, hi = 1e-4, 0.5
    for _ in range(60):
        m = (lo + hi) / 2
        p = signal.butter(order, 2 * m, "high", output="zpk")[1]
        if abs(np.prod(-1 - z) / np.prod(-1 - p)) > hinf: hi = m
        else: lo = m
    H = np.ones_like(z1)
    for a, b in zip(z, p): H = H * (1 - a * z1) / (1 - b * z1)
    return np.abs(H) ** 2, lo * FS


def kaiser_edge(fp, fs, A):           # smooth stand-in for a windowed sinc: raised erf-like edge at A dB
    from scipy.special import erfc, erfcinv
    d = (fs - fp) / 2; s = d / erfcinv(2 * 10 ** (-A / 20))
    return np.maximum(0.5 * erfc((f - (fp + fs) / 2) / s), 10 ** (-A / 20))


def butter(n, fc, rate=FS / 8):
    x = np.tan(np.pi * np.minimum(f, rate / 2 * 0.999999) / rate) / np.tan(np.pi * fc / rate)
    return 1 / np.sqrt(1 + x ** (2 * n))


def cosp(p, w_bits):                  # kernel cos^p over w_bits
    n = 4096; t = (np.arange(n) + .5) / n - .5; k = np.cos(np.pi * t) ** p; k /= k.sum()
    ff = np.linspace(0, FS / 2, 4000)
    H = np.array([np.sum(k * np.cos(2 * np.pi * x * t * w_bits / FS)) for x in ff])
    return np.abs(np.interp(f, ff, H))


cand = {
    "none": np.ones_like(f),
    "butter5 50k": butter(5, 50e3), "butter5 40k": butter(5, 40e3), "butter5 35k": butter(5, 35e3),
    "butter5 30k": butter(5, 30e3), "butter5 28k": butter(5, 28e3), "butter7 30k": butter(7, 30e3),
    "butter7 35k": butter(7, 35e3), "butter8 30k": butter(8, 30e3), "butter9 35k": butter(9, 35e3),
    "gauss-edge 22-72k 110": kaiser_edge(22e3, 72e3, 110), "gauss-edge 22-88k 110": kaiser_edge(22e3, 88.2e3, 110),
    "edge 20-120k 110": kaiser_edge(20e3, 120e3, 110), "edge 20-100k 110": kaiser_edge(20e3, 100e3, 110),
    "edge 24-44k 140": kaiser_edge(24e3, 44e3, 140), "wall 24.5-25.5": kaiser_edge(24.5e3, 25.5e3, 180),
    "box 32": cosp(0, 32), "cos2 48": cosp(2, 48), "cos4 52.5": cosp(4, 52.5),
}
conv = kaiser_edge(0.45 * 88.2e3, 88.2e3, 150)      # a gentle conversion to 176.4 kHz
mods = {}
for o, h in ((5, 1.5), (7, 1.4), (8, 1.45)):
    N, fc = ntf(o, h); mods[f"o{o} h{h}"] = N * 0.36 / (FS / 2)
    d = mods[f"o{o} h{h}"]; df = f[1]
    b = lambda a, c: 10 * np.log10(d[(f >= a) & (f < c)].sum() * df / 0.5)
    print(f"modulator order {o} Hinf {h}: corner {fc/1e3:.0f} kHz; noise dBFS 0-20k {b(0,2e4):.1f}  20-40k {b(2e4,4e4):.1f} "
          f" 40-100k {b(4e4,1e5):.1f} (re 0 dB SACD {b(4e4,1e5)+6.02:.1f}, limit -20)  100k-up {b(1e5,FS/2):.1f}")
at = lambda H, x: 20 * np.log10(max(np.interp(x, f, H), 1e-12))
print(f"\n{'filter':24s} dB at 20k  -3dB kHz  at 50k  88.2k 156.4k | noise left 20-88.2 kHz in dBFS, and peak / 80k density (dBFS/Hz) per modulator")
for k, H in cand.items():
    i3 = f[np.argmax(H < 10 ** (-3.0103 / 20))] / 1e3
    s = f"{k:24s} {at(H,2e4):8.2f} {i3:9.1f} {at(H,5e4):7.1f} {at(H,88.2e3):6.1f} {at(H,156.4e3):6.1f} |"
    for d in mods.values():
        p = d * (H * conv) ** 2 / 0.5; m = (f >= 2e4) & (f <= 88.2e3)
        s += f" {10*np.log10(p[m].sum()*f[1]+1e-30):6.1f} ({10*np.log10(p[m].max()):.0f}/{10*np.log10(np.interp(6e4,f,p)):.0f})"
    print(s)
