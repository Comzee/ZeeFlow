# SPDX-License-Identifier: MIT
"""Can peaks that a limiter took down be put back from the file alone?

The gain a limiter applied is not in the file. What the file does show is a pile-up: many short-time peaks at one ceiling.
If the peaks just under the ceiling thin out at a rate of `lam` per dB, peaks that would have gone over it exceed it by 1/lam dB
on average (exponential tail). This study raises every limited passage by that average, smoothly, and asks whether
the result is nearer to the true signal than the limited file. It prints the error of both and the true mean excess.
usage: delimit_study.py KIND[,KIND..]
"""
import sys
import numpy as np
from scipy.ndimage import maximum_filter1d
import corpus as c

BLOCK = 441   # 10 ms


def pile_up(y):
    """Ceiling, share of loud blocks that touch it, and mean excess in dB from the thinning rate below it."""
    p = np.abs(y[: len(y) // BLOCK * BLOCK]).reshape(-1, BLOCK).max(1)
    top = p.max()
    db = 20 * np.log10(np.maximum(p, 1e-9) / top)
    at = np.sum(db > -0.1)
    near = np.sum((db <= -0.1) & (db > -3.1))
    lam = (np.log(at + near) - np.log(max(at, 1))) / 3.0
    return top, at, near, 1 / max(lam, 1e-3)


def expand(y, top, excess_db, width):
    """Gain e(t) >= 1 that reaches the mean excess where a peak touches the ceiling and fades over `width` samples."""
    hit = (np.abs(y) > top * 10 ** (-0.1 / 20)).astype(float)
    m = maximum_filter1d(hit, 2 * width + 1)
    k = np.hanning(2 * width + 3)[1:-1]
    e = np.convolve(m, k / k.sum(), mode="same")
    return y * 10 ** (excess_db * e / 20)


if __name__ == "__main__":
    taps = c.converters()["sharp_full_src"]
    for kind in sys.argv[1].split(","):
        x = c.to_44k1(c.cached(kind, 1)[: c.HI * 12], taps)
        x = x / np.max(np.abs(x)) * 0.97
        for name in ("untouched", "soft clip +6", "limiter 1.5 ms +3", "limiter 1.5 ms +6", "limiter 6 ms +6"):
            if name == "untouched":
                t, y = x, x
            elif name.startswith("soft"):
                t, y = x * 2, c.softclip(x, 6.0)
            else:
                d = float(name.split("+")[1])
                look = 64 if "1.5" in name else 256
                y, g = c.limiter(x, d, look=look)
                t = x * 10 ** (d / 20)
            top, at, near, ex = pile_up(y)
            over = 20 * np.log10(np.maximum(np.abs(t), 1e-9) / np.maximum(np.abs(y), 1e-9))[np.abs(y) > top * 0.989]
            e = lambda q: 10 * np.log10(np.sum((q - t) ** 2) / np.sum(t ** 2) + 1e-30)
            line = f"{kind:10s} {name:18s} blocks at top {at:4d}, in the 3 dB below {near:4d}, excess est {ex:5.1f} true {over.mean():4.1f} dB | error before {e(y):7.1f}"
            for w in (8, 32, 128, 512):
                line += f"  w{w} {e(expand(y, top, min(ex, 6.0), w)):6.1f}"
            print(line, flush=True)
