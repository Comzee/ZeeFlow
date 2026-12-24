# SPDX-License-Identifier: MIT
"""Which formula for the taps? Every candidate is explicit, without iteration, and gives the source samples back.

All get 16,384 taps per source sample, at 16x from 44.1 kHz. Read off: -0.1 dB, -3 dB, level at the source's Nyquist
frequency, where 100 dB down begins, and the images of 0-20 kHz.   Run:  python3 formulas.py   (needs numpy, scipy)
"""
import numpy as np

FS, L, T = 44100.0, 16, 16384
NFFT = 1 << 21                       # 0.34 Hz per bin at 705.6 kHz


def read(h, name):
    """h: taps at 16x (any alignment, linear phase not needed), unit DC gain after division by L."""
    H = np.abs(np.fft.rfft(h, NFFT)) / L
    f = np.arange(len(H)) * FS * L / NFFT
    db = 20 * np.log10(np.maximum(H / H[int(1000 / f[1])], 1e-20))
    above = f > 1000
    p01 = f[above][np.argmax(db[above] < -0.1)]
    p3 = f[above][np.argmax(db[above] < -3)]
    nyq = -db[int(round(FS / 2 / f[1]))]
    loud = np.nonzero(db > -100)[0]
    d100 = f[loud[-1]] if loud[-1] < len(f) - 2 else np.nan
    img = -db[f >= FS - 20000].max()
    band = (f > 20) & (f < 20000)
    rip = db[band].max() - db[band].min()
    print(f"{name:46s} {p01/1e3:8.3f} {p3/1e3:8.3f} {nyq:7.2f} {d100/1e3:9.3f} {img:8.1f} {rip:9.5f}")


t = np.arange(-T * L // 2, T * L // 2 + 1) / L          # time in source samples
x = t / (T / 2)
s = np.sinc(t)
r = np.sqrt(np.maximum(1 - x * x, 0))

print(f"{'16x from 44.1 kHz, 16,384 taps per phase':46s} {'-0.1 dB':>8s} {'-3 dB':>8s} {'Nyq dB':>7s} "
      f"{'100 dB at':>9s} {'images':>8s} {'ripple':>9s}")
read(s, "cardinal series, cut off")
n = T
with np.errstate(divide="ignore", invalid="ignore"):
    per = np.where(np.abs(t) < 1e-12, 1.0, np.sin(np.pi * t) / (n * np.tan(np.pi * t / n)))
per[[0, -1]] = 0
read(per, "trigonometric (periodic sinc), one block")
read(s * np.exp(-2 * t * t / T), "Lagrange (binomial window, limit form)")
for ln_eps, tag in ((23.0, "200 dB"),):
    read(s * np.exp(-ln_eps * x * x), f"sinc x Gaussian, {tag}")
from scipy.special import i0e
for beta in (21.26,):
    read(s * i0e(beta * r) * np.exp(beta * (r - 1)) / i0e(beta), f"sinc x Kaiser-Bessel, beta {beta}")
for beta in (21.26, 21.9, 23, 26):
    read(s * np.exp(beta * (r - 1)) * (1 - np.exp(-2 * beta * r)) / (1 - np.exp(-2 * beta)), f"sinc x sinh, beta {beta}")
for beta in (20.9,):
    w = np.exp(beta * (r - 1)) * (1 + np.exp(-2 * beta * r)) / (1 + np.exp(-2 * beta))
    read(s * w / np.maximum(r, 1 / np.sqrt(T * L)), f"sinc x cosh/r, beta {beta}")


# Another shape: the trigonometric formula made local by a power of the cosine.
#   sin(pi t) cot(pi t / T) / T * cos(pi t / T)^(2p)
# SOURCE: public | S. Brueckl, M. Schoenle, "Sample-Rate Conversion by the Giant FFT Revisited", JAES 74(11), 2026, eq. 10, https://doi.org/10.17743/jaes.2026.0307
def local(n, p):
    with np.errstate(divide="ignore", invalid="ignore"):
        d = np.where(np.abs(t) < 1e-12, 1.0, np.sin(np.pi * t) / (n * np.tan(np.pi * t / n)))
    return np.where(np.abs(t) < n / 2, d * np.cos(np.pi * t / n) ** (2 * p), 0)


read(local(16384, 6), "trigonometric x cos^12")
read(local(4096, 1), "trigonometric x cos^2, 4,096 taps")
for n, beta in ((8192, 17.0), (4096, 17.0)):
    y = np.clip(1 - (t / (n / 2)) ** 2, 0, None) ** 0.5
    read(s * np.where(y > 0, np.sinh(beta * y) / np.sinh(beta), 0), f"sinc x sinh, beta {beta}, {n} taps")
