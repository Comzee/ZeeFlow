# SPDX-License-Identifier: MIT
"""What gain keeps the balance? For every view (balance.views), kind of music, listening level and drop: the exact answer for that piece alone.
Writes them to the file named (default needs.npz here, not in the repository) for fit.py and prints the means. Under two minutes with two processes on a free computer, three to five on a busy one: four ear models, 48 pieces and levels each, six drops."""
import sys
import numpy as np
from multiprocessing import Pool
import hearing as h, kinds, balance as b

LEVELS, DROPS, FRAMES = (70, 78, 86), (5, 10, 20, 30, 40, 50), 80
SEEDS = (1, 2)


def one(kind):
    V, need, weight = b.views(), {}, {}
    for v, (name, m) in enumerate(V.items()):
        for l, spl in enumerate(LEVELS):
            for s in SEEDS:
                p, g = b.Piece(kinds.make(kind, s, bend_db=2 * (s - 1)), m, spl, FRAMES), None
                for d, drop in enumerate(DROPS):
                    g = p.need(drop, g, steps=5 if g is None else 4)
                    need[v, l, d, s - 1], weight[v, l, d, s - 1] = g, np.interp(np.log(b.KNOTS), np.log(m.fc), p.weight, left=0, right=0)
    pack = lambda x: np.array([[[[x[v, l, d, s] for s in range(len(SEEDS))] for d in range(len(DROPS))] for l in range(len(LEVELS))] for v in range(len(V))])
    return pack(need), pack(weight)


if __name__ == "__main__":
    np.set_printoptions(precision=1, suppress=True, linewidth=200)
    with Pool(2) as pool:
        r = pool.map(one, kinds.SPECTRA, chunksize=1)
    N, W = (np.stack([x[i] for x in r]) for i in (0, 1))          # (kind, view, level, drop, seed, knot)
    np.savez(sys.argv[1] if len(sys.argv) > 1 else "needs.npz", need=N, weight=W, knots=b.KNOTS, drops=DROPS)
    mean = lambda ax_sel, d: np.sum(N[ax_sel][..., d, :, :] * W[ax_sel][..., d, :, :], axis=tuple(range(N[ax_sel].ndim - 2))) / np.maximum(np.sum(W[ax_sel][..., d, :, :], axis=tuple(range(N[ax_sel].ndim - 2))), 1e-9)
    print("weighted means, dB, at Hz       ", b.KNOTS)
    for d, drop in enumerate(DROPS):
        for v, name in enumerate(b.views()):
            print(f"{drop:3d} dB down  {name:18s}", mean((slice(None), v), d))
        print(f"{drop:3d} dB down  tones, ISO 226     ", h.tones_need(b.KNOTS, 80, drop))
