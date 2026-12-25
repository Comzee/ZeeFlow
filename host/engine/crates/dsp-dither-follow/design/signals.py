# SPDX-License-Identifier: MIT
"""Music-like signals at any rate, for the noise shapers that follow the music.   python3 signals.py   prints their levels.

There are no recordings here. How these differ from real ones: every note is computed, so the pauses are emptier than a room's (a floor of
-85 dBFS is added where a microphone would have one), the partials are steadier, and there is no reverberation but a simple decaying noise tail.
Emptier pauses and purer tones hide less noise, so the signals are harder than recordings, not easier. Same output for the same seed.

    make(kind, seed, fs, seconds) -> array (2, n), full scale +-1
"""
import os
import sys

import numpy as np
from scipy.signal import butter, fftconvolve, lfilter, resample_poly, sosfilt


def noise(rng, n, fs, low, high):
    """Noise in a band, made by its spectrum, rms 1."""
    lines = np.arange(int(low * n / fs), min(int(high * n / fs), n // 2))
    X = np.zeros(n // 2 + 1, complex)
    X[lines] = np.exp(2j * np.pi * rng.random(len(lines))) * np.sqrt(-np.log(np.maximum(rng.random(len(lines)), 1e-12)))
    x = np.fft.irfft(X, n)
    return x / max(np.sqrt(np.mean(x ** 2)), 1e-30)


def room(x, rng, fs, seconds, wet):
    """A tail of decaying noise, darker as it goes, different in the two channels."""
    n = int(seconds * 1.2 * fs)
    t = np.arange(n) / fs
    out = []
    for c in range(2):
        h = sum(noise(rng, n, fs, a, b) * 10 ** (-3 * t / (seconds * k)) for a, b, k in ((60, 1500, 1), (1500, 5000, .7), (5000, 14000, .35)))
        h /= np.sqrt(np.sum(h ** 2))
        out.append(x[c] + wet * fftconvolve(x[c], h)[:x.shape[1]])
    return np.array(out)


def partials(freqs, amps, decays, t, rng, fs, attack=.002):
    y = np.zeros(len(t))
    for f, a, d in zip(freqs, amps, decays):
        if f < min(fs / 2 * .95, 40000):
            y += a * np.sin(2 * np.pi * f * t + rng.uniform(0, 6.28)) * np.exp(-t / d)
    return y * np.minimum(1, t / attack)


def place(mix, y, at, pan, fs):
    i = int(at * fs)
    m = min(len(y), mix.shape[1] - i)
    if m > 0:
        for c, g in ((0, np.cos((pan + 1) * np.pi / 4)), (1, np.sin((pan + 1) * np.pi / 4))):
            mix[c, i:i + m] += g * y[:m]


def level(x, dbfs):
    """Sets the peak."""
    return x / np.max(np.abs(x)) * 10 ** (dbfs / 20)


SCALE = [0, 2, 3, 5, 7, 8, 10, 12, 14, 15, 17, 19]


def piano(rng, fs, s, peak=-12):
    x = np.zeros((2, int(s * fs)))
    at = .15
    while at < s - .3:
        f = 110 * 2 ** (rng.choice(SCALE) / 12) * rng.choice([1, 2, 4])
        t = np.arange(int(min(3., s - at) * fs)) / fs
        h = np.arange(1, 31)
        y = partials(f * h * np.sqrt(1 + 3e-4 * h ** 2), h ** -1.4 * rng.uniform(.4, 1, 30), 1.6 / (1 + .25 * h) + .03, t, rng, fs, .003)
        place(x, y * rng.uniform(.15, 1), at, rng.uniform(-.4, .4), fs)
        at += rng.choice([.2, .4, .8, 1.6])
    return level(room(x, rng, fs, 1.2, .25), peak)


def guitar(rng, fs, s, peak=-18):
    x = np.zeros((2, int(s * fs)))
    for k, at in enumerate(np.arange(.1, s - .2, .22)):
        f = 82.4 * 2 ** (rng.choice(SCALE) / 12) * rng.choice([1, 2])
        t = np.arange(int(min(1.8, s - at) * fs)) / fs
        h, pluck = np.arange(1, 61), rng.uniform(.1, .3)
        y = partials(f * h, np.abs(np.sin(np.pi * h * pluck)) / h ** 1.1, .9 / (1 + .12 * h) + .015, t, rng, fs, .0007)
        place(x, y * rng.uniform(.3, 1), at, .2, fs)
    return level(room(x, rng, fs, .5, .15), peak)


def strings(rng, fs, s, peak=-10):
    n = int(s * fs)
    x, t = np.zeros((2, n)), np.arange(n) / fs
    swell = .3 + .7 * np.sin(np.pi * t / s) ** 2
    for v, base in enumerate((65.4, 130.8, 196., 293.7)):
        steps = np.repeat(rng.choice(SCALE[:8], int(s / .8) + 1), int(.8 * fs))[:n]
        bend = lfilter([1 - np.exp(-1 / (.03 * fs))], [1, -np.exp(-1 / (.03 * fs))], steps - steps[0]) + steps[0]
        f = base * 2 ** ((bend + .25 * np.sin(2 * np.pi * rng.uniform(5, 6.5) * t)) / 12)
        ph = 2 * np.pi * np.cumsum(f) / fs
        y = sum(np.sin(h * ph + rng.uniform(0, 6.28)) / h ** 1.2 * (h * f < min(.45 * fs, 24000)) for h in range(1, 41))
        y += .03 * noise(rng, n, fs, 1500, 12000)
        place(x, y * swell, 0, -.6 + .4 * v, fs)
    return level(room(x, rng, fs, 1.5, .3), peak)


def speech(rng, fs, s, peak=-9):
    n = int(s * fs)
    x, t = np.zeros(n), np.arange(n) / fs
    at = .2
    vowels = ((700, 1200, 2600), (300, 2300, 3000), (400, 800, 2500), (500, 1800, 2500), (350, 700, 2400))
    while at < s - .4:
        if rng.random() < .22:
            at += rng.uniform(.25, .7)  # a pause for breath
            continue
        long = rng.uniform(.08, .22)
        m = int(long * fs)
        i = int(at * fs)
        w = np.sin(np.pi * np.arange(m) / m) ** .6
        if rng.random() < .3:  # s, sh, f
            low = rng.choice([2500, 4500, 6000])
            y = .12 * noise(rng, m, fs, low, low + 5000) * w
        else:
            f0 = rng.uniform(95, 140) * (1 - .15 * np.arange(m) / m)
            ph = np.cumsum(f0) / fs
            y = np.zeros(m)
            v = vowels[rng.integers(5)]
            for h in range(1, 70):
                f = h * f0.mean()
                a = sum(g / (1 + ((f - c) / b) ** 2) for c, b, g in zip(v, (60, 90, 140), (1, .5, .25))) + .002
                y += a * np.sin(2 * np.pi * h * ph) / h ** .4
            y = y * w + .004 * noise(rng, m, fs, 1000, 8000) * w
        x[i:i + m] += y[:n - i]
        at += long * rng.uniform(.8, 1.2)
    x = np.array([x, x])
    return level(room(x, rng, fs, .3, .08), peak)


def flute(rng, fs, s, peak=-14):
    n = int(s * fs)
    x, at = np.zeros((2, n)), .1
    while at < s - .3:
        long = rng.choice([.25, .5, 1.])
        m = min(int(long * fs), n - int(at * fs))
        t = np.arange(m) / fs
        f = 523 * 2 ** (rng.choice(SCALE) / 12)
        ph = 2 * np.pi * np.cumsum(f * (1 + .004 * np.sin(2 * np.pi * 5 * t))) / fs
        y = sum(a * np.sin(h * ph) for h, a in ((1, 1), (2, .25), (3, .1), (4, .02), (5, .006))) + .004 * noise(rng, m, fs, 800, 9000)
        place(x, y * np.minimum(1, np.minimum(t / .04, (t[-1] - t) / .05)), at, 0, fs)
        at += long + rng.choice([0, 0, .3])
    return level(room(x, rng, fs, 1., .12), peak)


def clicks(rng, fs, s, peak=-3):
    x, at = np.zeros((2, int(s * fs))), .1
    while at < s - .1:
        t = np.arange(int(.12 * fs)) / fs
        y = partials([1150, 2300, 3700, 5200, 8100, 12500], [.7, 1, .8, .5, .3, .2], [.012, .009, .006, .004, .003, .002], t, rng, fs, .0002)
        place(x, (y + .3 * noise(rng, len(t), fs, 2000, 18000) * np.exp(-t / .0015)) * rng.uniform(.3, 1), at, rng.uniform(-.7, .7), fs)
        at += rng.choice([.11, .22, .22, .44])
    return level(room(x, rng, fs, .25, .05), peak)


def bells(rng, fs, s, peak=-16):
    x, at = np.zeros((2, int(s * fs))), .1
    while at < s - .2:
        f = 784 * 2 ** (rng.choice(SCALE) / 12) * rng.choice([1, 2])
        t = np.arange(int(min(2.5, s - at) * fs)) / fs
        place(x, partials(f * np.array([1, 2.76, 5.4, 8.93, 13.3]), [1, .5, .25, .12, .05], [1., .5, .2, .1, .05], t, rng, fs, .0004) * rng.uniform(.3, 1),
              at, rng.uniform(-.5, .5), fs)
        at += rng.choice([.15, .3, .6])
    return level(x, peak)


def tutti(rng, fs, s, peak=-1):
    """Quiet, a crescendo, a full stop with the hall's tail, and quiet again."""
    a, n = strings(rng, fs, s, 0), int(s * fs)
    t = np.arange(n) / fs / s
    drum = noise(rng, n, fs, 60, 15000) * .12
    loud = 10 ** (np.interp(t, [0, .2, .55, .6, .6001, 1], [-42, -42, -6, 0, -90, -90]) / 20)
    soft = 10 ** (np.interp(t, [0, .8, .85, 1], [-90, -90, -45, -45]) / 20)
    x = a * loud + np.array([drum, drum[::-1]]) * loud * (t > .5)
    return level(room(x, rng, fs, 1.4, .3) + a[:, ::-1] * soft, peak)


def fade(rng, fs, s, peak=-6):
    """A pad with noise in it that fades out to digital silence."""
    n = int(s * fs)
    t = np.arange(n) / fs
    x = sum(np.sin(2 * np.pi * 220 * r * h * t + rng.uniform(0, 6.28)) / h ** 1.3 for r in (1, 1.2, 1.5) for h in range(1, 31))
    x = np.array([x + .3 * noise(rng, n, fs, 200, 16000), x + .3 * noise(rng, n, fs, 200, 16000)])
    return level(x, peak) * 10 ** (np.interp(t / s, [0, .15, .9], [0, 0, -110]) / 20) * (t < .92 * s)


def brushes(rng, fs, s, peak=-20):
    n = int(s * fs)
    t = np.arange(n) / fs
    x = np.zeros((2, n))
    for c in range(2):
        x[c] = noise(rng, n, fs, 1500, 18000) * (.15 + .85 * np.abs(np.sin(2 * np.pi * 1.1 * t + .3 * c)) ** 3)
    bass = sum(np.sin(2 * np.pi * 55 * h * t) / h ** 2 for h in range(1, 9))
    return level(x * .3 + bass, peak)


def mastered(index):
    """One of the tracks of dsp-level, which this crate did not make. They exist at 44.1 kHz; other rates by resampling."""
    def run(rng, fs, s, peak=None):
        sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', 'dsp-level', 'design'))
        import music
        push, clip, low, args = (6, 0, None, {}), (8, 3, None, dict(hats=.7, drums=1.2)), (9, 2, 16000, dict(pluck=.9, hats=.8)), None
        push, clip, low, args = (push, clip, low)[index]
        x = music.master(music.track(int(rng.integers(1e6)), (118, 126, 128)[index], s, **args), push, clip, low)
        if fs != 44100:
            g = np.gcd(fs, 44100)
            x = resample_poly(x, fs // g, 44100 // g, axis=1, window=('kaiser', 12.))
        return level(x, -.5)
    return run


KINDS = {
    'pop, limited': mastered(0), 'dance, clipped': mastered(1), 'codec, no treble': mastered(2), 'piano': piano, 'guitar, soft': guitar,
    'strings': strings, 'speech': speech, 'flute': flute, 'castanets': clicks, 'bells, soft': bells, 'orchestra, stops': tutti,
    'fade to nothing': fade, 'brushes, soft': brushes,
}
MICROPHONES = {'piano', 'guitar, soft', 'strings', 'speech', 'flute', 'castanets', 'orchestra, stops', 'brushes, soft'}


def make(kind, seed, fs, seconds=8):
    rng = np.random.default_rng([seed, list(KINDS).index(kind)])
    x = KINDS[kind](rng, fs, seconds)[:, :int(seconds * fs)]
    if kind in MICROPHONES:
        x = x + 10 ** (-85 / 20) * np.array([noise(rng, x.shape[1], fs, 20, min(fs / 2, 24000)) for _ in range(2)])
    return x


if __name__ == '__main__':
    print('                      peak dBFS   rms dBFS   part of the time under -60 dBFS')
    for k in KINDS:
        x = make(k, 1, 48000)
        p = np.sqrt(np.mean(x[0][:x.shape[1] // 480 * 480].reshape(-1, 480) ** 2, 1))
        print('%-20s %8.1f %10.1f %10.0f %%' % (k, 20 * np.log10(np.abs(x).max()), 10 * np.log10(2 * np.mean(x ** 2)), 100 * np.mean(p < 1e-3)))
