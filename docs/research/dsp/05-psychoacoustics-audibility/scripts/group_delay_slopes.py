# SPDX-License-Identifier: MIT
"""Where minimum-phase versions of our 44.1k filters sit against the NHK group-delay work (Hoshino et al. 1983-1986).

Slope definition: attenuation from the passband edge fp (last point above -0.1 dB) to the first point at -100 dB, divided by the
octaves between them. This is the definition implied by Takegahara 1983: -420 dB/oct with 20 kHz bandwidth and fs = 2.18 x 20 kHz
puts the image of 20 kHz (23.6 kHz) at the noise of linear 16 bit; checked first below.
A. NHK-like analogue filters (elliptic and Chebyshev, 0.1 dB ripple, 100 dB) at the reported detection limits: peak group delay.
B. Our filters made minimum phase (cepstrum of |H|; group delay = Re FFT(n c[n])): slope, deviation from 1 kHz, the peak up to the -3 dB
   point, and the lowest frequency where the deviation passes the published thresholds.
"""
import numpy as np
from math import log2
from scipy import signal
db = lambda x: 20 * np.log10(np.maximum(np.abs(x), 1e-15))

print(f"Takegahara's own numbers: 420 dB/oct x log2(23.6/20) = {420*log2(1.18):.0f} dB; 16-bit noise is -98 dB")

print("\nA. NHK-like analogue filters")
print("   reported limit                 type       order  slope dB/oct   peak group delay re LF   slope/fc(kHz)")
def analogue(kind, fc, S):
    ws = fc * 2 ** (100 / S)
    n = (signal.ellipord if kind == "elliptic" else signal.cheb1ord)(fc, ws, .1, 100, analog=True)[0]
    z, p, k = signal.ellip(n, .1, 100, fc, analog=True, output="zpk") if kind == "elliptic" else signal.cheby1(n, .1, fc, analog=True, output="zpk")
    f = np.linspace(fc * .01, fc * 1.6, 400001)
    gd = sum(-pp.real / (pp.real**2 + (f - pp.imag)**2) for pp in p) / (2 * np.pi)      # zeros on the axis add none; f in Hz
    H = np.zeros_like(f)
    for pp in p: H -= 20 * np.log10(abs(1j * f - pp))
    for zz in z: H += 20 * np.log10(np.maximum(abs(1j * f - zz), 1e-9))
    H += 20 * np.log10(abs(k))
    f100 = f[np.argmax((H < -99.99) & (f > fc))]
    m = f <= fc
    return n, 99.9 / log2(f100 / fc), (gd[m].max() - gd[0]) * 1e3
for lab, fc, S in [("1983: 560 dB/oct at 12 kHz", 12e3, 560), ("1983: 560 dB/oct at 13 kHz", 13e3, 560), ("1983: 840 dB/oct at 15 kHz", 15e3, 840),
                   ("1985: 900 dB/oct at 20 kHz", 20e3, 900), ("(1983: 280 dB/oct at 10 kHz)", 10e3, 280)]:
    for kind in ("elliptic", "Chebyshev"):
        n, s, g = analogue(kind, fc, S)
        print(f"   {lab:30s} {kind:10s} {n:3d}    {s:6.0f}        {g:5.2f} ms                 {S/fc*1e3:.0f}")

print("\nB. Our filters, minimum-phase versions, 44.1k input")
def ks(n, fc, beta, fs): return signal.firwin(n, fc, window=("kaiser", beta), fs=fs)
def row(lab, h, fs, nfft):
    H = np.abs(np.fft.rfft(h, nfft)); H /= H[0]; L = np.log(np.maximum(H, 1e-15)); f = np.fft.rfftfreq(nfft, 1 / fs)
    c = np.fft.irfft(L); c[1:nfft//2] *= 2; c[nfft//2+1:] = 0
    gd = np.fft.rfft(np.arange(nfft) * c).real / fs * 1e3; at = lambda x: gd[int(round(x / fs * nfft))]
    gd -= at(1000); D = db(H); band = f < fs / 2
    fp = f[np.argmax(D < -.1)]; f3 = f[np.argmax(D < -3)]; i100 = np.argmax(D < -100); f100 = f[i100]
    pk = np.argmax(np.where(f <= f3, gd, -1)); over = [f[np.argmax(gd > t)] / 1e3 if (gd[f <= f3] > t).any() else None for t in (.6, 1.2, 2)]
    print(f"   {lab:36s} {fp/1e3:6.2f}-{f100/1e3:5.2f}  {99.9/log2(f100/fp):7.0f}   " + "  ".join(f"{at(x):5.2f}" for x in (10e3, 15e3, 18e3, 20e3))
          + f"    {gd[pk]:6.2f} at {f[pk]/1e3:5.2f}   " + " / ".join("never" if o is None else f"{o:.1f}" for o in over))
print("   filter                               -0.1..-100 dB   dB/oct   ms at 10k    15k    18k    20k   peak to -3 dB (kHz)   0.6 / 1.2 / 2 ms passed at kHz")
row("DAC-chip class, 20.0-24.1k", ks(169, 22050, .1102 * (120 - 8.7), 88200), 88200, 1 << 20)
row("SHORT, 601 taps", ks(601, 22050, 9, 352800), 352800, 1 << 21)
row("apodizing gentle, 1,301 taps, 19.5k", ks(1301, 19500, 10, 352800), 352800, 1 << 21)
row("sharp 20.0-22.05k, 120 dB", ks(337, 21025, .1102 * (120 - 8.7), 88200), 88200, 1 << 20)
row("Jackson-like 21.59-22.05k, 192k", signal.remez(1629, [0, 21591, 22050, 96000], [1, 0], weight=[1, 91], fs=192000, maxiter=200), 192000, 1 << 21)
row("C1, 12,207 taps, 21,017-22,050", ks(12207, 21533.5, 28.0316, 705600), 705600, 1 << 22)
row("LONG, 32,767 taps, 21.025k", ks(32767, 21025, 14, 352800), 352800, 1 << 22)
print("   every linear-phase version: 0 ms at all frequencies")
print("\n   slope limits if slope/fc stays as reported (45 to 56 dB/oct per kHz), at a 21 kHz edge: "
      f"{45*21:.0f} to {56*21:.0f} dB/oct; the 1985 figure at 20 kHz is 900")
