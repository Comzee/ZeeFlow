#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""The 16 MQA "render" upsampling filters, as extracted by Mans Rullgard from a Bluesound firmware
(code.videolan.org/mansr/mqa, file render-filters.txt, 2017): frequency and time behaviour.

Each filter has an x2, x4 and x8 kernel used to upsample a double-rate (88.2/96 kHz) stream to 2x, 4x,
8x that rate. Coefficients are scaled for unity DC gain (sum = 1). This script reads the file (path as
argument), and for each filter's x2 kernel (output rate 2*96 = 192 kHz) and x4 kernel (384 kHz) reports:
  - length, sum, whether the kernel is a Nyquist (interpolating) filter (one polyphase branch = delta)
  - passband gain at 10, 20, 30, 40, 44, 48 kHz (input 96 kHz, so the input band is 0-48 kHz)
  - image rejection: an input tone at f makes an image at 96 - f (x2); gain at 96-f for f = 20, 30, 40 kHz
  - gain at the first image of DC (96 kHz, must be -inf for no DC image)
  - phase type: fraction of zeros inside the unit circle (1.0 = minimum phase), group delay at 1 and 20 kHz
  - time spread: span (us) where |h| > 1e-3 and 1e-5 of its peak, position of the peak, energy before peak
The same is computed with the input at 88.2 kHz by scaling (frequencies scale by 88.2/96).
Computed here. Run: python3 mqa_render_filters.py render-filters.txt
"""
import sys
import numpy as np
from scipy import signal


def parse(path):
    filters = {}
    cur = None
    for line in open(path):
        s = line.rstrip("\n")
        if s.startswith("filter "):
            cur = int(s.split()[1])
            filters[cur] = {"x2": [], "x4": [], "x8": []}
            continue
        if cur is None or not s.strip() or s.startswith("x2") or s.startswith("---"):
            continue
        cols = {"x2": s[0:24], "x4": s[24:48], "x8": s[48:]}
        for k, v in cols.items():
            v = v.strip()
            if v:
                filters[cur][k].append(float(v))
    return {k: {kk: np.array(vv) for kk, vv in v.items()} for k, v in filters.items()}


def gdb(h, f, fs):
    _, H = signal.freqz(h, worN=np.atleast_1d(f), fs=fs)
    return 20 * np.log10(np.abs(H) + 1e-300)


def report(idx, h, L, fs_in=96000.0):
    fs = L * fs_in
    gain = L  # an upsampler by L needs DC gain L; coefficients are scaled for unity
    hh = h * gain
    n = len(h)
    # Nyquist check: one polyphase branch is a delta
    branches = [hh[p::L] for p in range(L)]
    nyq = any(np.sum(np.abs(b) > 1e-9) == 1 and abs(np.max(np.abs(b)) - 1) < 1e-6 for b in branches)
    pb = gdb(hh, [10e3, 20e3, 30e3, 40e3, 44e3, 48e3], fs) - 20 * np.log10(gain)
    img = gdb(hh, [fs_in - 20e3, fs_in - 30e3, fs_in - 40e3, fs_in], fs) - 20 * np.log10(gain)
    z = np.roots(h) if n > 1 else np.array([])
    inside = np.mean(np.abs(z) < 1.0) if len(z) else 1.0
    w, gd = signal.group_delay((h, [1.0]), w=[1e3, 20e3], fs=fs)
    a = np.abs(h) / np.max(np.abs(h))
    pk = int(np.argmax(np.abs(h)))
    def span(th):
        idxs = np.where(a > th)[0]
        return (idxs[-1] - idxs[0] + 1) / fs * 1e6
    pre = np.sum(h[:pk] ** 2) / np.sum(h ** 2)
    return (f"f{idx:<2d} x{L} n={n:3d} sum={np.sum(h):.6f} nyquist={'Y' if nyq else 'N'} "
            f"PB10/20/30/40/44/48k = {' '.join(f'{x:6.2f}' for x in pb)} | "
            f"img(76/66/56k, 96k) = {' '.join(f'{x:6.1f}' for x in img)} | "
            f"zeros_in={inside:.2f} gd1k={gd[0]/fs*1e6:6.1f}us gd20k={gd[1]/fs*1e6:6.1f}us | "
            f"pk@{pk/fs*1e6:5.1f}us span-60={span(1e-3):6.1f}us span-100={span(1e-5):6.1f}us pre_energy={10*np.log10(pre+1e-300):6.1f}dB")


def main():
    path = sys.argv[1]
    F = parse(path)
    print(f"{len(F)} filters parsed; lengths x2/x4/x8:")
    for i, d in F.items():
        print(f"  filter {i:2d}: {len(d['x2'])} / {len(d['x4'])} / {len(d['x8'])}")
    print("\nInput rate 96 kHz (multiply frequencies by 0.91875 for 88.2 kHz). Gains in dB.")
    for i, d in F.items():
        print(report(i, d["x2"], 2))
    print()
    for i, d in F.items():
        print(report(i, d["x4"], 4))
    # is x4 the x2 kernel convolved with something / interpolated? check x4[::2] vs x2/2
    print("\nRelation x4 -> x2: max|x4[k0::2]*2 - x2| for the best offset k0")
    for i, d in F.items():
        x2, x4 = d["x2"], d["x4"]
        best = min(range(2), key=lambda k: np.max(np.abs(2 * x4[k::2][:len(x2)] - x2[:len(x4[k::2])])) if len(x4[k::2]) else 9)
        m = min(len(x2), len(x4[best::2]))
        print(f"  filter {i:2d}: offset {best}, maxdiff {np.max(np.abs(2 * x4[best::2][:m] - x2[:m])):.2e}")


if __name__ == "__main__":
    main()
