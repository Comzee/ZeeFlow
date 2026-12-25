# SPDX-License-Identifier: MIT
"""Balance of music played softer: nothing, the present shelves, two shelves as other programs have them ("practice"), ours, and the best fixed curve there can be. Pieces that the fit has not seen.
Then the pieces that get most and least of ours, how far each band is over the threshold of hearing, and what becomes of the largest sample; at the end the
other yardstick: single tones that are all equally loud at the reference (ISO 226:2023), which music is not.

    python3 compare.py [needs.npz]        about a minute, two processes. With the file of needs.py also the best fixed curve.

Every figure is dB of gain, + too much, - missing, against the middle (500 Hz to 2 kHz), as in balance.Piece.error_db."""
import os, sys
import numpy as np
from multiprocessing import Pool
import balance as b, hearing as h, kinds, law, fit

sys.path.append(os.path.join(os.path.dirname(os.path.abspath(__file__)), "../../dsp-level/design"))
DROPS, WRONG, SEED = (10, 20, 30, 40), (-10, 0, 10), 11
PIECES = [(k, s) for k in kinds.SPECTRA for s in range(2)] + [("track", 0), ("track", 1)]


def signal(piece):
    kind, s = piece
    if kind == "track":
        import music
        x = np.asarray(music.track(90 + 40 * s, 100 + 25 * s, seconds=6))
        return x.mean(1) if x.ndim > 1 and x.shape[1] == 2 else (x.mean(0) if x.ndim > 1 else x)
    return kinds.make(kind, SEED + s, bend_db=(-2.5, 1.)[s])


def one(piece):
    best = None
    if len(sys.argv) > 1:
        k, drops, t, _ = fit.target(sys.argv[1])
        best = lambda f, d: np.interp(np.log(f), np.log(k), t[list(drops).index(d)])
    x, rows = signal(piece), []
    for v, (name, m) in enumerate(b.views().items()):
        for spl in ((72, 84) if piece[1] else (78,)):
            p = b.Piece(x, m, spl, 60, 5)
            def put(what, drop, gain):
                e = p.error_db(drop, gain)
                ok = p.weight > 0
                rows.append((what, drop, v, spl, *b.zones(m.fc, e, p.weight), np.sqrt(np.average(e[ok]**2, weights=p.weight[ok]))))
            for d in DROPS:
                put("nothing", d, law.nothing(m.f, d))
                put("shelves", d, law.shelves(m.f, d))
                put("practice", d, law.practice(m.f, d))
                put("ours", d, law.ours(m.f, d))
                if d == 10:
                    put("ours, no headroom", d, law.ours(m.f, d, 0.))
                if best:
                    put("best fixed", d, best(m.f, d))
                if d in (10, 20, 30):
                    put("ours, set 10 low", d, law.ours(m.f, d - 10))
                    put("ours, set 10 high", d, law.ours(m.f, d + 10))
            put("ours, set 10 high", 0, law.ours(m.f, 10))
            if v == 0:
                # Level over the threshold of hearing in quiet: each ERB by itself, the loudest tenth of the time, the strongest place of a zone.
                per = lambda g, d: np.percentile(m.per_erb(p.power * 10**((g - d) / 10)), 90, axis=0) - np.interp(np.log(m.f), np.log(h.F226), h.T23)
                for d in (0,) + DROPS:
                    for what, g in (("nothing", law.nothing(m.f, d)), ("shelves", law.shelves(m.f, d)), ("ours", law.ours(m.f, d))):
                        l = per(g, d)
                        rows.append(("over threshold " + what, d, v, spl, *[l[(m.f >= a) & (m.f < z)].max() for a, z in b.ZONES], 0.))
    # The largest sample, against the same music at the reference: signals here have their peak at 0 dB.
    X, f = np.fft.rfft(x), np.fft.rfftfreq(len(x), 1 / b.FS)
    def through(d):
        return np.fft.irfft(X * law.whole(f, d), len(x)) * 10**(-d / 20)
    for d in (2, 4, 6, 9) + DROPS:
        rows.append(("peak", d, 0, 0, *[20 * np.log10(abs(through(d)).max() / abs(x).max())] * 9, 0.))
    return rows


if __name__ == "__main__":
    np.set_printoptions(precision=1, suppress=True, linewidth=200, floatmode='fixed')
    with Pool(2) as pool:
        parts = pool.map(one, PIECES, chunksize=1)
    rows = [r for part in parts for r in part]
    a = np.array([r[1:] for r in rows], float)
    who = np.repeat(np.arange(len(PIECES)), [len(part) for part in parts])
    what = np.array([r[0] for r in rows])
    print("mean over pieces, levels and views; last: rms over all places, pieces, views       zones", [z[0] for z in b.ZONES], "Hz up")
    for d in (0,) + DROPS:
        for w in dict.fromkeys(what):
            s = (what == w) & (a[:, 0] == d)
            if s.any() and w[:4] not in ("over", "peak"):
                z = a[s, 3:-1]
                print(f"{-d:4d} dB  {w:18s}", np.nanmean(z, 0), f"  rms {np.sqrt(np.mean(a[s, -1]**2)):.2f}   by view", np.array([np.sqrt(np.mean(a[s & (a[:, 1] == v), -1]**2)) for v in range(4)]),
                      f"  worst piece {a[s, -1].max():.1f}")
    print("ours and the present shelves, each piece by itself (mean over levels and views): the least and the most of all pieces; same zones")
    for d in DROPS:
        for w in ("shelves", "ours"):
            z = np.array([np.nanmean(a[(what == w) & (a[:, 0] == d) & (who == i), 3:-1], 0) for i in range(len(PIECES))])
            print(f"{-d:4d} dB  {w:18s}", np.nanmin(z, 0), np.nanmax(z, 0))
    print("dB over the threshold of hearing, the loudest tenth of the time, mean and the piece with least; same zones")
    for d in (0,) + DROPS:
        for w in ("nothing", "shelves", "ours"):
            z = a[(what == "over threshold " + w) & (a[:, 0] == d), 3:-1]
            print(f"{-d:4d} dB  {w:18s}", z.mean(0), z.min(0))
    print("largest sample against the one at the reference, dB; mean and worst piece:")
    for d in (2, 4, 6, 9) + DROPS:
        z = a[(what == "peak") & (a[:, 0] == d), 3]
        print(f"{-d:4d} dB  {z.mean():6.1f} {z.max():6.1f}")
    print("single tones, equally loud at 80 phon: dB too much or missing, rms over the ERB scale from 20 Hz to 12.5 kHz, then at 25, 50, 100, 200, 500, 2000, 4000, 8000, 10000 Hz")
    f, at = h.F226, [int(np.argmin(np.abs(h.F226 - x))) for x in (25, 50, 100, 200, 500, 2000, 4000, 8000, 10000)]
    erb = np.log10(1 + .00437 * f)
    for d in DROPS:
        for w, curve in (("nothing", law.nothing), ("shelves", law.shelves), ("practice", law.practice), ("ours", law.ours)):
            e = curve(f, d) - h.tones_need(f, 80, d)
            print(f"{-d:4d} dB  {w:18s} {np.sqrt(np.mean(np.interp(np.linspace(erb[0], erb[-1], 200), erb, e)**2)):.2f}", e[at])
