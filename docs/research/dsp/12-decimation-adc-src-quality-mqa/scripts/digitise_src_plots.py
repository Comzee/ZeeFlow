#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""How accurately can a converter's band edge be read off Hydrogenaudio's "Impulse Transition" plots?
Digitises the yellow curve of each saved plot (index 10 of a result page, 96 -> 44.1 kHz), calibrating both axes on the plot's own
grid lines, and checks the readings against converters measured here directly: tones through the installed FFmpeg (its default
swresample, and libsoxr at precision 20 = HQ and 28 = VHQ).
Usage: python3 digitise_src_plots.py PLOT_DIR SCRATCH      (PLOT_DIR holds <name>-10.webp; needs ffmpeg and Pillow)
Computed here."""
import glob
import os
import subprocess
import sys
import numpy as np
from PIL import Image
from scipy.io import wavfile

SRC, SCR = sys.argv[1], sys.argv[2]
FQ = [20.0, 21.0, 21.5, 21.9, 22.05, 22.5, 23.0, 23.5]


def groups(idx):
    out = [[idx[0]]]
    for i in idx[1:]:
        out[-1].append(i) if i - out[-1][-1] <= 2 else out.append([i])
    return [float(np.mean(g)) for g in out]


def digitise(webp):
    png = os.path.join(SCR, "plot.png")
    subprocess.run(["ffmpeg", "-v", "error", "-y", "-i", webp, png], check=True)
    a = np.asarray(Image.open(png).convert("RGB")).astype(int)
    black = a.sum(2) < 30
    r = np.where(black.mean(1) > .5)[0]; c = np.where(black.mean(0) > .5)[0]
    r0, r1, c0, c1 = r.min(), r.max(), c.min(), c.max()
    p = a[r0:r1 + 1, c0:c1 + 1]
    grey = (abs(p[..., 0] - p[..., 1]) < 6) & (abs(p[..., 1] - p[..., 2]) < 6) & (p[..., 0] > 25) & (p[..., 0] < 200)
    gx = groups(np.where(grey.mean(0) > .4)[0]); gy = groups(np.where(grey.mean(1) > .4)[0])
    # vertical grid: 18, 19, ... 24 kHz. horizontal: every 6 dB; the 0 dB line is hidden under the ideal filter, so one gap is 12 dB
    kx = np.polyfit(gx, 18.0 + np.arange(len(gx)), 1)
    st = np.median(np.diff(gy)); n = np.round((np.array(gy) - gy[0]) / st)
    ky = np.polyfit(gy, 6.0 - 6.0 * n, 1)
    rx = np.abs(np.polyval(kx, gx) - 18 - np.arange(len(gx))).max() * 1e3
    ry = np.abs(np.polyval(ky, gy) - 6 + 6 * n).max()
    yel = (p[..., 0] > 110) & (p[..., 1] > 95) & (p[..., 2] < 90) & (p[..., 0] - p[..., 2] > 80)
    yel[: int(gy[0]) + 14, : int(gx[0]) + 110] = False           # the legend text
    f, lv, lo, hi = [], [], [], []
    for x in range(p.shape[1]):
        y = np.where(yel[:, x])[0]
        if len(y):
            f.append(np.polyval(kx, x)); lv.append(np.polyval(ky, y.mean()))
            hi.append(np.polyval(ky, y.min())); lo.append(np.polyval(ky, y.max()))
    return np.array(f), np.array(lv), np.array(lo), np.array(hi), (kx[0] * 1e3, -ky[0], rx, ry)


def cross(f, L, level):
    """frequency where the curve first passes below `level`"""
    i = np.where(L < level)[0]
    if not len(i): return float("nan")
    i = i[0]
    return f[i] if i == 0 else float(np.interp(level, [L[i], L[i - 1]], [f[i], f[i - 1]]))


def measured(af, freqs):
    """gain of a 96 kHz tone at f after conversion, read at f or at 44.1 - f"""
    n = 96000 * 3; t = np.arange(n) / 96000.0; res = []
    for fk in freqs:
        f0 = fk * 1e3 + (0.7 if abs(fk - 22.05) < 1e-6 else 0.0)      # keep the folded copy off its own mirror
        wavfile.write(f"{SCR}/t.wav", 96000, (0.25 * np.sin(2 * np.pi * f0 * t)).astype(np.float32))
        subprocess.run(["ffmpeg", "-v", "error", "-y", "-i", f"{SCR}/t.wav", "-af", af, "-c:a", "pcm_f32le", f"{SCR}/o.wav"], check=True)
        _, y = wavfile.read(f"{SCR}/o.wav"); y = y[22050:22050 + 65536].astype(float)
        fo = f0 if f0 < 22050 else 44100 - f0
        k = np.arange(len(y)); w = np.hanning(len(y))
        B = np.stack([np.cos(2 * np.pi * fo / 44100 * k), np.sin(2 * np.pi * fo / 44100 * k)], 1)
        co = np.linalg.lstsq(B * w[:, None], y * w, rcond=None)[0]
        res.append(20 * np.log10(np.hypot(*co) / 0.25 + 1e-12))
    return res


print("gain in dB at", " ".join(f"{q:6.2f}" for q in FQ), "kHz |  -3 dB   -6 dB  -60 dB  -96 dB at kHz | grid step Hz/px, dB/px; calibration residual Hz, dB")
D = {}
for w in sorted(glob.glob(SRC + "/*-10.webp")):
    name = os.path.basename(w)[:-8]
    f, L, lo, hi, cal = digitise(w)
    D[name] = (f, L)
    g = [f"{np.interp(q, f, L):6.1f}" if q <= f.max() and np.interp(q, f, L) > -98 else "  <-98" for q in FQ]
    print(f"{name:12s}", " ".join(g), "|", " ".join(f"{cross(f, L, v):7.3f}" for v in (-3, -6.02, -60, -96)),
          f"| {cal[0]:.2f} {cal[1]:.3f}; {cal[2]:.1f} {cal[3]:.2f}")
np.savez(f"{SCR}/src_curves.npz", **{k: np.stack([v[0], v[1]]) for k, v in D.items()})
print("\ncontrol: the same converters measured here with tones, and plot reading minus measurement")
for name, af in (("ffdefault", "aresample=44100"), ("soxrhq", "aresample=44100:resampler=soxr:precision=20"),
                 ("soxrvhq", "aresample=44100:resampler=soxr:precision=28")):
    m = measured(af, FQ); f, L = D[name]
    print(f"{name:12s}", " ".join(f"{v:6.1f}" for v in m), "| difference",
          " ".join(f"{np.interp(q, f, L) - v:+5.2f}" if v > -95 else "  -  " for q, v in zip(FQ, m)))
