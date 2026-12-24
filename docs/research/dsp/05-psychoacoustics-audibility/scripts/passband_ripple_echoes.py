# SPDX-License-Identifier: MIT
"""Paired echoes from passband ripple (Wheeler 1939; Dunn 1998; Purifi 2026), measured without a probe floor
(computed here).

A linear-phase filter whose passband is 1 + d cos(2 pi f tau) adds two copies of the signal, each d/2, at -tau and
+tau. The first version of this script used a Dolph-Chebyshev probe with -140 dB of energy above 18 kHz; the filter
removes that energy, and the removed part was read as an "echo" (it printed -143.6 dB at 0.19 ms, beside the probe,
for a filter whose echo is far lower and 46 ms away). Here two independent methods are used:
  A. spectral: the probe P(f) is 1 to 16 kHz, falls as a raised cosine and is EXACTLY zero from 20 kHz; the residual is
     P(f) (H(f)/H(0) - 1), so nothing outside the passband can enter. Bulk delay is removed by using the zero-phase H.
  B. time domain: a Gaussian pulse (sigma_f = 2 kHz: -300 dB at 16.6 kHz) convolved with the filter, minus itself.
     This weights the ripple below ~6 kHz only; it is a check that the echo is really in the output waveform.
Echo level = largest |residual| outside +-0.30 ms, re the probe's peak. Filters: this topic's stand-ins.
Run: python3 passband_ripple_echoes.py
"""
import numpy as np
from scipy import signal

GUARD = 0.30  # ms


def peak_outside(e, t):
    out = []
    for m in (t < -GUARD, t > GUARD):
        i = int(np.argmax(np.where(m, np.abs(e), 0)))
        out.append((20 * np.log10(np.abs(e[i]) + 1e-300), t[i]))
    return out


def spectral(h, fs):
    n = 1 << int(np.ceil(np.log2(2 * len(h))))
    n = max(n, 1 << 18)
    c = (len(h) - 1) // 2
    z = np.zeros(n); z[:len(h)] = h; z = np.roll(z, -c)          # zero-phase
    H = np.fft.rfft(z).real; H /= H[0]
    f = np.fft.rfftfreq(n, 1 / fs)
    P = np.where(f <= 16000, 1.0, np.where(f < 20000, 0.5 * (1 + np.cos(np.pi * (f - 16000) / 4000)), 0.0))
    r = np.fft.irfft(P * (H - 1), n); pk = np.fft.irfft(P, n)[0]
    t = np.fft.fftfreq(n, 1 / n) / fs * 1e3
    band = f <= 20000
    return peak_outside(r / pk, t), 20 * np.log10(H[band].max()), 20 * np.log10(H[band].min())


def timedomain(h, fs, sf=2000.0):
    st = 1 / (2 * np.pi * sf)
    m = int(9 * st * fs); g = np.exp(-0.5 * (np.arange(-m, m + 1) / fs / st) ** 2)
    c = (len(h) - 1) // 2
    y = signal.fftconvolve(h / h.sum(), g)
    y[c:c + len(g)] -= g
    t = (np.arange(len(y)) - c - m) / fs * 1e3
    return peak_outside(y, t)


def show(name, h, fs):
    (a, b), hi, lo = spectral(h, fs)
    c, d = timedomain(h, fs)
    print(f"{name:30s} taps {len(h):8d} ripple 0-20k {hi:+.1e}/{lo:+.1e} dB | A pre {a[0]:7.1f} dB @{a[1]:9.2f} ms, post "
          f"{b[0]:7.1f} @{b[1]:8.2f} | B pre {c[0]:7.1f} @{c[1]:9.2f}", flush=True)


def ksinc(n, fc, fs, beta):
    k = np.arange(n) - (n - 1) / 2
    return np.sinc(2 * fc / fs * k) * np.kaiser(n, beta)


if __name__ == "__main__":
    print("check: ripple d = 1e-4 at tau = 1 ms must give a pair at -86.0 dB")
    fs = 352800.0
    h = np.zeros(1201); h[600] = 1; h[600 - 353] = h[600 + 353] = 0.5e-4
    show("synthetic", h, fs)
    print("stand-ins and equiripple designs")
    show("PM-225 88.2k +-0.01 dB", signal.remez(225, [0, 20000, 22050, 44100], [1, 0], weight=[1, 1151], fs=88200, maxiter=200), 88200.0)
    show("PM-225 88.2k weight 100", signal.remez(225, [0, 20000, 22050, 44100], [1, 0], weight=[1, 100], fs=88200, maxiter=200), 88200.0)
    show("PM-601 352.8k weight 30", signal.remez(601, [0, 20000, 24100, 176400], [1, 0], weight=[1, 30], fs=fs, maxiter=200), fs)
    show("SHORT Kaiser b=9, 601", ksinc(601, 22050, fs, 9), fs)
    show("LONG Kaiser b=14, 32767", ksinc(32767, 21025, fs, 14), fs)
