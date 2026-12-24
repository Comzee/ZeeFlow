#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""The encoder/decoder filters printed in WO2015/189533 (Craven & Stuart, filed 2014-06-10), evaluated.
A. 192 -> 96 kHz: 6-tap downsampler (Fig. 5A), (1/2,1,1/2) upsampler, 4-tap corrector: droop, alias rejection.
B. "Infra-red" coding: (1,2,1)/4 downsampler at 176.4 -> 88.2 and 88.2 -> 44.1 kHz, alias rejection
   dB(f) - dB(fs - f) by output frequency; the flatteners the patent gives; compared with a half-band ADC filter.
C. What a legacy (undecoded) listener gets at 44.1 kHz: a flattener symmetric about 22.05 kHz scales the wanted and
   the folded component equally, so the ratio of table B stays. Integrated alias/true for spectra falling 12 dB/oct
   and with the measured band powers of the 24/96 recording in real_music_band_edge.out (piecewise flat).
D. Duration by the patent's own measure: 1 % to 95 % of the cumulative |h|, in transmission sample periods.
Coefficients are read from the patent text (OCR); every set is checked by its DC sum. Computed here."""
import numpy as np
from scipy import signal


def db(h, f, fs):
    f = np.atleast_1d(np.asarray(f, float))
    k = np.arange(len(h))
    return 20 * np.log10(np.abs(np.exp(-2j * np.pi * np.outer(f / fs, k)) @ h) + 1e-300)


def duration(h, per, lo=0.01, hi=0.95):
    c = np.concatenate([[0], np.cumsum(np.abs(h))]) / np.sum(np.abs(h))
    t = np.arange(len(c)) / per
    return np.interp(hi, c, t) - np.interp(lo, c, t)


d6 = np.array([0.0633, 0.2321, 0.3434, 0.2544, 0.0934, 0.0134])
corr = np.array([4.3132, -5.3770, 2.4788, -0.4151])
tri = np.array([1, 2, 1]) / 4
ir88 = np.array([2.1451346747, -1.4364916731, 0.2913569984])
print("DC sums: 6-tap %.4f, corrector %.4f, 88.2k flattener %.4f" % (d6.sum(), corr.sum(), ir88.sum()))

print("\nA. 192 -> 96 kHz")
f = np.array([10e3, 20e3, 30e3, 40e3, 48e3])
print("  f kHz                    ", (f / 1e3).round(1))
print("  6-tap downsampler dB     ", db(d6, f, 192e3).round(2))
print("  its alias rejection dB   ", (db(d6, f, 192e3) - db(d6, 96e3 - f, 192e3)).round(1))
print("  6-tap at 96 kHz (Nyquist of 192k): %.1f dB (patent: 72 dB)" % db(d6, 96e3, 192e3)[0])
tot = np.convolve(np.convolve(d6, tri), corr)
print("  down * (1,2,1)/4 * corr  ", db(tot, f, 192e3).round(2), " taps", len(tot))
print("  decoder (1,2,1)/4 * corr ", db(np.convolve(tri, corr), f, 192e3).round(2))

print("\nB. infra-red (1,2,1)/4: gain and alias rejection")
hb = signal.remez(131, [0, 0.4535, 0.5465, 1.0], [1, 0], fs=2.0)
for fin in (176400.0, 88200.0):
    fo = fin / 2
    f = np.array([5e3, 7e3, 10e3, 15e3, 18e3, 20e3, 21e3, 22e3])
    print(f"  {fin/1e3:.1f} -> {fo/1e3:.1f} kHz; f kHz:", (f / 1e3))
    print("    gain dB            ", db(tri, f, fin).round(2))
    print("    folded comp. gain  ", db(tri, fo - f, fin).round(1))
    print("    alias rejection dB ", (db(tri, f, fin) - db(tri, fo - f, fin)).round(1))
    if fin == 88200.0:
        print("    half-band ADC model", (db(hb, f, fin) - db(hb, fo - f, fin)).round(1))
t = np.convolve(np.convolve(tri, tri), ir88)
print("  88.2k-transmission system tri*tri*flattener: 20 kHz %.2f dB, taps %d" % (db(t, 20e3, 176.4e3)[0], len(t)))

print("\nC. undecoded 44.1 kHz layer, folded / wanted power")
bands = [(20, 1000, -0.1), (1e3, 1e4, -14.7), (1e4, 1.6e4, -39.4), (1.6e4, 2e4, -47.9), (2e4, 22.05e3, -60.1),
         (22.05e3, 2.6e4, -69.7), (2.6e4, 3.2e4, -78.5), (3.2e4, 4.8e4, -85.1)]


def psd_music(x):
    y = np.zeros_like(x)
    for a, b, p in bands:
        m = (x >= a) & (x < b)
        y[m] = 10 ** (p / 10) / (b - a)
    return y


def psd_12(x):
    return np.where(x < 4e3, 1.0, (4e3 / np.maximum(x, 1)) ** 4)


g = np.arange(20.0, 22050.0, 5.0)
for name, P in (("12 dB/oct above 4k", psd_12), ("24/96 recording", psd_music)):
    for lab, h in (("infra-red (1,2,1)/4", tri), ("half-band ADC model", hb)):
        w = P(g) * 10 ** (db(h, g, 88200.0) / 10)
        a = P(44100.0 - g) * 10 ** (db(h, 44100.0 - g, 88200.0) / 10)
        out = []
        for lo, hi in ((20, 8e3), (8e3, 1.4e4), (1.4e4, 1.8e4), (1.8e4, 2e4), (2e4, 22.05e3)):
            m = (g >= lo) & (g < hi)
            out.append(10 * np.log10(a[m].sum() / w[m].sum()))
        print(f"  {name:20s} {lab:20s} <8k / 8-14k / 14-18k / 18-20k / 20-22.05k:", np.round(out, 1))
print("  GoldenSound's tones through (1,2,1)/4 at 88.2k: 35 kHz -> 9.1 kHz %.1f dB, 40 kHz -> 4.1 kHz %.1f dB"
      % tuple(db(tri, [35e3, 40e3], 88200.0)))

print("\nD. 1-95 %% duration in transmission periods: 6-tap+4-tap encoder (Fig. 5B) %.2f (patent: 2.66)" %
      duration(np.convolve(d6, corr), 2))
print("   infra-red total (7 taps at 176.4k) %.2f;  a 131-tap half-band at 2fs %.2f;  a million-tap"
      " class is thousands" % (duration(t, 2), duration(hb, 2)))
