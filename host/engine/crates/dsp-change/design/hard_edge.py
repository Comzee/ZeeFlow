# SPDX-License-Identifier: MIT
"""A play that begins, or ends, in the middle of a sound: what is heard of the cut, and what a short lead through the silence beside it takes away.

    python3 hard_edge.py          (under a minute)

The track itself stays as it is, to the last bit. In the silence next to it comes a piece the player makes: the music's own continuation, guessed from the samples
at the edge and turned down on the change's curve. Compared: nothing; the last value alone; the music mirrored; linear prediction (Burg) of several orders.
Judged at the end of a sound; the beginning is the same, backwards.
Tones are cut at 8 phases, the worst one counts. Music (dsp-level/design/music.py, an organ chord, a piano note) is cut at 24 places: by how much a band gets louder at
the edge than it was in the 0.2 s before. "true music" is the recording itself, had it gone on, turned down on the same curve.
"""
import os, sys
from concurrent.futures import ProcessPoolExecutor
import numpy as np
from ear import *
from heard import way, tone_excess
from in_music import signals

RIDGE, MOST = 1e-7, float(os.environ.get('MOST', 1.2))
FS = 44100
TAIL = int(0.08 * FS)
DOWN = 1 - way((np.arange(TAIL) + 1) / (TAIL + 1))

def burg(x, order):
    """Coefficients a of x[n] = sum a[k] x[n-1-k]."""
    fwd, back, a = x[1:].copy(), x[:-1].copy(), np.zeros(0)
    for _ in range(order):
        den = fwd @ fwd + back @ back
        if den <= 1e-20 * len(fwd): break
        k = 2 * (fwd @ back) / den
        a = np.r_[a - k * a[::-1], k]
        fwd, back = (fwd - k * back)[1:], (back - k * fwd)[:-1]
    return a

def both_ways(x, order):
    """The same, least squares over all samples forwards and backwards at once: exact for tones, but nothing keeps it from growing."""
    v = np.lib.stride_tricks.sliding_window_view(x, order + 1)
    A = np.r_[v[:, order - 1::-1] if order else v[:, :0], v[:, 1:]]
    b = np.r_[v[:, order], v[:, 0]]
    R = A.T @ A
    R[np.diag_indices(order)] += RIDGE * np.trace(R) / order + 1e-30
    return np.linalg.solve(R, A.T @ b)

def go_on(x, a, n):
    y = np.r_[x[-len(a):], np.zeros(n)] if len(a) else np.zeros(n)
    for i in range(len(a), len(y)): y[i] = a @ y[i - len(a):i][::-1]
    return y[-n:]

def lead(x, how):
    """TAIL samples behind x."""
    kind, *p = how
    if kind == "nothing": return np.zeros(TAIL)
    if kind == "value": return x[-1] * DOWN
    if kind == "mirror": return (2 * x[-1] - x[-2:-TAIL - 2:-1]) * DOWN
    if kind == "burg":
        order, length = p
        y = go_on(x[-length:], burg(x[-length:], order), TAIL)
        return y * DOWN
    if kind == "both":
        order, length = p
        a, near = both_ways(x[-length:], order), int(0.04 * FS)
        highest, level = np.abs(x[-length:]).max(), np.sqrt(np.mean(x[-near:] ** 2))
        # One that gets louder than the music was is damped, more and more: it leads away from a sound that dies down, seen backwards, so from an attack.
        for damp in (1.0, 0.9995, 0.998, 0.99, 0.95):
            y = go_on(x[-length:], a * damp ** np.arange(1, order + 1), TAIL)
            if np.sqrt(np.mean(y[:near] ** 2)) <= MOST * level and np.abs(y * DOWN).max() <= highest: return y * DOWN
        return x[-1] * DOWN

HOWS = [("nothing",), ("value",), ("mirror",), ("burg", 32, 1024), ("burg", 128, 4096), ("both", 32, 1024), ("both", 64, 2048), ("both", 128, 4096)]
TONES = [30, 40, 60, 100, 200, 400, 1000, 2000, 4000, 8000, 16000]

def tone(f0):
    out = []
    for how in HOWS:
        worst = (-300, 0)
        for p in np.arange(8) / 8 * np.pi:
            x = np.round(0.99 * np.sin(2 * np.pi * f0 * (np.arange(FS // 2)) / FS + p) * 2 ** 23) / 2 ** 23
            y = np.r_[x, lead(x, how), np.zeros(FS // 2)]
            y[:FS // 20] *= np.sin(np.linspace(0, np.pi / 2, FS // 20)) ** 2
            worst = max(worst, tone_excess(y[FS // 4:], FS, f0))
        out.append(worst[0])
    return out

M = 2048
HANN = np.hanning(M)
FREQ = np.fft.rfftfreq(M, 1 / FS)
CB = from_erb_number(np.arange(3, 38, 0.5))
BANDS = np.array([(FREQ >= c - max(erb(c), 45) / 2) & (FREQ < c + max(erb(c), 45) / 2) for c in CB], float)
QUIET = 0.5 * 10 ** ((threshold(CB) - SPL) / 10) * INTEGRATION

def loud(y, starts):
    return np.max([BANDS @ (2 * np.abs(np.fft.rfft(y[s:s + M] * HANN) / FS) ** 2) * FREQ[1] for s in starts], 0)

def piece(job):
    """How far a band gets louder at the edge than it was in the 0.2 s before it, or than the threshold where that is higher: dB of the worst band."""
    name, x = job
    rows, grew = [], 0
    for i in np.linspace(FS, len(x) - FS, 24).astype(int):
        part, own = x[i - FS // 2:i], []
        n = len(part)
        before = loud(part, range(n - 9000, n - M + 1, 100))
        for tail in [lead(part, how) for how in HOWS] + [x[i:i + TAIL] * DOWN]:
            y = np.r_[part, tail, np.zeros(M)]
            own.append(10 * np.log10(np.max(loud(y, range(n - M + 50, n + TAIL, 50)) / np.maximum(before, QUIET))))
        rows.append(own)
    return name, np.array(rows)

if __name__ == "__main__":
    names = ["-".join(map(str, h)) for h in HOWS]
    with ProcessPoolExecutor(2) as pool:
        r = np.array(list(pool.map(tone, TONES)))
        print("tones: dB over the threshold, worst phase\n" + " " * 14 + "".join(f"{t:7d}" for t in TONES) + "   worst")
        for n, row in zip(names, r.T): print(f"{n:14}" + "".join(f"{v:7.1f}" for v in row) + f"{row.max():8.1f}")
        print("music: dB by which a band gets louder at the edge than it was, or than the threshold: middle and worst of 24 cuts")
        res = list(pool.map(piece, [(n, x[0]) for n, x in signals()]))
        for k, n in enumerate(names + ["true music"]): print(f"{n:14}" + "".join(f"{np.median(r[:, k]):7.1f}{r[:, k].max():6.1f}" for _, r in res) + f"{max(r[:, k].max() for _, r in res):8.1f}")
