# SPDX-License-Identifier: MIT
"""An independent check of whole conversions: random noise through the command-line program, against
the defining sum in 80-bit arithmetic, at 400 output samples of each job spread over the file.

usage: check_engine.py RESAMPLE_PROGRAM"""
import math
import subprocess
import sys
import tempfile
import numpy as np

L = np.longdouble
rng = np.random.default_rng(5)
jobs = [(44100, 48000, 128), (44100, 705600, 128), (44100, 768000, 512), (96000, 44100, 256), (192000, 48000, 64),
        (44100, 705600, 16384), (48000, 44100, 8192), (2822400, 44100, 128), (44100, 11289600, 64)]
print("   from        to   periods   length exact   largest error, dB re the peak: direct, transform")
with tempfile.TemporaryDirectory() as d:
    for source, output, periods in jobs:
        g = math.gcd(source, output)
        up, down = output // g, source // g
        n = 60_001 if source < 1e6 else 600_001
        x = rng.uniform(-1, 1, n)
        x.tofile(f"{d}/in")
        errors = []
        for mode in ("--direct", "--transform"):
            subprocess.run([sys.argv[1], f"{d}/in", f"{d}/out", "--from", str(source), "--to", str(output), mode,
                            "--periods", str(periods), "--write-taps", f"{d}/t"], check=True, stderr=subprocess.DEVNULL)
            y = np.fromfile(f"{d}/out")
            assert len(y) == -(-n * up // down)
            h = np.fromfile(f"{d}/t0.f64")
            centre = (len(h) - 1) // 2
            worst = 0.0
            for m in np.concatenate([[0, 1, len(y) - 1], rng.integers(0, len(y), 397)]):
                t = int(m) * down + centre
                first, last = max(0, -(-(t - len(h) + 1) // up)), min(n - 1, t // up)
                k = np.arange(first, last + 1)
                worst = max(worst, abs(float((x[k].astype(L) * h[t - k * up].astype(L)).sum() - L(y[m]))))
            errors.append(20 * math.log10(worst / np.abs(y).max()))
        print(f"{source:7d} {output:9d} {periods:8d}   yes            {errors[0]:7.1f}  {errors[1]:7.1f}", flush=True)
