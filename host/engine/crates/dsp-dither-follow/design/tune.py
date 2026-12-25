# SPDX-License-Identifier: MIT
"""Why these constants: each against its neighbours, in the plain version.   python3 tune.py [RATE...]   (two minutes per rate on two processors)

Judged by the Bark model only, once in frames of 21 ms and once in frames of 5 ms, and once as somebody hears it who hears higher than the median
(`strict`). The gammatone model of hearing.py is not used here. A row: dB against the constants chosen, averaged over the kinds of music and the three
views, then the most that any single one loses and gains; at the 99th percentile of time.
"""
import multiprocessing
import sys

import numpy as np

import follow
import hearing
import signals

KINDS = ('pop, limited', 'piano', 'speech', 'castanets', 'orchestra, stops', 'strings', 'brushes, soft')
VIEWS = (dict(), dict(n=256, hop=64), dict(strict=True))
SEED, SECONDS = 1, 3
CHOSEN = {}
OTHERS = {
    'hides 4 dB more': dict(offset=6.), 'hides 6 dB less': dict(offset=16.),
    'tones as noise': dict(tone=0.), 'tones 5 dB less': dict(tone=5.), 'tones 15 dB less': dict(tone=15.),
    'tone or noise: 1 width': dict(around=1.), 'tone or noise: 4': dict(around=4.),
    'spreads 12 / 27 dB': dict(up=12., down=27.), 'spreads 30 / 50 dB': dict(up=30., down=50.),
    'least sum': dict(theta=0.), 'least worst band': dict(theta=1.),
    'order 12': dict(order=12), 'order 24': dict(order=24),
    'looks every 64': dict(hop=64), 'looks every 256': dict(hop=256),
    'one look, 1024': dict(sizes=(1024,)), 'looks 2048, 256': dict(sizes=(2048, 256)), 'looks 1024, 512': dict(sizes=(1024, 512)),
    'ahead 3 ms': dict(ahead=3), 'ahead 6 ms': dict(ahead=6), 'ahead 12 ms': dict(ahead=12),
    'now and 6 ms on': dict(ahead=(0, 6)), 'now and 12 ms on': dict(ahead=(0, 6, 12)),
    'let go 2 dB/ms': dict(release=2.),
    'does not follow': dict(rest=True),
}


def one(job):
    kind, fs = job
    x = signals.make(kind, SEED, fs, SECONDS)[0]
    x = np.clip(x[:len(x) // (256 * follow.multiple(fs)) * (256 * follow.multiple(fs))], -1, 1)
    white = [np.random.default_rng([SEED, q]).normal(size=len(x)) * 2. ** -16 for q in range(2)]
    known, tables, rows = [[] for _ in VIEWS], {}, []
    for change in (CHOSEN, *OTHERS.values()):
        change = dict(change)
        ahead, release, rest = np.array(change.pop('ahead', 0)) * fs // 1000, change.pop('release', 0.), change.pop('rest', False)
        key = str(change)
        if key not in tables:
            tables[key] = follow.Tables(fs, **change)
        t = tables[key]
        taps = np.tile(t.rest, (len(x) // t.hop, 1)) if rest else follow.coefficients(x, fs, t, ahead, release)[1]
        noise = [follow.shaped(taps, t.hop, w) for w in white]
        row = []
        for view, k in zip(VIEWS, known):
            v = [hearing.bark(x, e, fs, known=k, **view) for e in noise]
            r = hearing.verdict(hearing.db(np.mean([10 ** (q[0] / 10) for q in v], 0)), v[0][1])
            row.append((r['worst'], r['sum'], r['sum_mean']))
        rows.append(row)
    return np.array(rows)


if __name__ == '__main__':
    with multiprocessing.Pool(2) as pool:
        for fs in map(int, sys.argv[1:] or ('44100', '176400')):
            r = np.array(pool.map(one, [(k, fs) for k in KINDS], 1))  # kind, choice, view, figure
            d = r - r[:, :1]
            print('%d Hz. Chosen: worst band %.1f, sum over bands %.1f, mean over time of the sum %.1f dB' % (fs, *r[:, 0].mean((0, 1))))
            print('%-23s worst band: mean, most lost, most gained    sum over bands               mean over time' % '')
            for i, name in enumerate(OTHERS, 1):
                q = d[:, i].reshape(-1, 3)
                print('%-23s' % name + '          '.join('%+5.1f %+5.1f %+5.1f' % (q[:, j].mean(), q[:, j].max(), q[:, j].min()) for j in range(3)))
            print(flush=True)
