# SPDX-License-Identifier: MIT
"""Is noise ever put where it is bare? A plain view, without a model of masking.   python3 bare.py SHAPE SEED [RATE...]   (the built example `shape`; half a minute per rate)

Noise that follows the music rises by 20 dB and more in places. This asks band by band, from 100 Hz to 14 kHz, every hop: how far is the noise over the
bare threshold of hearing, and how far is the music in the SAME band above the noise? Nothing hides across bands or in time here. The strictest rule
in use says that a pure tone hides noise in its own band 25 dB below it (noise hides noise 5 dB below it). `bare` is the lesser of "noise over
threshold" and "25 dB less music over noise": above 0 dB the noise could be heard by this rule. It is far too strict beside a loud note, whose
neighbours hide too; so compare the shapers, not with 0. Highest band; 99 % of the time and the worst moment. 16 bits, a sine at 0 dBFS = 105 dB SPL.
"""
import multiprocessing
import subprocess
import sys
import tempfile

import numpy as np

import follow
import signals
from hearing import cam, db, erb, hz_of_cam, threshold

FIXED = {1: ('triangular', 'shelf-1', 'slope-4'), 2: ('triangular', 'peak-1', 'slope-4'), 4: ('triangular', 'shelf-9', 'deep-9')}
LOOK = 1024
UP, DOWN = 20., 40.  # dB for each filter width


def one(job):
    shape, seed, fs, kind = job
    m = follow.multiple(fs)
    hop, n = 128 * m, LOOK * m
    x = np.clip(signals.make(kind, seed, fs, 3)[0], -1, 1)
    centres = hz_of_cam(np.arange(cam(100), cam(14000), .5))
    f = np.fft.rfftfreq(n, 1 / fs)
    inside = np.array([np.clip((erb(c) / 2 + fs / n / 2 - abs(f - c)) / (fs / n), 0, 1) for c in centres])  # one filter width of the ear
    w = np.hanning(n + 1)[:n]
    with tempfile.TemporaryDirectory() as d:
        x.tofile(d + '/x')
        np.zeros(4 * fs).tofile(d + '/0')
        subprocess.run([shape, d + '/x', d + '/h', '--taps', '--rate', str(fs)], check=True)
        subprocess.run([shape, d + '/0', d + '/n', '--mode', ','.join(FIXED[m]), '--rate', str(fs)], check=True)
        taps = np.fromfile(d + '/h').reshape(-1, follow.ORDER)
        still = np.fromfile(d + '/n', np.float32).reshape(len(FIXED[m]), -1).astype(float) * 2. ** -15
    # A sine of 1 is 1. The music in a look around the moment at which the taps are read.
    y = np.concatenate([np.zeros(n // 2), x, np.zeros(n)])
    at = (np.arange(len(taps)) + 1) * hop
    power = lambda frames: np.abs(np.fft.rfft(frames * w)) ** 2 * 4 / (n * np.sum(w ** 2)) @ inside.T
    music = db(power(np.lib.stride_tricks.sliding_window_view(y, n)[at]))
    wave = np.exp(-2j * np.pi * np.outer(np.arange(follow.ORDER + 1), f) / fs)
    of = lambda h: db(np.abs(np.hstack([np.ones((len(h), 1)), h]) @ wave) ** 2 @ inside.T * 2. ** -30 / 4 * 4 / n)
    rest = np.ravel(follow.Tables(fs).rest)[-follow.ORDER:]
    noises = [db(power(s[:len(s) // n * n].reshape(-1, n)).mean(0))[None] for s in still] + [of(rest[None]), of(taps)]
    # The same music with its neighbours' help, at slopes steeper than any published ones for sounds over 25 dB SPL
    helped = follow.Tables(fs)
    helped.up, helped.down = 10 ** (-UP * .5 / 10), 10 ** (-DOWN * .5 / 10)
    helped = db(helped.spread(10 ** (music / 10)))
    row, places = [], []
    for by in (music, helped):
        for e in noises:
            each = np.minimum(e + 105 - threshold(centres), 25 - (by - e))
            bare = each.max(1)
            row += [np.percentile(bare, 99), bare.max()]
            if e is noises[-1]:
                t, b = np.unravel_index(each.argmax(), each.shape)
                places.append('%.0f Hz at %.2f s: noise %.0f, music in the band %.0f, music from beside it %.0f, threshold %.0f dB SPL' % (
                    centres[b], t * hop / fs, e[t, b] + 105, music[t, b] + 105, helped[t, b] + 105, threshold(centres[b])))
    middle = (centres > 1000) & (centres < 4000)
    rise = (noises[-1] - noises[-2])[:, middle]
    over = (music - noises[-1])[:, middle]
    i = np.unravel_index(rise.argmax(), rise.shape)
    return row, rise.max(), over[i], places


if __name__ == '__main__':
    with multiprocessing.Pool(2) as pool:
        for fs in map(int, sys.argv[3:] or ('44100', '96000')):
            names = (*FIXED[follow.multiple(fs)], 'hearing-16', 'music-16')
            rows = pool.map(one, [(sys.argv[1], int(sys.argv[2]), fs, k) for k in signals.KINDS], 1)
            for half, title in enumerate(('hidden by the same band only', 'hidden by the neighbours too, 20 / 40 dB less for each width up / down')):
                print('%d Hz, %s: 99 %% / worst moment, dB' % (fs, title))
                print(' ' * 18 + ''.join('%15s' % n for n in names) + '    where music-16 comes nearest')
                for kind, (row, rise, over, places) in zip(signals.KINDS, rows):
                    row = row[half * 2 * len(names):][:2 * len(names)]
                    print('%-18s' % kind + ''.join('%8.1f/%6.1f' % tuple(row[i:i + 2]) for i in range(0, len(row), 2)) + '    ' + places[half])
                print(flush=True)
            print('most rise over hearing-16 at 1 to 4 kHz, and the music over the noise there: ' + ', '.join('%s %.0f, %.0f dB' % (k, r[1], r[2]) for k, r in zip(signals.KINDS, rows)))
            print(flush=True)
