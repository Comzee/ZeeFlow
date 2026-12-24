#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""How much a short ("leaky", B-spline-like) 2:1 decimation kernel aliases, against a half-band and a long filter.

Context: MQA's encoder is described (WO2015/189533 as quoted by XiVero; Stuart's 2016 Q&A) as using short sampling
kernels and accepting aliasing; GoldenSound (2021) found 35 and 40 kHz tones of an 88.2 kHz master folded to 9.1 and
4.1 kHz in the undecoded 44.1 kHz MQA layer. The real MQA kernels are unpublished. This script computes, for
candidate kernels at 88.2 kHz -> 44.1 kHz:
  - passband gain at 10, 15, 20 kHz;  gain at 22.05 kHz
  - alias gain for input tones at 25, 30, 35, 40 kHz (landing at 19.1, 14.1, 9.1, 4.1 kHz)
Kernels: B-spline of order 1 (2-tap box), 2 (triangle), 4 (binomial 5-tap), 6; Lanczos-2; a 0.4535/0.5465
half-band (Remez, 100 dB); a long Kaiser sinc (cutoff 21 kHz, 255 taps). Computed here.
"""
import numpy as np
from scipy import signal

F = 88200.0


def bspline(order):
    k = np.array([1.0])
    for _ in range(order):
        k = np.convolve(k, [0.5, 0.5])
    return k


def lanczos(a=2, L=2):
    t = np.arange(-a * L + 1, a * L) / L
    k = np.sinc(t) * np.sinc(t / a)
    return k / k.sum()


def halfband():
    h = signal.remez(131, [0, 0.4535 / 2, 0.5465 / 2, 0.5], [1, 0], fs=1.0)
    return h / h.sum()


def longsinc():
    return signal.firwin(255, 21000, window=("kaiser", 12), fs=F)


def g(h, f):
    _, H = signal.freqz(h, worN=np.atleast_1d(f), fs=F)
    return 20 * np.log10(np.abs(H) + 1e-300)


def main():
    K = {"box (B-spline 1)": bspline(1), "triangle (B-spline 2)": bspline(2), "B-spline 4": bspline(4),
         "B-spline 6": bspline(6), "Lanczos-2": lanczos(), "half-band 0.4535/0.5465": halfband(),
         "Kaiser sinc 21k, 255 taps": longsinc()}
    print("88.2 -> 44.1 kHz. Gains in dB.")
    print(f"{'kernel':28s} {'10k':>7} {'15k':>7} {'20k':>7} {'22.05k':>7} | alias of 25k->19.1 30k->14.1 35k->9.1 40k->4.1")
    for n, h in K.items():
        p = g(h, [10e3, 15e3, 20e3, 22050])
        a = g(h, [25e3, 30e3, 35e3, 40e3])
        print(f"{n:28s} " + " ".join(f"{x:7.2f}" for x in p) + " | " + "  ".join(f"{x:8.1f}" for x in a))


if __name__ == "__main__":
    main()
