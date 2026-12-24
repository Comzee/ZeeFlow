# SPDX-License-Identifier: MIT
"""Checks the light filter's taps as the Rust code writes them, in 80-bit arithmetic.

usage: check_light_filter.py RESAMPLE_PROGRAM"""
import hashlib
import subprocess
import sys
import tempfile
import numpy as np

L = np.longdouble
PI = L("3.14159265358979323846264338327950288")
db = lambda x: 20 * np.log10(float(x))
print("factor  taps   worst error of any phase, dB, up to            sum of  |H|: ripple 0..1/8   images of 0..1/8")
print("               1/16      1/8     of the intermediate rate      |w|          dB                  dB")
with tempfile.TemporaryDirectory() as d:
    open(f"{d}/in", "wb").write(np.zeros(8).tobytes())
    for log in range(1, 9):
        r = 1 << log
        subprocess.run([sys.argv[1], f"{d}/in", f"{d}/out", "--from", "44100", "--to", str(44100 * 8 * r), "--two-stage",
                        "--periods", "16", "--write-taps", f"{d}/t"], check=True, stderr=subprocess.DEVNULL)
        h = np.fromfile(f"{d}/t1.f64").astype(L)
        assert len(h) == 16 * r
        digest = hashlib.sha256(open(f"{d}/t1.f64", "rb").read()).hexdigest()
        f = np.arange(0, 201, dtype=L) / 200 / 8                       # cycles per intermediate sample
        half = f <= L(1) / 16
        worst, worst_half, gain = L(0), L(0), L(0)
        ideal_sum = np.zeros((len(f), 1), dtype=np.clongdouble)
        phases = []
        for p in range(r):
            w = h[p::r]
            t = np.arange(16, dtype=L) - 8 + L(p) / r                  # delay of each tap, less the ideal delay
            a = 2 * PI * np.outer(f, t)
            e = np.hypot(np.cos(a) @ w - 1, np.sin(a) @ w)
            phases.append((np.cos(a) - 1j * np.sin(a)) @ w)            # 1 for a perfect delay
            worst, worst_half = max(worst, e.max()), max(worst_half, e[half].max())
            gain = max(gain, np.abs(w).sum())
        P = np.array(phases)                                          # phase x frequency
        # images: H at k * fm + f is the DFT over phases of those errors
        n = np.arange(r)
        image = 0.0
        for k in ([1, r // 2, r - 1] if r > 2 else [1]):
            image = max(image, np.abs(np.exp(-2j * np.pi * n * k / r) @ P.astype(complex) / r).max())
        ripple = np.abs(np.abs(P.mean(axis=0)) - 1).max()
        print(f"{r:5d}  {len(h):5d}   {db(worst_half):7.1f}  {db(worst):7.1f}                            {float(gain):.2f}"
              f"       {db(ripple):7.1f}             {db(image):7.1f}   sha256 {digest[:16]}")
