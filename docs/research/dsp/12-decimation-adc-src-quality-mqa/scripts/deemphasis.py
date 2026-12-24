#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""CD pre-emphasis (50/15 us) and the accuracy of digital de-emphasis at 44.1 kHz against at the upsampled rate.

Analog de-emphasis: D(s) = (1 + s*t2) / (1 + s*t1), t1 = 50 us, t2 = 15 us (pole 3183 Hz, zero 10610 Hz, -10.46 dB
asymptotic). Digital first-order shelves compared with D(j 2 pi f):
  BL      bilinear transform, no prewarping, at fs
  BLW     bilinear with both corners prewarped (tan mapping)
  MZT     matched-z (impulse-invariant poles/zeros), gain fixed at DC
  FIT     first-order IIR whose pole and zero are chosen to match |D| at 1 kHz... least squares over 20 Hz-20 kHz
          on log magnitude (a common "accurate" design)
  FIR     a linear-phase... not used: de-emphasis is minimum phase by definition (analog)
For each at fs = 44.1, 88.2, 705.6 kHz: max magnitude error 20 Hz-20 kHz (dB) and max phase error (degrees).
Also the error of applying no de-emphasis to an emphasised disc (the +10 dB shelf). Computed here.
"""
import numpy as np
from scipy import signal, optimize

T1, T2 = 50e-6, 15e-6


def analog(f):
    s = 2j * np.pi * f
    return (1 + s * T2) / (1 + s * T1)


def bilinear(fs, prewarp):
    wp, wz = 1 / T1, 1 / T2
    if prewarp:
        wp = 2 * fs * np.tan(wp / (2 * fs))
        wz = 2 * fs * np.tan(wz / (2 * fs))
    # H(s) = (1 + s/wz)/(1 + s/wp)
    b, a = signal.bilinear([1 / wz, 1], [1 / wp, 1], fs)
    return b, a


def mzt(fs):
    zp, zz = np.exp(-1 / (T1 * fs)), np.exp(-1 / (T2 * fs))
    b, a = np.array([1, -zz]), np.array([1, -zp])
    g = (1 - zp) / (1 - zz)
    return b * g, a


def fit(fs):
    f = np.geomspace(20, 20000, 400)
    target = np.abs(analog(f))

    def err(p):
        zz, zp = p
        b, a = np.array([1, -zz]), np.array([1, -zp])
        _, H = signal.freqz(b, a, worN=f, fs=fs)
        H = H * (1 - zp) / (1 - zz)
        return 20 * np.log10(np.abs(H)) - 20 * np.log10(target)

    b0, a0 = mzt(fs)
    r = optimize.least_squares(err, [-b0[1] / b0[0], -a0[1]], bounds=([-0.99, -0.99], [0.9999, 0.9999]))
    zz, zp = r.x
    return np.array([1, -zz]) * (1 - zp) / (1 - zz), np.array([1, -zp])


def errors(b, a, fs):
    f = np.geomspace(20, 20000, 2000)
    _, H = signal.freqz(b, a, worN=f, fs=fs)
    A = analog(f)
    mag = 20 * np.log10(np.abs(H) / np.abs(A))
    ph = np.degrees(np.angle(H / A))
    i = np.argmax(np.abs(mag))
    return np.max(np.abs(mag)), f[i], np.max(np.abs(ph)), mag[np.argmin(np.abs(f - 20000))]


def main():
    f = np.array([1000, 3183, 5000, 10000, 15000, 20000])
    print("Analog de-emphasis |D| (dB) at 1k/3.18k/5k/10k/15k/20k:", " ".join(f"{20*np.log10(abs(analog(x))):.2f}" for x in f))
    print("(an emphasised disc played without de-emphasis is too bright by the negative of these)")
    for fs in (44100, 48000, 88200, 705600):
        print(f"fs = {fs}")
        for name, (b, a) in [("bilinear", bilinear(fs, False)), ("bilinear prewarped", bilinear(fs, True)),
                             ("matched-z", mzt(fs)), ("least-squares 1st order", fit(fs))]:
            m, fm, p, m20 = errors(b, a, fs)
            print(f"   {name:26s} max |mag err| 20-20k = {m:7.4f} dB (at {fm/1000:5.1f} kHz; at 20 kHz {m20:+.4f}),"
                  f" max |phase err| = {p:6.3f} deg")


if __name__ == "__main__":
    main()
