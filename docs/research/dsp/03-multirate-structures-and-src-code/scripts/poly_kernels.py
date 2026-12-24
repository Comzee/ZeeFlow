#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""poly_kernels.py (computed here): image rejection of 4-point cubic kernels after K-fold oversampling from 44.1k,
same yardstick as theory_calc.py section C: gain at 20 kHz and worst image of 0-20 kHz content (m*K*44.1k +- f).
Kernels (continuous impulse responses, support [-2, 2] in input samples):
  lagrange3  : 4-point 3rd-order Lagrange
  hermite    : 4-point 3rd-order Hermite / Catmull-Rom (a = -0.5)
  bspline3   : cubic B-spline, no prefilter (not interpolating; spectrum sinc^4)
  bspline3_pf: cubic B-spline with its exact IIR prefilter 6/(4 + 2cos w) (interpolating)
  opt4p3o_K  : not included (Niemitalo's optimal polynomials are tabulated in PAPER.md Part A2)
Run: python3 poly_kernels.py
"""
import numpy as np

T = np.linspace(-2, 2, 40001); dT = T[1] - T[0]; a = np.abs(T)

def k_lagrange3(t):
    x = np.abs(t); h = np.zeros_like(x)
    m1 = x < 1; m2 = (x >= 1) & (x < 2)
    h[m1] = (x[m1] - 1) * (x[m1] - 2) * (x[m1] + 1) / 2
    h[m2] = -(x[m2] - 1) * (x[m2] - 2) * (x[m2] - 3) / 6
    return h

def k_hermite(t, A=-0.5):
    x = np.abs(t); h = np.zeros_like(x)
    m1 = x < 1; m2 = (x >= 1) & (x < 2)
    h[m1] = (A + 2) * x[m1] ** 3 - (A + 3) * x[m1] ** 2 + 1
    h[m2] = A * x[m2] ** 3 - 5 * A * x[m2] ** 2 + 8 * A * x[m2] - 4 * A
    return h

def k_bspline3(t):
    x = np.abs(t); h = np.zeros_like(x)
    m1 = x < 1; m2 = (x >= 1) & (x < 2)
    h[m1] = 2 / 3 - x[m1] ** 2 + x[m1] ** 3 / 2
    h[m2] = (2 - x[m2]) ** 3 / 6
    return h

def spectrum(h, f):
    # f in units of the input sample rate
    return np.abs(np.exp(-2j * np.pi * np.outer(f, T)) @ h) * dT

def main():
    fs_in = 44100.0
    fpass = np.linspace(0, 20000, 201)[1:]
    kernels = {"lagrange3": k_lagrange3(T), "hermite (Catmull-Rom)": k_hermite(T), "bspline3": k_bspline3(T)}
    for name, h in list(kernels.items()) + [("bspline3 + prefilter", None)]:
        row = []
        for K in (2, 4, 8, 16, 32):
            fs = fs_in * K
            hh = kernels["bspline3"] if h is None else h
            g20 = spectrum(hh, np.array([20000 / fs]))[0]
            imgs = np.concatenate([(m * fs + s * fpass) / fs for m in (1, 2, 3) for s in (-1, 1)])
            Hi = spectrum(hh, imgs)
            if h is None:
                # prefilter at the oversampled rate: 6/(4+2cos(2 pi f/fs)) applied to the signal before the kernel;
                # it is periodic in fs, so at an image m*fs+-f it equals its value at f
                pf = lambda fr: 6 / (4 + 2 * np.cos(2 * np.pi * fr))
                g20 *= pf(20000 / fs)
                Hi = Hi * np.concatenate([pf(fpass / fs)] * 6)
            row.append(f"K={K:2d}: {20*np.log10(g20):8.3f} / {20*np.log10(Hi.max()):7.1f}")
        print(f"{name:24s} " + " | ".join(row))

if __name__ == "__main__":
    main()
