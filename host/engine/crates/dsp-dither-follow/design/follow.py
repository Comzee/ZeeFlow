# SPDX-License-Identifier: MIT
"""The shaper that follows the music, in numpy: the plain version the Rust code is checked against, and the place to try ideas.

    coefficients(x, fs, ...)  one row of the error filter for each hop, from the input alone
    shaped(rows, fs, white)   the noise it makes of white noise: a filter that glides from row to row
"""
import numpy as np
from hearing import cam, db, erb, hz_of_cam, threshold

ORDER = 16
HALVINGS = 14
SPL = 105.          # a sine at 0 dBFS
STEP = .5           # bands, in widths of the ear's filter
UP, DOWN = 20., 40.  # how fast hiding falls off per band width, towards high and low notes, dB
OFFSET = 10.        # noise this far under music that is noise itself counts as hidden
TONE = 10.          # and this much further under a tone
AROUND = 2.5        # tone or noise: read off the lines so many widths to each side
LIFT = {1: 10., 2: 8., 4: 9.}  # noise in all, dB over flat, by rate class


def multiple(fs):
    return fs // 44100 if fs % 11025 == 0 else fs // 48000


def levinson(r, price):
    """Rows of correlations to rows of error filters, `price` added to the diagonal."""
    # SOURCE: common | the recursion of N. Levinson (1946) and J. Durbin (1960)
    a = np.zeros_like(r)
    a[:, 0] = 1
    e = r[:, 0] * (1 + price)
    for m in range(1, r.shape[1]):
        k = -np.sum(a[:, :m] * r[:, m:0:-1], 1) / e
        a[:, 1:m + 1] += k[:, None] * a[:, m - 1::-1][:, :m] if m > 1 else k[:, None]
        e *= 1 - k * k
    return a


def unmask(hz):
    """Two ears hear noise better that is not where the music is: this much, dB."""
    # SOURCE: public | the binaural masking level difference: 15 dB at 250 Hz, falling to 3 dB above 2 kHz (N. I. Durlach, H. S. Colburn,
    #         "Binaural phenomena", Handbook of Perception IV, 1978; I. J. Hirsh, JASA 20, 1948), as remembered
    return np.interp(np.log(np.maximum(hz, 1)), np.log([250, 500, 1000, 2000]), [15, 12, 8, 3])


class Tables:
    def __init__(s, fs, order=ORDER, spl=SPL, offset=OFFSET, theta=.5, lift=None, sizes=(1024, 256), hop=128, up=UP, down=DOWN, tone=TONE, around=AROUND):
        m = multiple(fs)
        s.fs, s.m, s.order, s.hop, s.sizes = fs, m, order, hop * m, [n * m for n in sizes]
        s.centres = hz_of_cam(np.arange(cam(80), cam(20000) - .5, STEP))
        s.edges = hz_of_cam(cam(s.centres) - .5), np.minimum(hz_of_cam(cam(s.centres) + .5), fs / 2)
        s.quiet = 10 ** ((threshold(s.centres) - spl) / 10)
        s.keep = 10 ** (-(offset + unmask(s.centres)) / 10)
        s.up, s.down = 10 ** (-up * STEP / 10), 10 ** (-down * STEP / 10)
        s.tone, s.around = 10 ** (-tone / 10), around
        # Frequencies to add up over: as dense as the bands below, evenly above, close enough that a filter of this order cannot hide between
        even = fs / 2 / (4 * order)
        nodes = [0.]
        while nodes[-1] < fs / 2:
            nodes.append(nodes[-1] + min(even, .5 * erb(nodes[-1])))
        s.nodes = np.array(nodes) * (fs / 2 / nodes[-1])
        s.width = np.gradient(s.nodes) * np.where((s.nodes == 0) | (s.nodes == fs / 2), .5, 1) / (fs / 2)
        s.width /= s.width.sum()
        # What each filter of the ear passes of a frequency, summed over the frequencies: from 1 / mask in the bands straight to the correlations.
        # SOURCE: public | gammatone, R. D. Patterson et al. 1987: fourth order, 1.019 widths
        passes = (1 + ((s.nodes - s.centres[:, None]) / (1.019 * erb(s.centres)[:, None])) ** 2) ** -4.
        s.matrix = (passes * s.width * (erb(s.centres) / 1000)[:, None] ** theta) @ np.cos(2 * np.pi * np.outer(s.nodes, np.arange(order + 1)) / fs)
        s.most = 10 ** ((LIFT[m] if lift is None else lift) / 10)
        s.rest = s.solve(np.zeros((1, len(s.centres))))[0]

    def lines(s, frames, n):
        w = np.hanning(n + 1)[:n]
        return np.abs(np.fft.rfft(frames * w)) ** 2 * (4 / (n * np.sum(w ** 2)))  # a sine of 1 gives 1

    def bands(s, P, n):
        P = np.concatenate([np.zeros((len(P), 1)), np.cumsum(P, 1)], 1)
        at = lambda hz: np.clip(hz / s.fs * n + .5, 0, n // 2 + 1)
        def upto(hz):
            i = at(hz); k = np.minimum(i.astype(int), n // 2); return P[:, k] + (P[:, k + 1] - P[:, k]) * (i - k)
        return np.maximum(upto(s.edges[1]) - upto(s.edges[0]), 0)

    def hides(s, P, n):
        """1 for noise, s.tone for a tone. By how many lines share the power: (sum P)^2 / sum P^2 is 2 for a tone in this window and half of all
        lines for noise. The step between is a square, close to even steps in dB and without a logarithm."""
        # SOURCE: own | the count of lines; that a tone hides 10 to 15 dB less than noise: R. P. Hellman, "Asymmetry of masking between noise and
        #         tone", Perception & Psychophysics 11, 1972, as remembered
        first, last = (np.floor(np.minimum(hz_of_cam(cam(s.centres) + d), s.fs / 2) / s.fs * n).astype(int) + 1 for d in (-s.around, s.around))
        many = np.array([np.sum(P[:, a:b], 1) ** 2 / np.maximum(np.sum(P[:, a:b] ** 2, 1), 1e-100) for a, b in zip(first, last)]).T
        noisy = np.clip((many - 2) / np.maximum((last - first) / 2 - 2, .5), 0, 1)
        return s.tone + (1 - s.tone) * noisy ** 2

    def spread(s, B):
        E = B.copy()
        for b in range(1, E.shape[1]):
            E[:, b] = np.maximum(E[:, b], E[:, b - 1] * s.up)
        for b in range(E.shape[1] - 2, -1, -1):
            E[:, b] = np.maximum(E[:, b], E[:, b + 1] * s.down)
        return E

    def solve(s, hidden):
        """The filter 1 + a1/z + ... with the least mean power of noise over mask among all whose noise in all is at most `most` times that of
        white noise. Convex, one answer: the normal equations of linear prediction with a price on the diagonal, found by halving."""
        mask = hidden + s.quiet
        r = (1 / mask) @ s.matrix
        r /= r[:, :1]
        lo, hi = np.full(len(r), 2. ** -30), np.full(len(r), 2. ** 10)
        for _ in range(HALVINGS):
            price = np.sqrt(lo * hi)
            much = np.sum(levinson(r, price) ** 2, 1) > s.most
            lo, hi = np.where(much, price, lo), np.where(much, hi, price)
        return levinson(r, hi)

    def hidden(s, x, ahead=0, release=0.):
        """What the music hides in each band, one row for each hop, seen from the samples before it (and `ahead` ones behind it; of several, the lowest)."""
        rows = len(x) // s.hop
        E = None
        for a in np.atleast_1d(ahead):
            for n in s.sizes:
                y = np.concatenate([np.zeros(n), x, np.zeros(a + n)])
                frames = np.lib.stride_tricks.sliding_window_view(y, n)[a::s.hop][:rows]  # row k ends before sample k * hop
                P = [s.lines(f, n) for f in np.array_split(frames, max(1, rows // 512))]
                if n == s.sizes[0]:
                    hides = np.concatenate([s.hides(p, n) for p in P])
                e = s.spread(np.concatenate([s.bands(p, n) for p in P]) * hides)
                E = e if E is None else np.minimum(E, e)
        if release:
            g = 10 ** (-release * s.hop / s.fs * 1000 / 10)
            for t in range(1, rows):
                E[t] = np.maximum(E[t], g * E[t - 1])
        return E * s.keep


def coefficients(x, fs, tables=None, ahead=0, release=0., **more):
    s = tables or Tables(fs, **more)
    return s, s.solve(s.hidden(x, ahead, release))


def shaped(rows, hop, white):
    """Row k is reached at the end of hop k: straight lines between."""
    n = min(len(rows) * hop, len(white))
    ramp = (np.arange(n) % hop + 1) / hop
    k = np.arange(n) // hop
    before = np.vstack([rows[:1], rows[:-1]])
    out = np.zeros(n)
    for j in range(rows.shape[1]):
        c = before[k, j] + (rows[k, j] - before[k, j]) * ramp
        out[j:] += c[j:] * white[:n - j]
    return out
