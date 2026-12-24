#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Bandpass (under-)sampling: allowed uniform rates for a real band [fL, fH] (computed here, topic 01).

Uniform sampling of a real band [fL, fH] (bandwidth B = fH - fL) is alias-free iff for some
integer n with 1 <= n <= floor(fH / B):
        2 fH / n  <=  fs  <=  2 fL / (n - 1)        (n = 1: fs >= 2 fH)
(Vaughan, Scott & White 1991, eq. for the 'allowed zones'; Kohlenberg 1953 for second-order).
n is the Nyquist zone the band occupies after sampling; even n => spectrum inverted.
Also prints where a tone lands (alias frequency) and the zone width (tolerance on fs).
Run: python3 bandpass.py
"""
import math


def zones(fL, fH):
    B = fH - fL
    out = []
    for n in range(1, int(math.floor(fH / B)) + 1):
        lo = 2 * fH / n
        hi = math.inf if n == 1 else 2 * fL / (n - 1)
        if lo <= hi * (1 + 1e-12):
            out.append((n, lo, hi))
    return out


def alias(f, fs):
    r = math.fmod(f, fs)
    return r if r <= fs / 2 else fs - r


def show(name, fL, fH, unit=1e3, u="kHz"):
    B = fH - fL
    print(f"\n{name}: band [{fL/unit:g}, {fH/unit:g}] {u}, B = {B/unit:g} {u}, fH/B = {fH/B:.3f}")
    for n, lo, hi in zones(fL, fH):
        w = "inf" if hi == math.inf else f"{hi/unit:.4f}"
        tol = "" if hi == math.inf else f"  zone width {(hi-lo)/unit:.4f} {u} ({(hi-lo)/lo*100:.3f} % of fs)"
        inv = " (inverted)" if n % 2 == 0 else ""
        print(f"   n={n:3d}: {lo/unit:.4f} <= fs <= {w} {u}{inv}{tol}")


if __name__ == "__main__":
    show("Upper octave of an 88.2k file", 22050, 44100)
    show("Ultrasonic band of a 192k file", 24000, 96000)
    show("A 20-24 kHz strip", 20000, 24000)
    show("Image band of 44.1k content around 705.6k (first DAC image)", 705600 - 20000, 705600 + 20000)
    show("FM IF example", 10.6e6, 10.8e6, 1e6, "MHz")
    print("\nWhere tones land:")
    for f, fs in ((30000, 44100), (24100, 44100), (40000, 48000), (705600 - 1000, 44100), (700000, 705600)):
        print(f"   {f/1e3:8.1f} kHz sampled at {fs/1e3:6.1f} kHz -> {alias(f, fs)/1e3:8.3f} kHz")
