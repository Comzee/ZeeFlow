# SPDX-License-Identifier: MIT
"""Music-like signals of several kinds, each with the long-term spectrum and the rhythm of its kind. Mono, 44.1 kHz, the same on every run.

Every third-octave band is noise or a few partials, moved by an envelope that suits the band: kicks in the bass, hats in the treble, syllables, bowed
notes. Then the band is set to the level it has in such music on average. The spectra are drawn from memory of published averages (pop and dance: the
curves of chart music; speech: the international average of Byrne et al. 1994; the others: orchestras, trios, singers), to some 3 dB.
Unlike real recordings: no melody, no reverberation, no change between verse and chorus, and bands that move by a rule.
What matters here is level against frequency and time, and that they have.
"""
import numpy as np
from scipy.signal import butter, sosfilt, sosfiltfilt

FS = 44100
THIRD = np.array([20, 25, 31.5, 40, 50, 63, 80, 100, 125, 160, 200, 250, 315, 400, 500, 630, 800, 1000, 1250, 1600, 2000, 2500, 3150, 4000, 5000, 6300, 8000, 10000, 12500, 16000])
_at = lambda pairs: np.interp(np.log(THIRD), np.log([p[0] for p in pairs]), [p[1] for p in pairs])
SPECTRA = {
    "pop":       _at([(20, -30), (31.5, -14), (40, -8), (50, -3), (63, 0), (100, -.5), (160, -3.5), (250, -5.5), (500, -8.5), (1000, -11.5), (2000, -13), (4000, -15), (8000, -18.5), (12500, -23), (16000, -29)]),
    "dance":     _at([(20, -22), (31.5, -6), (40, 0), (50, 1), (63, 0), (100, -4), (250, -9), (500, -11.5), (1000, -14), (2000, -15), (4000, -17), (8000, -19), (12500, -22), (16000, -27)]),
    "rock":      _at([(20, -40), (40, -16), (63, -4), (80, -1), (125, 0), (250, -2), (500, -4.5), (1000, -7), (2000, -8), (3150, -9), (5000, -13), (8000, -17), (12500, -24), (16000, -33)]),
    "orchestra": _at([(20, -40), (31.5, -24), (63, -12), (100, -7), (160, -4), (250, -1), (315, 0), (500, -.5), (1000, -4), (2000, -9), (4000, -15), (8000, -24), (12500, -33), (16000, -42)]),
    "jazz":      _at([(20, -45), (40, -16), (63, -6), (80, -3), (100, 0), (160, -1), (250, -3), (500, -5), (1000, -9), (2000, -13), (4000, -16), (8000, -19), (12500, -24), (16000, -31)]),
    "singer":    _at([(20, -55), (50, -32), (63, -20), (80, -10), (100, -4), (125, -1), (200, 0), (315, -2), (500, -3), (1000, -8), (2000, -12), (4000, -16), (8000, -22), (12500, -29), (16000, -38)]),
    "speech":    _at([(20, -50), (50, -35), (63, -23.5), (80, -18.6), (100, -7.7), (125, -4.4), (160, -5.3), (200, -1.9), (250, -1.8), (315, -3.1), (400, 0), (500, 0), (630, -1.6), (800, -5.3), (1000, -8.4), (1600, -10), (2000, -13.4), (3150, -15.3), (5000, -17.6), (8000, -18.4), (12500, -21), (16000, -22)]),
    "organ":     _at([(20, -12), (25, -7), (31.5, -4), (40, -3), (63, -2), (125, 0), (250, 0), (500, -3), (1000, -8), (2000, -14), (4000, -22), (8000, -33), (16000, -50)]),
}
RHYTHM = {"pop": (118, .16, .45), "dance": (126, .20, .2), "rock": (140, .14, .6), "orchestra": (0, 0, 1), "jazz": (150, .25, .5), "singer": (90, .35, .5), "speech": (-4, 0, 0), "organ": (0, 0, 1)}


def _lp(rng, n, hz):
    x = sosfiltfilt(butter(2, hz, fs=FS / 64, output="sos"), rng.normal(size=n // 64 + 400))[200:200 + n // 64 + 2]
    return np.interp(np.arange(n) / 64, np.arange(len(x)), x / x.std())


def _envelope(kind, hz, n, rng):
    bpm, decay, held = RHYTHM[kind]
    t = np.arange(n) / FS
    slow = 10**(_lp(rng, n, .7) * (4 if held == 1 else 2) / 20)
    if bpm < 0:                                        # syllables, with pauses
        return 10**(np.clip(_lp(rng, n, -bpm) * 9 + _lp(rng, n, .5) * 4, -45, 14) / 20)
    if bpm == 0:                                       # bowed and blown
        return slow * 10**(_lp(rng, n, 2.5) * 3 / 20)
    beat = 60 / bpm
    if hz < 120:                                       # kick on the beat or a plucked bass, a longer note under it
        when, tail = np.arange(0, n / FS, beat) if kind != "jazz" else np.cumsum(rng.choice([.5, 1, 1], 200)) * beat, decay
    elif hz < 5000:                                    # the back beat and chords on eighths
        when, tail = np.cumsum(rng.choice([.5, .5, 1, 1.5], 400)) * beat, decay * (1.6 if hz < 1000 else 1)
    else:                                              # hats
        when, tail = np.arange(0, n / FS, beat / 4), .035 if kind != "jazz" else .15
    hit = np.zeros(n)
    for w in when:
        i = int(w * FS)
        if i < n:
            m = min(n - i, int(6 * tail * FS))
            hit[i:i + m] += rng.uniform(.5, 1) * np.exp(-t[:m] / tail) * np.minimum(1, t[:m] / .002)
    return (hit + held * .35) * slow


def make(kind, seed, seconds=6., bend_db=0.):
    """`bend_db`: moves the spectrum away from the average of its kind by a smooth random curve of this size (rms)."""
    rng = np.random.default_rng([sorted(SPECTRA).index(kind), seed])
    n = int(seconds * FS)
    out, bend = np.zeros(n), np.interp(np.arange(len(THIRD)), np.arange(0, 36, 5), rng.normal(size=8)) * bend_db
    t = np.arange(n) / FS
    for hz, level in zip(THIRD, SPECTRA[kind] + bend):
        band = butter(3, [hz / 2**(1 / 6), min(hz * 2**(1 / 6), FS * .49)], "band", fs=FS, output="sos")
        x = sosfilt(band, rng.normal(size=n))
        x /= x.std()
        if hz < 5000 and kind != "speech":             # partials: notes in tune
            for _ in range(2):
                x = x * .6 + 1.2 * np.sin(2 * np.pi * hz * 2**(rng.integers(-2, 2) / 12) * t + rng.uniform(0, 6.3))
        x *= _envelope(kind, hz, n, rng)
        out += x / np.sqrt(np.mean(x**2)) * 10**(level / 20)
    return out / np.abs(out).max()
