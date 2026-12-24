# SPDX-License-Identifier: MIT
"""Study 1. Is the published roll-off that of a Gaussian-windowed sinc?

A sinc times a Gaussian window has the magnitude  H(f) = Phi((c - f)/s)  near its edge: the normal distribution function,
with the -6 dB point c and the edge width s = 1/(2 pi sigma_t). Two printed figures (-0.1 and -3 dB) fix c and s. All the
others are then predictions.

Data: Sautium, HQPlayer atlas, dataset hqp-atlas v1, 2026-11-19, CC BY 4.0, https://sautium.net/hqplayer/atlas/ . Each row
stands under the name of our filter that does the same job; the page docs/dsp/gauss.md says which published one it is.
"""
import math
from scipy.special import ndtri, log_ndtr

# kHz at -0.1 dB, at -3 dB, and from where on 100 dB down; dB at the source Nyquist. Sources 44.1, 48, 88.2 and 96 kHz.
PRINTED = {
    "bell-short": ((19.587, 21.319, 39.170, 42.635), (20.679, 22.508, 41.357, 45.015), (23.721, 25.819, 47.448, 51.644), ("25.6", "25.6", "25.6", "25.6")),
    "bell-medium": ((19.796, 21.547, 39.592, 43.094), (20.340, 22.139, 40.680, 44.278), (21.855, 23.788, 43.711, 47.576), ("125.7", "125.7", "125.6", "125.6")),
    "bell-long": ((20.012, 21.782, 40.025, 43.564), (20.392, 22.196, 40.784, 44.391), (21.450, 23.347, 42.900, 46.694), ("≥ 165.6", "≥ 165.6", "≥ 166.2", "≥ 166.2")),
    "bell-xlong-low": ((20.450, 22.259, 40.900, 44.517), (20.498, 22.310, 40.995, 44.620), (20.629, 22.454, 41.259, 44.908), ("≥ 160.7", "≥ 160.7", "≥ 159.2", "≥ 159.2")),
    "bell-xlong-full": ((21.731, 23.653, 43.463, 47.306), (21.779, 23.705, 43.558, 47.410), (21.911, 23.848, 43.821, 47.697), ("≥ 155.9", "≥ 155.9", "≥ 154.9", "≥ 154.9")),
    "bell-gentle-linear": ((17.626, 19.185, 35.251, 38.368), (18.369, 19.994, 36.738, 39.987), (20.440, 22.247, 40.881, 44.497), ("≥ 170.2", "≥ 170.2", "≥ 169.6", "≥ 169.6")),
    "bell-gentle-blend": ((17.626, 19.185, 35.251, 38.368), (18.369, 19.994, 36.738, 39.987), (20.440, 22.247, 40.881, 44.497), ("≥ 170.8", "≥ 170.8", "≥ 168.3", "≥ 168.3")),
    "bell-gentle-minimum": ((17.626, 19.184, 35.251, 38.368), (18.369, 19.994, 36.738, 39.987), (20.440, 22.247, 40.881, 44.497), ("≥ 171.0", "≥ 171.0", "≥ 168.5", "≥ 168.5")),
    "bell-half": ((21.483, 23.383, 42.966, 46.766), (21.914, 23.852, 43.827, 47.703), (23.112, 25.156, 46.225, 50.313), ("6.0", "6.0", "6.0", "6.0")),
    "bell-half-short": ((21.213, 23.089, 42.426, 46.178), (21.849, 23.781, 43.697, 47.562), (23.618, 25.707, 47.239, 51.416), ("6.0", "6.0", "6.0", "6.0")),
    "bell-clean": ((18.128, 19.731, 26.828, 29.200), (19.097, 20.786, 30.735, 33.453), (21.796, 23.723, 41.619, 45.300), ("118.5", "118.5", "147.8", "147.8")),
}
db = lambda x: 20 / math.log(10) * log_ndtr(x)
z01, z3, z100 = (ndtri(10 ** (-a / 20)) for a in (0.1, 3, 100))

print("c and s from the -0.1 and -3 dB figures; the -100 dB point and the level at the source Nyquist are predictions")
print(f"{'filter':22}{'source':>7} {'c/fN':>8} {'s/fN':>9} {'sigma_t':>8} | {'-100 dB kHz':>11} {'printed':>8} | {'dB at fN':>8}  printed")
worst = 0
for name, (at01, at3, at100, nyquist) in PRINTED.items():
    for i, fs in enumerate((44.1, 48, 88.2, 96)):
        fn, a, b = fs / 2, at01[i], at3[i]
        s = (b - a) / (z01 - z3)
        c = b + z3 * s
        p100 = c - z100 * s
        worst = max(worst, abs(p100 - at100[i]) / s)
        print(f"{name:22}{fs:7.1f} {c/fn:8.5f} {s/fn:9.6f} {fn/(math.pi*s):8.2f} | {p100:11.3f} {at100[i]:8.3f} | {-db((c-fn)/s):8.1f}  {nyquist[i]}")
print(f"largest miss of the predicted -100 dB point: {worst:.3f} of the edge width s")
