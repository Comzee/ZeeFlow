#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""What permitted aliasing buys, and what it costs.  Usage: python3 controlled_aliasing.py      (no input files)
A. taps of the last 2:1 stage (88.2 -> 44.1 kHz, flat to 20 kHz): no alias at all, alias allowed above 20 kHz, and a true half-band.
B. multiplications per output sample of a 64 fs -> fs chain of 2:1 stages when each stage may fold into bands a later stage removes.
C. CIC stages: worst attenuation of what folds onto 0-20 kHz, and the shaped noise of an L-th order modulator that folds there.
D. bandpass sampling: allowed rates by band position, noise folding, jitter.
E. alias cancellation in a two-band perfect-reconstruction split: the low band alone, both bands, and both with one band changed.
Computed here."""
import numpy as np
from scipy import signal

db = lambda x: 20 * np.log10(np.abs(x) + 1e-30)


def kais(att, width):                       # width as a fraction of the filter's sample rate
    n, b = signal.kaiserord(att, 2 * width); return n | 1, b


print("A. Kaiser-window length at 88.2 kHz, passband to 20 kHz")
print("   depth | stop 22.05 (no alias) | stop 24.1 (alias only above 20 kHz) | half-band, nonzero taps")
for att in (80, 100, 120, 150):
    a, _ = kais(att, 2.05 / 88.2); b, _ = kais(att, 4.1 / 88.2)
    print(f"   {att:4d}  | {a:6d}                | {b:6d}                              | {(b + 1) // 2 + 1:6d}")

print("\nB. 64 fs -> fs (2.8224 MHz -> 44.1 kHz), five wide 2:1 stages and the last one, 120 dB, kept band 0-20 kHz; symmetric taps not shared")
for strict in (True, False):
    tot = 0; line = []
    for k in range(5, -1, -1):
        out = 44.1 * 2 ** k; edge = (out / 2 if strict else out - 20.0)
        n, _ = kais(120, (edge - 20.0) / (2 * out)); eff = n if strict else (n + 1) // 2 + 1
        m = eff * 2 ** k; tot += m; line.append(f"{out:.1f}k:{eff}")
    print(f"   {'no fold in any stage' if strict else 'folding allowed above 20 kHz, half-bands':42s}: {tot:7.0f} multiplications per output sample   ({', '.join(line)})")
one, _ = kais(120, 2.05 / 2822.4)
print(f"   single stage, no fold: {one} taps, as many multiplications per output sample")

print("\nC. CIC sinc^N, /8 from 2.8224 MHz to 352.8 kHz: worst rejection of the bands that fold onto 0-20 kHz; droop at 20 kHz;")
print("   shaped noise of an order-L modulator folded onto 0-20 kHz, relative to the noise that was there before, dB")
fi = 2822.4; R = 8; f = np.linspace(0.01, 20, 400)
def cic(q, N): return (np.abs(np.sin(np.pi * q * R / fi) / (R * np.sin(np.pi * q / fi) + 1e-300))) ** N
for N in range(2, 8):
    rej = min((-db(cic(np.abs(k * fi / R + s * f), N) / cic(f, N))).min() for k in range(1, 5) for s in (1, -1) if k * fi / R + s * 20 <= fi / 2 + 1)
    row = []
    for L in (2, 3, 5):
        S = lambda q: (2 * np.sin(np.pi * np.abs(q) / fi)) ** (2 * L)
        base = np.sum(S(f)); fold = sum(np.sum(S(k * fi / R + s * f) * (cic(np.abs(k * fi / R + s * f), N) / cic(f, N)) ** 2) for k in range(1, 5) for s in ((1, -1) if k < 4 else (-1,)))
        row.append(10 * np.log10(fold / base))
    print(f"   N={N}: {rej:6.1f} dB, droop {db(cic(np.array([20.0]), N))[0]:6.2f} dB, folded/base noise L=2 {row[0]:7.1f}, L=3 {row[1]:7.1f}, L=5 {row[2]:7.1f}")

print("\nD. Bandpass sampling (Vaughan, Scott and White): rate windows 2fH/n <= fs <= 2fL/(n-1), n up to floor(fH/B)")
for nm, lo, hi in (("audio 20 Hz-20 kHz", 0.02, 20.0), ("top octave 10-20 kHz", 10.0, 20.0), ("22.05-44.1 kHz subband", 22.05, 44.1), ("FM IF 10.7 MHz +-100 kHz", 10600.0, 10800.0)):
    n = int(np.floor(hi / (hi - lo) + 1e-9)); w = "any rate from %.2f kHz" % (2 * hi) if n == 1 else f"n={n}: {2*hi/n:.3f} to {2*lo/(n-1):.3f} kHz"
    print(f"   {nm:26s}: lowest window {w}")
print("   white noise ahead of the sampler not filtered, n zones folded: SNR loss 10 log10(n): 2 -> 3.0 dB, 10 -> 10.0, 54 -> %.1f" % (10 * np.log10(54)))
for fr in (20e3, 10.7e6):
    print(f"   jitter 1 ps / 10 ps / 100 ps rms on a full-scale tone at {fr/1e3:.0f} kHz: SNR " + " / ".join(f"{-20*np.log10(2*np.pi*fr*s):.0f}" for s in (1e-12, 1e-11, 1e-10)) + " dB")

print("\nE. Two-band split by a power-complementary pair (Smith-Barnwell), 88.2 -> 2 x 44.1 kHz")
for K in (16, 32):
    M = 2 * K; n = np.arange(-(M - 1), M); hb = np.sinc(n / 2) / 2 * np.kaiser(len(n), 8.0); hb[n % 2 == 0] = 0; hb[n == 0] = 0.5
    w = np.linspace(0, np.pi, 8192); G = signal.freqz(hb, worN=w)[1] * np.exp(1j * w * (M - 1)); hb[n == 0] += max(0, -G.real.min()) * 1.0001 + 1e-9
    # minimum-phase spectral factor by the cepstrum
    NN = 1 << 16; P = np.abs(np.fft.fft(np.roll(np.pad(hb, (0, NN - len(hb))), -(M - 1))).real) + 1e-14
    c = np.fft.ifft(np.log(P) / 2).real; c[1:NN // 2] *= 2; c[NN // 2 + 1:] = 0; h0 = np.fft.ifft(np.exp(np.fft.fft(c))).real[:M]; h0 *= np.sqrt(0.5 / np.sum(h0 ** 2))
    h1 = h0[::-1] * (-1.0) ** np.arange(M)
    g0, g1 = 2 * h0[::-1], 2 * h1[::-1]
    H = lambda h, q: np.abs(np.sum(h * np.exp(-2j * np.pi * q / 88.2 * np.arange(len(h)))))
    NT = 1 << 15; t = np.arange(NT)
    print(f"   {M} taps: gain of the low band " + ", ".join(f"{q:g}k {db(H(h0, q)):.1f}" for q in (10, 15, 18, 20, 22.05, 24.1, 26.1, 29.1, 34.1)) + " dB")
    for q in (24.1, 29.1):
        x = np.cos(2 * np.pi * round(q / 88.2 * NT) / NT * t); lo = signal.lfilter(h0, 1, np.tile(x, 2))[::2]; hi = signal.lfilter(h1, 1, np.tile(x, 2))[::2]
        def syn(a, b):
            u = np.zeros(2 * NT); v = np.zeros(2 * NT); u[::2] = a; v[::2] = b
            y = signal.lfilter(g0, 1, u) + signal.lfilter(g1, 1, v); Y = np.abs(np.fft.rfft(y[NT:])) / (NT / 2); i = round(q / 88.2 * NT); return db(Y[i]), db(Y[NT // 2 - i])
        L = np.abs(np.fft.rfft(lo[NT // 2:])) / (NT / 4); al = db(L[NT // 2 - round(q / 88.2 * NT)])
        r = [syn(lo, hi), syn(lo, 0.5 * hi), syn(lo, 0 * hi), syn(lo, np.round(hi * 127) / 127)]
        print(f"      tone {q} kHz: in the low band alone it sits at {44.1 - q:.1f} kHz, {al:.1f} dB; after recombination (tone / its alias): "
              f"exact {r[0][0]:.2f} / {r[0][1]:.0f}; high band -6 dB {r[1][0]:.2f} / {r[1][1]:.1f}; high band lost {r[2][0]:.1f} / {r[2][1]:.1f}; high band in 8 bits {r[3][0]:.2f} / {r[3][1]:.0f} dB")
