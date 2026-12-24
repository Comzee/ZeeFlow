#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""twostage_check.py (computed here): is a "-2s"-style plan equal to a single stage?
Single stage: 44.1k -> 705.6k with a Kaiser(200 dB) windowed sinc of N taps at 705.6k, cutoff fc.
Two stage:    44.1k -> 352.8k with the same design (N/2 taps at 352.8k, same span and cutoff), then x2 with a short
              Kaiser(A2) half-band-free lowpass whose transition runs from 20 kHz to 332.8 kHz.
Compares the magnitude responses: in band (0-20 kHz), at the band edge (20-22.05k) and the worst image of 0-20 kHz.
Also: group delay variation 0-20 kHz of an elliptic two-path IIR half-band used as that last x2 stage.
Run: python3 twostage_check.py
"""
import numpy as np
from theory_calc import trans_param, order_for, coef, iir_hb_response

def ksinc(N, fc, fs, A):
    beta = 0.1102 * (A - 8.7)
    n = np.arange(N) - (N - 1) / 2
    return 2 * fc / fs * np.sinc(2 * fc / fs * n) * np.kaiser(N, beta)

def resp(h, fs, f):
    # magnitude at frequencies f via a long zero-padded FFT and nearest-bin lookup (bins fine enough)
    M = 1 << int(np.ceil(np.log2(len(h) * 4)))
    H = np.abs(np.fft.rfft(h, M))
    idx = np.rint(np.asarray(f) / fs * M).astype(int) % M
    idx = np.where(idx > M // 2, M - idx, idx)
    return H[idx]

def main():
    fs1, fs2 = 352800.0, 705600.0
    fc = 21000.0; A = 200.0
    N2 = 1 << 18                      # single stage taps at 705.6k (0.37 s span)
    h_single = ksinc(N2 + 1, fc, fs2, A) * 16     # gain 16 for x16 interpolation
    h1 = ksinc(N2 // 2 + 1, fc, fs1, A) * 8       # first stage x8
    f_in = np.linspace(10, 20000, 2000)
    f_edge = np.linspace(20000, 22050, 400)
    imgs = np.concatenate([m * 44100 + s * f_in for m in range(1, 16) for s in (-1, 1)])
    Hs_in = resp(h_single, fs2, f_in) / 16
    Hs_img = resp(h_single, fs2, imgs) / 16
    print(f"single stage {N2+1} taps @705.6k, fc 21 kHz, Kaiser {A:.0f} dB: worst image of 0-20k {20*np.log10(Hs_img.max()):.1f} dB")
    for A2 in (150, 180, 200, 220):
        # second stage: x2 352.8k -> 705.6k, passband 20k, stop from 332.8k
        df = 332800 - 20000
        n2 = int(np.ceil((A2 - 8) / (2.285 * 2 * np.pi * df / fs2))) + 1
        n2 += (n2 % 2 == 0)
        h2 = ksinc(n2, (20000 + 332800) / 2, fs2, A2) * 2
        H1 = lambda f: resp(h1, fs1, f) / 8           # periodic in 352.8k by construction of the lookup
        H2 = lambda f: np.abs(np.exp(-2j * np.pi * np.outer(f, np.arange(n2)) / fs2) @ h2) / 2
        Hc_in = H1(f_in) * H2(f_in)
        Hc_edge = H1(f_edge) * H2(f_edge); Hs_edge = resp(h_single, fs2, f_edge) / 16
        Hc_img = np.concatenate([H1(chunk) * H2(chunk) for chunk in np.array_split(imgs, 30)])
        d_in = np.max(np.abs(20 * np.log10(Hc_in / Hs_in)))
        d_edge = np.max(np.abs(Hc_edge - Hs_edge))
        print(f"  two stage, 2nd stage {n2} taps ({A2:.0f} dB): max |dB diff| 0-20k {d_in:.2e}; max |H diff| 20-22.05k "
              f"{20*np.log10(d_edge+1e-300):.1f} dB; worst image {20*np.log10(Hc_img.max()):.1f} dB")
    # IIR half-band as the last x2 stage (352.8k -> 705.6k)
    tr = (332800 - 20000) / fs2
    k, q = trans_param(min(tr, 0.49))
    w = 2 * np.pi * np.linspace(10, 20000, 2000) / fs2
    for att in (150, 200):
        order = order_for(att, q); nc = (order - 1) // 2
        cs = [coef(i, k, q, order) for i in range(nc)]
        H = iir_hb_response(cs, w); ph = np.unwrap(np.angle(H)); gd = -np.gradient(ph, w) / fs2 * 1e9
        print(f"  IIR half-band as last x2 ({att} dB target): {nc} coefficients, group delay 0-20k "
              f"{gd.min():.2f}..{gd.max():.2f} ns, variation {gd.max()-gd.min():.3f} ns")

if __name__ == "__main__":
    main()
