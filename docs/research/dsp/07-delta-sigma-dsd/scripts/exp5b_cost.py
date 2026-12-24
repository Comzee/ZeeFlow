# SPDX-License-Identifier: MIT
"""exp5b_cost.py - CPU cost per output sample of our plain and pruned-tree modulators (computed here).

Single thread, scalar C (-O2, no SIMD effort), double precision, one channel; the machine is whatever runs it
(record the CPU with the result). Reports ns per output sample and the real-time factor at DSD64..DSD1024 for
stereo (2 channels).
"""
import time, platform, subprocess
import numpy as np
from sdmlib import *

fs = DSD["DSD64"]
N = 1 << 19
u, _ = sine(N, fs, 1000.0, 0.4)
cpu = subprocess.run(["sh", "-c", "grep -m1 'model name' /proc/cpuinfo"], capture_output=True, text=True).stdout
print("CPU:", cpu.strip())
for n in (5, 7):
    z, p, fc = butter_for_hinf(n, 1.5, fs, opt_zero_freqs(n, 20000.0))
    sos = to_sos(z, p)
    for M in (1, 4, 8, 16, 32, 64):
        t0 = time.perf_counter()
        if M == 1:
            run_sdm(sos, u)
        else:
            run_pt(sos, u, M)
        dt = (time.perf_counter() - t0) / N * 1e9
        rt = {r: round(2 * f * dt * 1e-9, 2) for r, f in DSD.items()}
        print(f"order {n} M {M}: {dt:.0f} ns/sample; stereo CPU-seconds per audio second: {rt}", flush=True)
