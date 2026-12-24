# SPDX-License-Identifier: MIT
"""Does the limiter mark mistake a steady tone or a drum machine for a limiter?

usage: steady_check.py KIND[,KIND..]
Per signal: 10 ms blocks whose peak lies within 0.1 dB of the highest, spread (standard deviation) of the sample
0.73 ms before those peaks relative to the peak, and the verdict of the Rust scan.
"""
import sys
import numpy as np
import corpus as c
import run

FS, BLOCK, FAR = 44100, 441, 32


def stat(y):
    n = len(y) // BLOCK * BLOCK
    b = np.abs(y[:n]).reshape(-1, BLOCK)
    k = b.argmax(1) + np.arange(n // BLOCK) * BLOCK
    p = np.abs(y[k])
    k = k[(p > p.max() * 10 ** (-0.1 / 20)) & (k >= FAR)]
    return len(k), float(np.std(np.abs(y[k - FAR] / y[k]))) if len(k) else 0.0


def show(name, y):
    n, spread = stat(y)
    v = run.scan({"a": y}, FS)["a"]["limiter_excess_db"]
    print(f"{name:28s} blocks at the top {n:5d}  spread {spread:6.3f}  {'no mark' if v is None else f'LIMITED, lift {v} dB'}", flush=True)


if __name__ == "__main__":
    t = np.arange(FS * 120) / FS
    rng = np.random.default_rng(1)
    s = t[: FS * 2 // 5]
    kick = 0.8 * np.sin(2 * np.pi * (48 * s + 2.7 * (1 - np.exp(-s / 0.03)))) * np.exp(-s / 0.12)
    hat = 0.05 * rng.standard_normal(2000) * np.exp(-np.arange(2000) / 400)
    drum = np.zeros(len(t))
    for at in np.arange(0.5, 119, 0.5):
        drum[int(at * FS):][: len(kick)] += kick
    hats = drum.copy()
    for at in np.arange(0.25, 119, 0.25):
        hats[int(at * FS):][: len(hat)] += hat
    show("997 Hz", 0.9 * np.sin(2 * np.pi * 997 * t))
    show("50 Hz", 0.9 * np.sin(2 * np.pi * 50 * t))
    show("kick drum loop", drum)
    show("kick and hat loop", hats)
    show("the same, 16 bits, dither", c.dither16(hats))
    show("the same with loud hiss", hats + 0.01 * rng.standard_normal(len(t)))
    for kind in sys.argv[1].split(","):
        x = c.cached_44k1(kind, 0, "sharp_full_src")
        x = x / np.max(np.abs(x)) * 0.97
        show(f"{kind}, untouched", x)
        for d, look in ((3, 64), (6, 64), (6, 256), (9, 64)):
            show(f"{kind}, limiter {look / 44.1:.1f} ms +{d} dB", c.limiter(x, d, look=look)[0])
