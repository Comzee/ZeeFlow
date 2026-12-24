# SPDX-License-Identifier: MIT
"""Interpolation from 2 and from 4 samples: the candidates, and why the two in src/interpolate.rs were taken.
Run: python3 polynomial_choice.py > polynomial_choice.out
"""
import numpy as np
from printed import figures, PRINTED

def sampled(curve, width, up):
    n = np.arange(-width * up + 1, width * up); h = curve(abs(n / up)); return h * up / h.sum()

def level(curve, width, f):
    """The curve's own response at f (in units of the source rate), dB."""
    x, w = np.polynomial.legendre.leggauss(40)
    s = sum((w / 2 * curve(j + (x + 1) / 2) * 2 * np.cos(2 * np.pi * f * (j + (x + 1) / 2))).sum() for j in range(width))
    return 20 * np.log10(max(abs(s), 1e-20))

def cubic(a):
    return lambda t: np.where(t < 1, (a + 2) * t**3 - (a + 3) * t**2 + 1, a * t**3 - 5 * a * t**2 + 8 * a * t - 4 * a)

TWO = {'half cosine (chosen)': lambda t: np.cos(np.pi * t / 2) ** 2, 'straight line': lambda t: 1 - t,
       'smoothstep 3t^2-2t^3': lambda t: 1 - 3 * t**2 + 2 * t**3, 'smootherstep, degree 5': lambda t: 1 - 10 * t**3 + 15 * t**4 - 6 * t**5}
FOUR = {f'cubic, a = {a}' + (' (chosen)' if a == -.5 else ''): cubic(a) for a in (-.5, -.55, -.6, -.647, -.75)}
FOUR['Lagrange cubic'] = lambda t: np.where(t < 1, (1 - t**2) * (2 - t) / 2, (1 - t) * (2 - t) * (3 - t) / 6)

for name, group, width in (('crossfade-2', TWO, 1), ('cubic-4', FOUR, 2)):
    p1, p2 = PRINTED[name][44100], PRINTED[name][88200]
    print(f"\n{width * 2} samples                -0.1 dB    -3 dB  Nyq   images   images  | image at 44.1 kHz minus f, dB, for f =")
    print(f"                             44.1k    44.1k         44.1k    88.2k  |   100 Hz  1 kHz  3 kHz  5 kHz 10 kHz 20 kHz")
    print(f"{'printed, ' + name:26s} {p1[0]:7.3f}  {p1[1]:7.3f}  {p1[4]:.1f}  {p1[5]:6.1f}   {p2[5]:6.1f}")
    for label, curve in group.items():
        a, b = figures(sampled(curve, width, 16), 16, 44100, 0), figures(sampled(curve, width, 8), 8, 88200, 0)
        im = ' '.join(f'{level(curve, width, 1 - f / 44100):6.1f}' for f in (100, 1000, 3000, 5000, 10000, 20000))
        print(f"{label:26s} {a['f01']/1e3:7.3f}  {a['f3']/1e3:7.3f}  {a['nyq']:.1f}  {a['image']:6.1f}   {b['image']:6.1f}  |   {im}")

print('\nCheck against a different test of the atlas: a tone at a quarter of the source rate whose true peak is +3.01 dB')
print('(printed fundamental with the limiter\'s gain taken out: 2 samples 1.59, 4 samples 0.53 + 1.94 = 2.47 dB)')
for label, curve, width in (('half cosine', TWO['half cosine (chosen)'], 1), ('cubic, a = -0.5', FOUR['cubic, a = -0.5 (chosen)'], 2)):
    peak = 20 * np.log10(max(sum(abs(curve(np.array(abs(t + j)))) if abs(t + j) < width else 0 for j in range(-2, 3)) for t in np.linspace(0, 1, 1001)))
    print(f'{label:26s} fundamental {3.0103 + level(curve, width, .25):.2f} dB; largest peak it can make from samples within +-1: {peak:.2f} dB')
