# SPDX-License-Identifier: MIT
"""How long must a change last for the music at hand? The table in src/length.rs, made here.

For each length on offer and each band the highest level (dB, 0 = a sine at full scale) at which a tone in the band can be muted without a sound of
its own, less a margin of 3 dB: the excess of curve.py's curve, turned round, at the band's worst frequency. The levels of all bands add up as energies.

    python3 lengths.py          (a few seconds)
"""
import numpy as np
from ear import *
from bound import excess
from curve import cosines

A = [-0.550931, 0.058732, 0.001376]                        # curve.py, and src/curve.rs
LENGTHS = [6, 10, 15, 22, 32, 45, 60, 80, 90]              # ms
EDGES = [0, 50, 100, 150, 200, 300, 400, 550, 750, 1000, 1400, 2000, 2800, 4000, 5600, 8000, 11000, 16000]
MARGIN = 3.0                                               # dB under the threshold

if __name__ == "__main__":
    k = cosines(A)
    print("pub const LEVELS: [[f32; BANDS]; LENGTHS.len()] = [")
    for ms in LENGTHS:
        row = [-max(excess(k, f, ms / 1000) for f in np.geomspace(max(lo, 22), hi, 14)) - MARGIN for lo, hi in zip(EDGES, EDGES[1:])]
        print("    [" + ", ".join(f"{v:.1f}" for v in row) + f"], // {ms} ms")
    print("];")
