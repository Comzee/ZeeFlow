#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Error sources of the cardinal series at audio rates (computed here, topic 01).

A. Truncation: f in PW (band B) sampled at fs; reconstruct at mid-sample points with
   (i) the plain sinc truncated to +-M samples, (ii) a Kaiser-windowed sinc of the same
   support with cutoff fs/2 (no guard band, i.e. B = fs/2 - epsilon), (iii) the same with
   cutoff in the guard band. Error rms relative to signal rms, for B = 20 kHz and 21.9 kHz.
B. Amplitude (quantisation) error: independent errors pass through the cardinal series with
   unchanged variance (sum_n sinc^2(t-n) = 1); worst-case bounded errors grow like (2/pi) ln M.
C. Jitter: white sampling-time jitter sigma on a band-limited signal; measured SNR vs
   -20log10(2 pi f_rms sigma), and the in-band share at higher sampling rates.
D. Aliasing bound: |f - S f| <= 2 * (1/2pi) int_{|w|>pi fs} |F(w)| dw (derivation in the doc).
Run: python3 errors.py
"""
import numpy as np
from scipy.special import i0e

rng = np.random.default_rng(7)
fs = 44100.0


def multitone(B, K=200):
    f = rng.uniform(20, B, K)
    a = rng.normal(size=K) / np.sqrt(K)
    ph = rng.uniform(0, 2 * np.pi, K)
    return lambda t: (a[:, None] * np.cos(2 * np.pi * f[:, None] * t[None, :] + ph[:, None])).sum(0)


def truncation():
    print("== A. truncation error at mid-sample points, fs = 44.1 kHz ==")
    print("   2M taps (M each side) | B=20 kHz: plain sinc / Kaiser beta=pi*D/2 | B=21.9 kHz: same   (error rms re signal rms)")
    Mmax = 16384
    P = 200                                   # evaluation points
    n_all = np.arange(-Mmax - 2, P + Mmax + 2)
    for B in (20000.0, 21900.0):
        f = multitone(B)
        x_all = f(n_all / fs)
        tt = (np.arange(P) + 0.5) / fs
        ref = f(tt)
        rows = []
        for M in (16, 64, 256, 1024, 4096, 16384):
            k = np.arange(-M + 1, M + 1)
            u = 0.5 - k                       # t - n in samples for t = m + 0.5, n = m + k
            D = 2 * M * (fs - 2 * B) / fs
            beta = np.pi * D / 2
            r = u / M
            w_s = np.sinc(u)
            sq = np.sqrt(np.clip(1 - r ** 2, 0, 1))
            w_k = np.sinc(u) * np.exp(beta * (sq - 1)) * i0e(beta * sq) / i0e(beta)
            idx = (np.arange(P)[:, None] + k[None, :]) - n_all[0]
            X = x_all[idx]
            e1 = X @ w_s - ref
            e2 = X @ w_k - ref
            rms = np.sqrt(np.mean(ref ** 2))
            rows.append((M, 20*np.log10(np.sqrt(np.mean(e1**2))/rms), 20*np.log10(np.sqrt(np.mean(e2**2))/rms), D))
        for M, a, b, D in rows:
            print(f"   B={B/1e3:4.1f}k M={M:6d} (D={D:7.1f}): plain sinc {a:7.1f} dB, Kaiser {b:7.1f} dB")


def amplitude():
    print("\n== B. amplitude errors through the cardinal series ==")
    t = 0.5
    for M in (10, 1000, 100000):
        n = np.arange(-M + 1, M + 1)
        s = np.sinc(t - n)
        print(f"   M={M:6d}: sum sinc^2 = {np.sum(s**2):.6f} (iid errors: variance x this); "
              f"worst case sum|sinc| = {np.sum(np.abs(s)):.3f} = {20*np.log10(np.sum(np.abs(s))):.2f} dB; "
              f"(2/pi)(ln 4M + gamma) = {2/np.pi*(np.log(4*M)+0.5772156649):.3f}")


def jitter():
    print("\n== C. white sampling jitter ==")
    for sig_ps in (1000.0, 100.0, 10.0):
        sig = sig_ps * 1e-12
        for f0 in (1000.0, 10000.0, 20000.0):
            n = np.arange(1 << 16)
            for fsr in (44100.0, 705600.0):
                t = n / fsr
                x = np.sin(2 * np.pi * f0 * (t + rng.normal(0, sig, t.size)))
                e = x - np.sin(2 * np.pi * f0 * t)
                E = np.abs(np.fft.rfft(e * np.hanning(e.size))) ** 2
                fr = np.fft.rfftfreq(e.size, 1 / fsr)
                tot = 10 * np.log10(np.sum(E) / (0.5 * np.sum(np.hanning(e.size) ** 2) * 2 / 2))
                inb = 10 * np.log10(np.sum(E[fr <= 20000]) / np.sum(E))
                snr_tot = -10 * np.log10(np.mean(e ** 2) / 0.5)
                print(f"   sigma {sig_ps:6.0f} ps, {f0/1e3:4.0f} kHz, fs {fsr/1e3:6.1f}k: SNR(total) {snr_tot:6.1f} dB "
                      f"(formula {-20*np.log10(2*np.pi*f0*sig):6.1f}); in-band (<20k) share {inb:6.1f} dB "
                      f"-> in-band SNR {snr_tot - inb:6.1f} dB")


if __name__ == "__main__":
    import sys
    truncation()
    if len(sys.argv) > 1: sys.exit()
    amplitude()
    jitter()
