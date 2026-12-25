# SPDX-License-Identifier: MIT
"""Changes in music, seen in two ways: against the threshold of hearing alone, and with what the music itself hides.

A tone is the worst case; music has hundreds, and it hides much of what they do. For each auditory band all music within an ERB of it is taken out first; what is
in the band after the change was made is then new, thrown there by the change, and it is measured like a tone's in heard.py. Masking, roughly: what the band and
its neighbours hold of the music in the same half second, 15 dB less, and falling by 27 dB a band downwards and 12 dB upwards.

The music is made up (dsp-level/design/music.py: six loud mixes with drums, bass, chords) and differs from recordings: no voice, no room, no quiet passages. So two
more: an organ chord alone and a piano note alone, both at full scale, as the hard cases of real music. Each is changed at 8 moments.

    python3 in_music.py          (under a minute)
    python3 in_music.py masked   how short a mute could be if what the music hides were counted on (the same)
"""
import os, re, sys
from concurrent.futures import ProcessPoolExecutor
import numpy as np
from ear import *
from heard import way, window
sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "../../dsp-level/design"))
import music

FS = 44100
HERE = os.path.dirname(os.path.abspath(__file__))
TEXT = open(HERE + "/../src/length.rs").read()
LEVELS = np.array([[float(v) for v in row.split(",")] for row in re.findall(r"^    \[(-?[\d.]+(?:, -?[\d.]+)+)\], // \d+ ms", TEXT, re.M)])
LENGTHS = [0.006, 0.010, 0.015, 0.022, 0.032, 0.045, 0.060, 0.080, 0.090]
EDGES = [0, 50, 100, 150, 200, 300, 400, 550, 750, 1000, 1400, 2000, 2800, 4000, 5600, 8000, 11000, 16000]

def ear(differences):
    """The length that src/length.rs takes, in s."""
    needed = np.zeros(len(LENGTHS))
    for d in differences:
        d = d[:int(0.09 * FS)]
        x = np.zeros(4096); a = (4096 - len(d)) // 2; x[a:a + len(d)] = d
        p = np.abs(np.fft.rfft(x * np.hanning(4096))) ** 2 / (0.375 * 4096 ** 2 / 4)
        f = np.arange(len(p)) * FS / 4096
        e = np.array([p[(f >= lo) & (f < hi)].sum() for lo, hi in zip(EDGES, EDGES[1:])])
        needed = np.maximum(needed, (e / 10 ** (LEVELS / 10)).sum(1))
    return LENGTHS[int(np.argmax(needed <= 1)) if (needed <= 1).any() else -1]

C = from_erb_number(np.arange(1.5, 37.5, 1.0))
F = np.fft.rfftfreq(FS, 1 / FS)
FAR = [np.abs(F - c) > erb(F) + erb(c) / 2 for c in C]
N = FS // 2
W = window(N)
f = np.fft.rfftfreq(N, 1 / FS)
IN = [(f >= c - erb(c) / 2) & (f < c + erb(c) / 2) for c in C]
REF = 0.5 * 10 ** ((threshold(C) - SPL) / 10) * INTEGRATION
STEP = np.arange(len(C))[:, None] - np.arange(len(C))[None, :]             # band heard, band that hides
SPREAD = 10 ** (-(15 + np.where(STEP >= 0, 12.0 * STEP, -27.0 * STEP)) / 10)

def energy(y, b): return (2 * np.abs(np.fft.rfft(y * W)[IN[b]] / FS) ** 2).sum() * (f[1] - f[0])

def judge(parts):
    """parts: [(a second of music, its gain over time)]; the change is in the middle. dB over the threshold, and over what the music hides, of the worst band."""
    at = slice(FS // 4, FS // 4 + N)
    whole = sum(x * g for x, g in parts)[at]
    music_in = np.array([energy(whole, b) for b in range(len(C))])
    hidden = SPREAD @ music_in
    spectra = [np.fft.rfft(x) for x, _ in parts]
    new = np.array([energy(sum(np.fft.irfft(X * FAR[b], FS) * g for X, (_, g) in zip(spectra, parts))[at], b) for b in range(len(C))])
    db = lambda r: 10 * np.log10(np.max(r) + 1e-12)
    return db(new / REF), db(new / np.maximum(REF, hidden))

t = np.arange(FS) / FS - 0.5
quintic = lambda T, s=0.0: (lambda x: x ** 3 * (x * (6 * x - 15) + 10))(np.clip((t - s) / T, 0, 1))

def one(job):
    name, x, other = job
    rows = {}
    for i in np.linspace(FS, x.shape[1] - 3 * FS, 8).astype(int):
        i += 1234
        s = x[:, i - FS // 2:i + FS // 2]                                  # the change begins in the middle
        o = other[:, i // 2:i // 2 + FS]
        ahead = slice(FS // 2, FS // 2 + int(0.09 * FS))
        def put(what, way_, r, ms): rows.setdefault((what, way_), []).append((*r, ms))
        for what, to in (("20 dB down", 0.1), ("pause, mute, stop", 0.0)):
            T = ear([(1 - to) * c[ahead] for c in s])
            put(what, "new", judge([(s[0], 1 - (1 - to) * way(np.clip(t / T, 0, 1)))]), T)
            old = 1 - (1 - to) * np.clip(t / 0.02, 0, 1) if to else 1 - quintic(0.01)
            put(what, "present", judge([(s[0], old)]), 0.02 if to else 0.01)
        T = max(0.06, ear([(a - b)[ahead] for a, b in zip(s, o)]))
        w = way(np.clip(t / T, 0, 1))
        put("seek", "new", judge([(s[0], 1 - w), (o[0], w)]), T)
        put("seek", "present", judge([(s[0], 1 - quintic(0.01)), (o[0], quintic(0.01, 0.01))]), 0.02)
        put("a cut", "", judge([(s[0], (t < 0) * 1.0)]), 0.0)
        put("nothing", "", judge([(s[0], np.ones(FS))]), 0.0)
    return name, rows

def masked(job):
    """The shortest mute that stays 3 dB under what the music hides, at 8 moments, in ms; and what the player takes."""
    name, x, _ = job
    out = []
    for i in np.linspace(FS, x.shape[1] - 3 * FS, 8).astype(int):
        s = x[:, i + 1234 - FS // 2:i + 1234 + FS // 2]
        T = next((T for T in LENGTHS if judge([(s[0], 1 - way(np.clip(t / T, 0, 1)))])[1] < -3), 0.1)
        out.append((T * 1e3, 1e3 * ear([c[FS // 2:FS // 2 + int(0.09 * FS)] for c in s])))
    return name, np.array(out)

def signals():
    n = 6 * FS
    T = np.arange(n) / FS
    all_ = [(name, x[:, :n]) for name, x in music.tracks()]
    chord = sum(np.sin(2 * np.pi * hz * T + hz) / k ** 0.5 for k, hz in enumerate((65.4, 130.8, 196, 261.6, 329.6, 392, 523.3, 1046.5), 1))
    all_.append(("organ chord", np.stack([chord, chord]) / np.abs(chord).max()))
    note = sum(np.sin(2 * np.pi * 110 * k * np.sqrt(1 + 3e-4 * k * k) * T) / k ** 1.3 for k in range(1, 25)) * np.exp(-T / 2.5)
    all_.append(("piano note", np.stack([note, note]) / np.abs(note).max()))
    return all_

if __name__ == "__main__":
    s = signals()
    jobs = [(name, x, s[(k + 1) % len(s)][1]) for k, (name, x) in enumerate(s)]
    if sys.argv[1:] == ["masked"]:
        print("a mute, ms: least, middle, most that stays hidden by the music itself | that the player takes")
        with ProcessPoolExecutor(2) as pool:
            for name, r in pool.map(masked, jobs):
                r = np.sort(r, 0)
                print(f"{name:26s}{r[0, 0]:5.0f}{r[4, 0]:5.0f}{r[-1, 0]:5.0f} |{r[0, 1]:5.0f}{r[4, 1]:5.0f}{r[-1, 1]:5.0f}")
        sys.exit()
    with ProcessPoolExecutor(2) as pool: results = list(pool.map(one, jobs))
    keys = list(results[0][1])
    print("worst of 8 moments, dB: over the threshold of hearing / over what the music hides; full scale = 100 dB SPL")
    print(f"{'':26s}" + "".join(f"{(a + ', ' + b).strip(', '):>27s}" for a, b in keys))
    for name, rows in results:
        print(f"{name:26s}" + "".join(f"{max(r[0] for r in rows[k]):18.1f} /{max(r[1] for r in rows[k]):6.1f} " for k in keys))
    print("how long the new way takes, ms: least, middle, most")
    for k in keys:
        if k[1] == "new":
            T = sorted(r[2] * 1e3 for _, rows in results for r in rows[k])
            print(f"  {k[0]:20s}{T[0]:5.0f}{T[len(T) // 2]:5.0f}{T[-1]:5.0f}")
