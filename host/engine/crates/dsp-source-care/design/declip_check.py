# SPDX-License-Identifier: MIT
"""The Rust declipper and peak lift on test music, and what they do to files that were never clipped.

usage: declip_check.py KIND[,KIND..]
error: power of the difference to the true signal on the clipped samples, dB relative to the true signal there.
"""
import sys
import numpy as np
import corpus as c
import run

if __name__ == "__main__":
    for kind in sys.argv[1].split(","):
        for seed in (1, 2):      # the study that chose the method used seed 0
            x = c.cached_44k1(kind, seed, "sharp_full_src")
            x = x / np.max(np.abs(x)) * 0.97
            same = np.array_equal(run.through(["declip"], x, 44100), x)
            r = run.scan({"a": x}, 44100)["a"]
            line = f"{kind + str(seed):12s} never clipped: {r['clipped_runs']} runs found, output {'identical' if same else 'CHANGED'}, limiter mark {r['limiter_excess_db']} |"
            for drive in (1, 3, 6, 9):
                t = x * 10 ** (drive / 20)
                y = np.clip(t, -0.97, 0.97)
                for bits in ((0, 16) if drive == 3 else (0,)):
                    u = c.dither16(y) if bits else y
                    z = run.through(["declip"], u, 44100)
                    m = np.abs(t) > 0.97
                    e = lambda q: 10 * np.log10(np.sum((q - t)[m] ** 2) / np.sum(t[m] ** 2))
                    wrong = np.sum((z != u) & ~m)
                    line += f" +{drive} dB{' 16 bit' if bits else ''}: {100 * m.mean():.2f} % {e(u):.1f} -> {e(z):.1f} ({wrong} others touched, max {np.max(np.abs(z)) / 0.97:.2f})"
            print(line, flush=True)
