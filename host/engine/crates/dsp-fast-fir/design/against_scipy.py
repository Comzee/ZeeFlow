# SPDX-License-Identifier: MIT
"""The command-line program, stereo, against scipy.signal.upfirdn: several ratios and plans, the whole convolution.

    cargo build --release --example run
    python3 against_scipy.py PATH_TO_THE_BUILT_run

Scipy sums in plain double, one product after the other, so the differences are mostly its own rounding: they stay
the same when the program runs in double-double.
"""
import os, subprocess, sys, tempfile
import numpy as np, scipy.signal as sg

F = sys.argv[1]
W = tempfile.mkdtemp() + os.sep
x = np.random.default_rng(5).uniform(-1, 1, (30000, 2))
x.tofile(W + "in.f64")
for up, down, taps in ((16, 1, 65536), (1, 1, 20000), (1, 8, 30000), (160, 147, 40000)):
    subprocess.run([F, "sinc", str(up), str(down), str(taps), W + "h.f64"], check=True)
    h = np.fromfile(W + "h.f64")
    want = np.stack([sg.upfirdn(h, x[:, c], up, down) for c in (0, 1)], 1)
    for extra in (["plan=graded-save:64:4"], ["plan=add:4096:1024:2"], ["precise", "plan=save:1024:512:1"]):
        subprocess.run([F, "run", W + "h.f64", str(up), str(down), W + "in.f64", W + "out.f64", "channels=2", *extra], check=True, capture_output=True)
        got = np.fromfile(W + "out.f64").reshape(-1, 2)
        assert abs(len(got) - len(want)) <= 1, "length"  # upfirdn may count one zero more or less at the end
        n = min(len(got), len(want))
        print(f"{taps} taps, {up}/{down}, {' '.join(extra):30} largest difference {np.abs(got[:n] - want[:n]).max():.1e}")
for name in ("in", "h", "out"):
    os.remove(W + name + ".f64")
os.rmdir(W)
