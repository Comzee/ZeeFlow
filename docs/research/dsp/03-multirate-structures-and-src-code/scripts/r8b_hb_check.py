#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""r8b_hb_check.py: r8brain x16 (44.1k->705.6k) composite response near the last half-band stage's image region.
Prints the gain at the images of 20 kHz / 21 kHz / 22.05 kHz in the 352.8k-centred region and at 88.2k/176.4k-centred ones."""
import subprocess, numpy as np
B = "build/r8b_ir"
for att in ["206.91", "180.15", "136.45"]:
    y = np.frombuffer(subprocess.run([B, "44100", "705600", "2", att, "0", "8192", "4096"], capture_output=True).stdout, dtype=np.float64)
    nz = np.nonzero(y)[0]; h = y[nz[0]:nz[-1]+1]; n = 1 << 22
    H = np.abs(np.fft.rfft(h, n)); H /= H[0]; fs = 705600.0
    g = lambda f: 20*np.log10(H[int(round(f*n/fs))] + 1e-300)
    row = [f"{c/1e3:g}k-{f/1e3:g}k:{g(c-f):7.1f}" for c in (88200, 176400, 352800) for f in (20000, 21000, 22050)]
    print(f"att={att}: " + "  ".join(row))
