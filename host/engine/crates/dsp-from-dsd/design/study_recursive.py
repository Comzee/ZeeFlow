# SPDX-License-Identifier: MIT
"""Which recursive low-pass for the 'slow roll-off, least ringing' conversion? Run: python3 design/study_recursive.py
All run at 352.8 kHz (DSD64 / 8) and are followed by dropping every second sample, so 156.4-176.4 kHz folds onto 0-20 kHz."""
import numpy as np
from scipy import signal
R = 352.8
def report(name, h):
    f = np.linspace(0, R / 2, 20001); H = np.abs(signal.freqz(h, 1, worN=f, fs=R)[1]); H /= H[0]; dB = 20 * np.log10(H + 1e-30)
    fine = signal.resample_poly(np.r_[np.zeros(200), h, np.zeros(200)], 16, 1); s = np.cumsum(h) / h.sum()
    e = np.abs(h) / np.abs(h).max(); end = np.nonzero(e > 1e-3)[0][-1] / R * 1e3
    print(f"{name:44s} 20k {dB[np.searchsorted(f,20)]:6.2f}  40k {dB[np.searchsorted(f,40)]:6.2f}  -3dB {f[np.argmax(dB<-3.01)]:5.1f}  "
          f"at 88.2k {dB[np.searchsorted(f,88.2)]:7.1f}  folding {dB[f>=156.4].max():7.1f}  overshoot {100*(s.max()-1):5.2f}%  -60 dB after {end:4.0f} us")
imp = np.r_[1, np.zeros(4000)]
for n in (4, 6, 8):
    for fc in (30, 35, 40, 50):
        report(f"Bessel {n}, bilinear, {fc} kHz", signal.sosfilt(signal.bessel(n, fc, fs=R, output="sos", norm="mag"), imp))
def critical(n, zeros, p):                    # n equal real poles, 'zeros' zeros at half the rate
    h = imp
    for _ in range(n): h = signal.lfilter([1 - p], [1, -p], h)
    for _ in range(zeros): h = signal.lfilter([.5, .5], 1, h)
    return h
for n, z in ((4, 8), (6, 8), (4, 10), (6, 10), (2, 12), (4, 12)):
    for p in (.1, .2, .3): report(f"{n} equal poles at {p}, {z} zeros at half rate", critical(n, z, p))
for n, z, fc in ((4, 6, 45), (4, 8, 45), (4, 6, 60), (4, 8, 60), (6, 6, 60), (4, 8, 80), (3, 8, 60)):
    # analogue Bessel poles mapped by z = exp(sT) (matched z), so the phase stays Bessel-like, with separate zeros at half the rate
    p = np.exp(2 * np.pi * fc / R * signal.bessel(n, 1, analog=True, output="zpk", norm="mag")[1])
    h = signal.sosfilt(signal.zpk2sos(np.zeros(n), p, np.real(np.prod(1 - p))), imp)
    for _ in range(z): h = signal.lfilter([.5, .5], 1, h)
    report(f"Bessel {n} poles by exp(sT), {fc} kHz, {z} zeros", h)
