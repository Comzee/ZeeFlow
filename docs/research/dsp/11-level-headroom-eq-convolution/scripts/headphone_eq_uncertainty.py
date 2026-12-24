#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""How much of a headphone correction survives the difference between the measuring rig and the listener's ear.
A  a dip measured on a rig and filled, for a listener whose dip sits elsewhere. B  correction with a noisy estimate. C  the published preference score.
Usage: python3 headphone_eq_uncertainty.py"""
import numpy as np
f = np.geomspace(20, 20000, 4000); lf = np.log2(f)


def bell(f0, Q, g):  # analogue bell, dB
    A = 10 ** (g / 40); s = 1j * f / f0; return 20 * np.log10(np.abs((s * s + s * A / Q + 1) / (s * s + s / (A * Q) + 1)))


def smooth(y, octv):
    k = max(1, int(round(octv / (lf[1] - lf[0])))); w = np.ones(k) / k; return np.convolve(np.pad(y, k, mode="edge"), w, "same")[k:-k]


print("A. rig shows a 10 dB dip (Q 5) at 8.5 kHz; the listener's own dip is at f1. RMS error 6-12 kHz and highest peak, dB")
b = (f > 6000) & (f < 12000); rms = lambda e: np.sqrt(np.mean(e[b] ** 2)); rig = bell(8500, 5, -10)
for f1 in (7500, 8000, 8250, 8500, 9000, 9500, 10000):
    ear = bell(f1, 5, -10); s = f"  f1 {f1:5d} Hz: no EQ rms {rms(ear):4.1f} peak {ear[b].max():+5.1f}"
    for nm, eq in (("full", -rig), ("max +6", np.minimum(-rig, 6)), ("1-octave smoothed", -smooth(rig, 1.0))): s += f" | {nm}: rms {rms(ear+eq):4.1f} peak {(ear+eq)[b].max():+5.1f}"
    print(s)
F1 = np.linspace(7500, 10000, 101); r = lambda eq: np.sqrt(np.mean([rms(bell(x, 5, -10) + eq) ** 2 for x in F1]))
print(f"  over listeners spread evenly 7.5-10 kHz: no EQ {r(0*f):.2f}, full {r(-rig):.2f}, max +6 {r(np.minimum(-rig,6)):.2f}, smoothed {r(-smooth(rig,1.0)):.2f} dB rms")
d = np.linspace(0, 0.4, 400); e = np.array([rms(rig * 0 + bell(8500 * 2**x, 5, -10) - rig) for x in d]); print(f"  the full fill stops paying at a shift of {d[np.nonzero(e > rms(rig))[0][0]]:.3f} octave")

print("\nB. a deviation of size D (rms over headphones) corrected from an estimate with error s, listener spread p. RMS error left, dB")
for D, s, p, lab in ((5, 1, 1, "200 Hz-2 kHz, good rig"), (5, 2, 3.5, "bass with leakage"), (5, 4, 4, "8-16 kHz"), (3, 5, 4, "8-16 kHz, small deviation")):
    k = D * D / (D * D + s * s); print(f"  {lab:26s} D {D} s {s} p {p}: none {np.hypot(D, p):4.1f}, full {np.hypot(s, p):4.1f}, scaled by {k:.2f} {np.sqrt((1-k)**2*D*D + k*k*s*s + p*p):4.1f}")

print("\nC. published over-ear score 114.49 - 12.62 SD - 15.52 |slope| (Olive et al. 2018, as coded in AutoEq): SD of the deviation 50 Hz-10 kHz")
for sd in (1, 2, 3, 4, 5, 6): print(f"  SD {sd} dB, no slope: {114.49 - 12.62*sd:5.1f}", end="")
print("\n  one dB of SD is 12.6 points of 100; a slope of 1 dB per e-fold (0.69 dB/octave) is 15.5")
