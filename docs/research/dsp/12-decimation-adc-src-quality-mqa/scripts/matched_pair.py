#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Decimator matched to a known later interpolator (2:1 down, 1:2 up at 192 -> 96 -> 192 kHz), in the frequency
domain. Input power spectrum S(f), white-stationary model. Reconstruction Xr(f) = G(f) * [ (H X)(f) + (H X)(f + F/2) ]
with F = 192 kHz, G scaled for unity at DC, H the decimation filter (gains per branch: output = G * alias sum).
 - given G, the H minimising total mean-square error at every f is the normal-equation solution
       H(f) = G*(f) / (|G(f)|^2 + |G(f+F/2)|^2)      (least squares: orthogonal projection onto G's shift space)
 - given H, the Wiener-optimal G is S(f) H*(f) / (S(f)|H(f)|^2 + S(f+F/2)|H(f+F/2)|^2)
Prints the error power relative to the signal in 0-20 kHz and 0-96 kHz, for five pairs, and the resulting 0-20 kHz
gain of the pair. S: 12 dB/oct above 4 kHz down to a white floor at -100 dB re the low band. Computed here."""
import numpy as np

F = 192000.0
f = np.arange(0.0, F / 2, 25.0)
g = F / 2 - f                                  # folding partner (real filters: |.| even, conjugate symmetric)


def H_of(h, x):
    k = np.arange(len(h)) - (len(h) - 1) / 2.0  # zero-phase reference for symmetric kernels
    return np.exp(-2j * np.pi * np.outer(x / F, k)) @ h


def S(x):
    return np.where(x < 4e3, 1.0, (4e3 / np.maximum(x, 1.0)) ** 4) + 1e-10


tri = np.array([1, 2, 1]) / 4.0


def sinc_filter(x, fp=44e3, fs=52e3):          # long filter: raised-cosine half-band around 48 kHz
    return np.where(x <= fp, 1.0, np.where(x >= fs, 0.0, 0.5 + 0.5 * np.cos(np.pi * (x - fp) / (fs - fp))))


T, Tg = np.real(H_of(tri, f)), np.real(H_of(tri, g))
L, Lg = sinc_filter(f), sinc_filter(g)


def err(H, Hg, G, Gg, name):
    # component at f in: wanted H G at f, plus its image at F/2 - f: H(f) G(g); power bookkeeping over f in [0, F/2)
    # output error at f: (H(f)G(f) - 1) X(f) + H(g)G(f) X(g)
    e = np.abs(H * G - 1) ** 2 * S(f) + np.abs(Hg * G) ** 2 * S(g)
    lo = f <= 20e3
    a = 10 * np.log10(e[lo].sum() / S(f)[lo].sum())
    b = 10 * np.log10(e.sum() / S(f).sum())
    im = 10 * np.log10((np.abs(Hg * G) ** 2 * S(g))[lo].sum() / S(f)[lo].sum())
    i = np.argmin(abs(f - 20e3))
    print(f"  {name:58s} {a:8.1f}  {b:8.1f}  {im:8.1f}   {20*np.log10(abs(H[i]*G[i])):+.2f}")


print("pair (decimator -> interpolator)                              err 0-20k  err 0-96k  alias 0-20k  pair gain 20k (dB)")
err(T, Tg, T, Tg, "(1,2,1)/4 -> (1,2,1)/4, no flattener")
q = 1 / (T ** 2 + Tg ** 2)
err(T * q, Tg * q, T, Tg, "least-squares match -> (1,2,1)/4")
err(L, Lg, T, Tg, "long half-band -> (1,2,1)/4")
w = S(f) * T / (S(f) * T ** 2 + S(g) * Tg ** 2)
wg = S(g) * Tg / (S(g) * Tg ** 2 + S(f) * T ** 2)
err(T, Tg, w, wg, "(1,2,1)/4 -> Wiener-optimal interpolator")
err(L, Lg, L, Lg, "long half-band -> long half-band")
w = S(f) * L / (S(f) * L ** 2 + S(g) * Lg ** 2)
wg = S(g) * Lg / (S(g) * Lg ** 2 + S(f) * L ** 2)
err(L, Lg, w, wg, "long half-band -> Wiener-optimal interpolator")
