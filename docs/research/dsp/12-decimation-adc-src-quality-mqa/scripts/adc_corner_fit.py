#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""ADC decimation filters refitted to every point the datasheet prints, not only passband and stopband corners.  Usage: python3 adc_corner_fit.py [RME_FIGURE.png]
adc_filter_aliasing.py models each last 2:1 stage by Remez from two corners; the shape between them is then the design method's, not the chip's.
Some datasheets also print -3 dB and/or -6 dB frequencies.  Here a linear-phase FIR at 2fs is found by weighted least squares with those points
as heavily weighted targets; the slow filter also gets the -1 and -3 dB points read from RME's measured curve (14.93, 17.68 kHz at 44.1 kHz) and
29 taps, which its delay of 7 output samples allows at most.  Printed: old model against datasheet at the printed points, then gain and alias at 44.1 kHz.
alias/signal: spectrum flat to 4 kHz, then -12 dB per octave, as in adc_filter_aliasing.py.
With the RME ADI-2 Pro manual's figure (section 34.7, image 0 of page 76): its 44.1 kHz curves read by pixel, for comparison (its chip is the AK5574,
same filter family).  Computed here."""
import sys
import numpy as np
from scipy import signal

# name, passband edge, stopband edge, attenuation, [(f/fs, gain dB)], taps at 2fs
CH = [("AK5578 sharp", 22.0 / 48, 27.9 / 48, 85, [(24.4 / 48, -6.0)], 77), ("AK5578 slow", 12.5 / 48, 36.5 / 48, 85, [(14.93 / 44.1, -1.0), (17.68 / 44.1, -3.0), (21.9 / 48, -6.0)], 29),
      ("AK5388A", 21.6 / 48, 27.9 / 48, 80, [(23.8 / 48, -3.0), (24.4 / 48, -6.0)], 77), ("AK5397 short delay", 22.22 / 48, 27.93 / 48, 93, [(23.70 / 48, -3.0), (24.28 / 48, -6.0)], 85)]


def remez(pb, sb, att):
    ds = 10 ** (-att / 20); dp = ds if abs(pb + sb - 1) < 1e-9 else 10 ** (0.005 / 20) - 1
    for n in range(15, 301, 2):
        try: h = signal.remez(n, [0, pb / 2, sb / 2, 0.5], [1, 0], weight=[1 / dp, 1 / ds], fs=1.0, maxiter=200)
        except Exception: continue
        w, H = signal.freqz(h, worN=1 << 13, fs=1.0)
        if np.abs(H[w >= sb / 2]).max() <= ds * 1.05 and np.abs(np.abs(H[w <= pb / 2]) - 1).max() <= dp * 1.5: return h
    return h


def fit(pb, sb, att, pts, n):
    """iteratively reweighted least squares on cos basis; f in units of fs, filter runs at 2fs"""
    K = np.arange(n // 2 + 1); fp = np.linspace(0, pb, 300); fs_ = np.linspace(sb, 1, 500); fq = np.array([p[0] for p in pts])
    f = np.concatenate([fp, fs_, fq]); d = np.concatenate([np.ones(300), np.zeros(500), [10 ** (p[1] / 20) for p in pts]])
    A = np.cos(np.pi * np.outer(f, K)); w = np.concatenate([np.full(300, 1 / 2e-3), np.full(500, 10 ** (att / 20)), np.full(len(pts), 3e4)]); w0 = w.copy()
    for _ in range(60):
        c = np.linalg.lstsq(A * w[:, None], d * w, rcond=None)[0]; e = np.abs(A @ c - d) * w0; w[:800] *= np.clip((e[:800] + 0.05) / 0.6, 0.8, 1.25) ** 0.3
    return lambda q: np.abs(np.cos(np.pi * np.outer(np.atleast_1d(q), K)) @ c)


db = lambda x: 20 * np.log10(np.abs(x) + 1e-12)
def ratio(H, a, b, fs=44.1):
    f = np.linspace(a, b, 600); S = lambda q: np.where(q > 4, (4 / q) ** 4, 1.0)
    return 10 * np.log10(np.sum(S(fs - f) * H((fs - f) / fs) ** 2) / np.sum(S(f) * H(f / fs) ** 2))
print("filter              | printed point: datasheet, two-corner model, refit (dB)      | refit: stopband, passband error")
R = {}
for nm, pb, sb, att, pts, n in CH:
    h = remez(pb, sb, att); old = lambda q, h=h: np.abs(signal.freqz(h, worN=np.pi * np.atleast_1d(q))[1]); new = fit(pb, sb, att, pts, n); R[nm] = (old, new)
    g = np.linspace(sb, 1, 3000); p = np.linspace(0, pb, 2000)
    print(f"{nm:20s}| " + "; ".join(f"{a:.4f} fs: {b:.1f}, {db(old(a))[0]:.2f}, {db(new(a))[0]:.2f}" for a, b in pts).ljust(62) + f"| {db(new(g)).max():.0f} dB, {np.abs(db(new(p))).max():.3f} dB")
print("\nat 44.1 kHz, gain / alias in dB")
print("filter               model   |      20 kHz      |      21 kHz      |     21.5 kHz     |      22 kHz      | fs/2   | alias/signal 19-22.05k | 21-22.05k")
for nm, v in R.items():
    for tag, H in zip(("corners", "refit"), v):
        print(f"{nm:20s} {tag:8s}| " + " | ".join(f"{db(H(f/44.1))[0]:6.2f} / {db(H(1-f/44.1))[0]:6.1f}" for f in (20, 21, 21.5, 22)) + f"  | {db(H(0.5))[0]:5.2f}  | {ratio(H, 19, 22.05):6.1f}  | {ratio(H, 21, 22.05):6.1f}")
if len(sys.argv) > 1:
    from PIL import Image
    a = np.asarray(Image.open(sys.argv[1]).convert("RGB")).astype(int); X0, X1, Y0, Y9 = 59.0, 927.5, 130.3, 612.0   # 5 kHz, 100 kHz, 0 dB, -9 dB on the figure's frame
    C = {"Slow 44.1": (a[..., 0] > 230) & (np.abs(a[..., 1] - 95) < 35) & (a[..., 2] < 90), "Sharp 44.1": (a[..., 2] > 180) & (a[..., 0] < 60) & (a[..., 1] < 60)}
    print("\nRME ADI-2 Pro manual, AD filter curves at 44.1 kHz: frequency (kHz) at which the curve passes")
    for k, M in C.items():
        o = []
        for g in (-1, -2, -3, -4, -6, -8):
            y = int(round(Y0 + (Y9 - Y0) * -g / 9)); x = np.concatenate([np.where(M[yy, 250:600])[0] + 250 for yy in (y - 1, y, y + 1)])
            o.append(f"{g} dB: {5 * 20 ** ((x.mean() - X0) / (X1 - X0)):.2f}" if len(x) else f"{g} dB: -")
        print(f"   {k:10s} " + ", ".join(o))
    for nm in ("AK5578 slow", "AK5578 sharp"):
        q = np.linspace(0.2, 0.6, 8001); v = db(R[nm][1](q)); print(f"   {nm} refit: " + ", ".join(f"{g} dB: {44.1 * q[np.argmax(v < g)]:.2f}" for g in (-1, -2, -3, -4, -6, -8)))
