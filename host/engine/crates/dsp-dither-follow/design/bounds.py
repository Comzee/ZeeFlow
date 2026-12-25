# SPDX-License-Identifier: MIT
"""How good can it get, and how near is it?   python3 bounds.py [RATE...]   (half a minute; the plain version of the shaper, no noise is made)

1. For each kind of music: the mean over the bands of noise over mask, which the filter makes least, against the least that ANY filter can reach.
   No filter gets under this: the gain in dB of a filter that begins with 1 averages to 0 or more over linear frequency (Gerzon and Craven 1989), so
   the least of a weighted noise W N with a price p on noise as such is at N = c / (W + p), c the geometric mean of W + p (Ohno et al. 2016).
2. In silence: noise in all against depth, for the choice of `LIFT`.
"""
import sys

import numpy as np

import follow
import signals
from hearing import cam, db, erb, hz_of_cam, threshold

GRID = 4096


def target(t, mask, f):
    """The weight on the noise at each frequency."""
    passes = (1 + ((f - t.centres[:, None]) / (1.019 * erb(t.centres)[:, None])) ** 2) ** -4. * (erb(t.centres) / 1000)[:, None] ** .5
    return (1 / mask) @ passes


def least(W, most):
    """The least mean of W N over all N whose geometric mean is 1 and whose mean is at most `most`."""
    lo, hi = np.full((len(W), 1), 1e-12) * W.max(1, keepdims=True), 1e6 * W.max(1, keepdims=True)
    N = None
    for _ in range(50):
        p = np.sqrt(lo * hi)
        N = np.exp(np.log(W + p).mean(1, keepdims=True)) / (W + p)
        much = N.mean(1, keepdims=True) > most
        lo, hi = np.where(much, p, lo), np.where(much, hi, p)
    return (W * N).mean(1)


def curves(taps, f, fs):
    return np.abs(taps @ np.exp(-2j * np.pi * np.outer(np.arange(taps.shape[1]), f) / fs)) ** 2


def music(fs):
    t = follow.Tables(fs)
    f = (np.arange(GRID // 4) + .5) / (GRID // 4) * fs / 2
    print('%d Hz: noise over mask, mean over the bands, dB above the least any filter can do at that moment' % fs)
    print('%-20s least for its noise in all: mean, 99 %%     the same without a limit on the noise in all     staying on the curve for silence' % '')
    for kind in signals.KINDS:
        x = np.clip(signals.make(kind, 1, fs, 3)[0], -1, 1)
        hidden = t.hidden(x)[::4]
        W = target(t, hidden + t.quiet, f)
        got = (W * curves(t.solve(hidden), f, fs)).mean(1)
        rest = (W * curves(t.rest[None], f, fs)).mean(1)
        best, free = least(W, t.most), np.exp(np.log(W).mean(1))
        a, b, c = db(got / best), db(got / free), db(rest / best)
        print('%-20s %18.2f %8.2f %27.1f %8.1f %28.1f %8.1f' % (kind, a.mean(), np.percentile(a, 99), b.mean(), np.percentile(b, 99), c.mean(), np.percentile(c, 99)), flush=True)


def silence(fs):
    f = (np.arange(GRID) + .5) / GRID * fs / 2
    c = hz_of_cam(np.arange(1, cam(20000), .25))
    print('%d Hz, silence, 16 bits, 0 dBFS = 105 dB SPL: noise through each filter of the ear over the threshold of hearing' % fs)
    print('noise in all, dB     worst band     sum over bands     sum |h|')
    passes = (1 + ((f - c[:, None]) / (1.019 * erb(c)[:, None])) ** 2) ** -4.
    from hearing import lost, floor
    for lift in (0, 4, 6, 8, 9, 10, 12, 15, 18):
        t = follow.Tables(fs, lift=lift + 1e-9)
        N = curves(t.rest[None], f, fs)[0] * lost(f, False) * 2 / GRID * 2. ** -30 / 4
        e = db((passes * N).sum(1)) + 105 - floor(c, False)
        print('%6d %21.1f %15.1f %14.1f%s' % (lift, e.max(), db(np.sum(10 ** (e / 10)) * .25), np.abs(t.rest).sum(), '   <- chosen' * (lift == follow.LIFT[t.m])))


if __name__ == '__main__':
    for fs in map(int, sys.argv[1:] or ('44100', '96000', '192000')):
        music(fs)
        silence(fs)
        print()
