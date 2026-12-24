# SPDX-License-Identifier: MIT
"""Synthetic test music and the converters, masters and codecs it is sent through.

Nothing here is a recording: no music was available to this project. The sources are made at 176.4 kHz so that
there is real content above 22.05 kHz to fold. Every random choice comes from a seed; a run repeats exactly.
"""
import os

import numpy as np
from scipy import signal
from scipy.fft import irfft, next_fast_len, rfft

HI = 176400          # rate at which the sources are made
SECONDS = 40.0


def _env(n, fs, attack, decay):
    t = np.arange(n) / fs
    return np.minimum(1.0, t / max(attack, 1 / fs)) * np.exp(-t / decay)


def _shaped_noise(rng, n, fs, points):
    """Noise whose spectrum follows (Hz, dB) points, straight lines over log f."""
    m = next_fast_len(n, real=True)
    spec = rfft(rng.standard_normal(m))
    f = np.fft.rfftfreq(m, 1 / fs)
    p = np.array(points, float)
    db = np.interp(np.log10(np.maximum(f, 1.0)), np.log10(p[:, 0]), p[:, 1])
    y = irfft(spec * 10 ** (db / 20), m)[:n]
    return y / np.std(y)


def _add(x, y, at, gain):
    at = int(at)
    m = min(len(y), len(x) - at)
    if m > 0:
        x[at:at + m] += gain * y[:m]


def _note(rng, f0, fs, dur, roll, decay, attack, bright=20000.0):
    n = int(dur * fs)
    t = np.arange(n) / fs
    y = np.zeros(n)
    k = 1
    while k * f0 < 40000 and k <= 80:
        f = k * f0 * np.sqrt(1 + 1e-4 * k * k)
        a = k ** -roll * 10 ** (-(f / bright) ** 2 / 2)
        if a > 1e-6:
            y += a * np.sin(2 * np.pi * f * t + rng.uniform(0, 6.283)) * np.exp(-t / (decay / (1 + 0.15 * k)))
        k += 1
    return y * np.minimum(1.0, t / attack)


def _hat(rng, fs, decay, slope_db):
    n = int(decay * 8 * fs)
    y = _shaped_noise(rng, n, fs, [(1, -80), (3000, -40), (7000, 0), (14000, 0), (22000, -slope_db), (44000, -3 * slope_db), (88000, -5 * slope_db)])
    return y * _env(n, fs, 2e-4, decay)


def _snare(rng, fs):
    n = int(0.35 * fs)
    y = _shaped_noise(rng, n, fs, [(1, -60), (150, -6), (2000, 0), (8000, -8), (20000, -26), (44000, -50), (88000, -70)])
    t = np.arange(n) / fs
    return y * _env(n, fs, 3e-4, 0.05) + 1.5 * np.sin(2 * np.pi * 185 * t) * np.exp(-t / 0.06)


def _kick(rng, fs):
    n = int(0.4 * fs)
    t = np.arange(n) / fs
    ph = 2 * np.pi * (48 * t + 90 * 0.03 * (1 - np.exp(-t / 0.03)))
    click = _shaped_noise(rng, n, fs, [(1, -60), (1000, 0), (6000, -10), (20000, -40), (88000, -80)])
    return np.sin(ph) * np.exp(-t / 0.12) + 0.15 * click * _env(n, fs, 1e-4, 0.004)


def source(kind, seed, seconds=SECONDS):
    """One mono source at 176.4 kHz, sample peak 0.9."""
    rng = np.random.default_rng(1000 * KINDS.index(kind) + seed)
    fs, n = HI, int(seconds * HI)
    x = np.zeros(n)
    noise = _shaped_noise(rng, n, fs, [(1, 0), (100, 0), (1000, -10), (20000, -18), (88000, -20)])
    beat = rng.uniform(0.4, 0.6)
    pool = {}

    def pick(key, size, make):
        """One of `size` variants of a sound, made at first use: a drummer has a few sounds, not a new one per hit."""
        key = (key, int(rng.integers(size)))
        if key not in pool:
            pool[key] = make()
        return pool[key]
    scale = 110 * 2 ** (np.array([0, 2, 3, 5, 7, 8, 10, 12, 14, 15, 17, 19]) / 12)
    if kind in ("rock", "electronic", "jazz"):
        slope = {"rock": 20, "electronic": 7, "jazz": 14}[kind]      # dB lost from 14 to 22 kHz
        level = {"rock": 0.05, "electronic": 0.15, "jazz": 0.05}[kind]
        for b in np.arange(0.5, seconds - 0.5, beat / 2):
            jitter = 0 if kind == "electronic" else rng.normal(0, 0.006)
            _add(x, pick("hat", 8, lambda: _hat(rng, fs, rng.uniform(0.015, 0.05) if kind != "jazz" else rng.uniform(0.08, 0.25), slope)), (b + jitter) * fs, level * rng.uniform(0.5, 1))
        for i, b in enumerate(np.arange(0.5, seconds - 0.5, beat)):
            if i % 2 == 0:
                _add(x, pick("kick", 3, lambda: _kick(rng, fs)), b * fs, 0.9 if kind != "jazz" else 0.3)
            elif kind != "jazz":
                _add(x, pick("snare", 4, lambda: _snare(rng, fs)), b * fs, 0.35)
    if kind in ("rock", "electronic"):
        roll = 1.0 if kind == "electronic" else 1.3
        for b in np.arange(0.5, seconds - 1, beat):
            for f0 in rng.choice(scale, 3, replace=False):
                _add(x, pick(("n", f0), 2, lambda: _note(rng, f0, fs, beat * 1.1, roll, 0.8, 0.003, 11000 if kind == "rock" else 25000)), b * fs, 0.22 * rng.uniform(0.7, 1))
    if kind in ("jazz", "piano"):
        for b in np.arange(0.4, seconds - 2, beat * (0.5 if kind == "jazz" else 0.33)):
            f0 = rng.choice(scale) * rng.choice([0.5, 1, 2, 4])
            _add(x, pick(("n", f0), 1, lambda: _note(rng, f0, fs, 1.8, 1.6, rng.uniform(0.3, 1.2), 0.002, 9000)), b * fs, rng.uniform(0.05, 0.5))
    if kind == "strings":
        t = np.arange(n // 4) / (fs / 4)      # nothing above 16 kHz: made at 44.1 kHz and interpolated below
        low = np.zeros(n // 4)
        for f0 in np.concatenate([scale[::3], 2 * scale[::4]]):
            for d in range(2):
                dep = rng.uniform(0.002, 0.004)
                ph = 2 * np.pi * f0 * (1 + rng.normal(0, 0.002)) * t + f0 * dep / 5.5 * np.sin(2 * np.pi * 5.5 * t + rng.uniform(0, 6.28))
                e = 0.5 + 0.5 * np.sin(2 * np.pi * rng.uniform(0.05, 0.2) * t + rng.uniform(0, 6.28))
                z = np.exp(1j * ph)
                p = np.ones_like(z)
                for k in range(1, 24):
                    p = p * z
                    if k * f0 < 16000:
                        low += 0.03 * k ** -1.4 * e * (p * np.exp(1j * rng.uniform(0, 6.28))).imag
        spec = np.zeros(n // 2 + 1, complex)
        spec[: n // 8 + 1] = rfft(low)
        x += 4 * irfft(spec, n)
    if kind == "speech":
        b = 0.5
        while b < seconds - 1:
            if rng.uniform() < 0.35:   # fricative
                m = int(rng.uniform(0.05, 0.15) * fs)
                y = _shaped_noise(rng, m, fs, [(1, -60), (2000, -20), (5000, 0), (9000, 0), (16000, -18), (30000, -45), (88000, -80)]) * np.hanning(m)
                _add(x, y, b * fs, 0.08)
                b += m / fs
            else:
                d = rng.uniform(0.1, 0.35)
                y = _note(rng, rng.uniform(100, 180), fs, d, 1.2, 0.5, 0.01, 4000) * np.hanning(int(d * fs))
                _add(x, y, b * fs, 0.5)
                b += d + rng.choice([0.02, 0.1, 0.4], p=[0.6, 0.3, 0.1])
    x *= 0.9 / np.max(np.abs(x))
    x += noise * 10 ** (rng.uniform(-92, -78) / 20)
    return x * 0.9 / np.max(np.abs(x))


# SOURCE: own | this file: all levels, slopes and times above are invented to sound and measure like the kind of music named
KINDS = ["rock", "electronic", "jazz", "piano", "strings", "speech"]
SCRATCH = os.environ.get("SCRATCH", os.path.join(os.path.dirname(os.path.abspath(__file__)), "scratch"))   # about 1.5 GB; delete it when done
CACHE = os.path.join(SCRATCH, "corpus")


def cached(kind, seed):
    """`source`, kept on disk between studies (a cache, not a deliverable)."""
    os.makedirs(CACHE, exist_ok=True)
    p = os.path.join(CACHE, f"{kind}{seed}.npy")
    if not os.path.exists(p):
        np.save(p, source(kind, seed).astype(np.float32))
    return np.load(p).astype(float)


# ---------------------------------------------------------------- the last filter before 44.1 kHz
def _remez(p, s, rp, rs, numtaps, fs2=2.0):
    w = (10 ** (rp / 20) - 1) / 10 ** (-rs / 20)
    return signal.remez(numtaps, [0, p, s, fs2 / 2], [1, 0], weight=[1, max(w, 1e-3) and 1 / max(w, 1e-9)], fs=fs2, maxiter=200, grid_density=32)


def _kaiser(p, s, a, fs2=2.0):
    n, beta = signal.kaiserord(a, (s - p) / (fs2 / 2))
    n |= 1
    return signal.firwin(n, (p + s) / 2, window=("kaiser", beta), fs=fs2)


def _min(h, n=None):
    m = 1 << 18
    mag = np.maximum(np.abs(np.fft.rfft(h, m)), 1e-9)
    c = np.fft.irfft(np.log(mag), m)
    c[1:m // 2] *= 2
    c[m // 2 + 1:] = 0
    return np.fft.irfft(np.exp(np.fft.rfft(c)), m)[:n or len(h)]


# edges in units of the output rate; the filters run at twice that rate
# name: (taps, "folds"?, "sharp to the top"?)
def converters():
    c = {}
    c["halfband_adc"] = _kaiser(0.4535, 0.5465, 110)          # AK5394A, PCM4222: 0.4535 / 0.5465
    c["early_stop58_adc"] = _kaiser(0.47, 0.58, 95)           # CS5381: 0.47 / 0.58
    c["minphase_adc"] = _min(_kaiser(0.4531, 0.5827, 93))     # AK5397 minimum phase: 0.4531 / 0.5827
    c["slow_adc"] = _kaiser(0.26, 0.76, 85)                   # AK5578 slow: 0.26 / 0.76
    c["folding_src"] = _kaiser(0.487, 0.513, 120)             # a mastering converter 6 dB down at the top
    c["sharp_full_src"] = _kaiser(0.488, 0.4995, 140)         # steep, folds nothing, full to 21.5 kHz
    c["empty_top_src"] = _kaiser(0.4535, 0.4995, 130)         # ends 20.0 -> 22.0 kHz, folds nothing
    c["nonaliasing_adc"] = _kaiser(0.3958, 0.4979, 117)       # CS5397: 0.3958 / 0.4979
    c["low_src"] = _kaiser(0.44, 0.476, 120)                  # SoX-default-like: empty above 21 kHz
    return c


NEEDS = {"halfband_adc": 1, "early_stop58_adc": 1, "minphase_adc": 1, "slow_adc": 1, "folding_src": 1, "sharp_full_src": 1,
         "empty_top_src": 0, "nonaliasing_adc": 0, "low_src": 0}

_STAGE1 = _kaiser(0.24, 0.27, 140, 1.0)   # 176.4 -> 88.2 kHz, flat to 42 kHz


def to_44k1(x, taps):
    y = signal.oaconvolve(x, _STAGE1, mode="same")[::2]
    return signal.oaconvolve(y, taps, mode="full")[(len(taps) - 1) // 2:][: len(y)][::2]


# ---------------------------------------------------------------- what happens after the conversion
def dither16(x, seed=1, shaped=False):
    rng = np.random.default_rng(seed)
    q = 2.0 ** -15
    d = (rng.uniform(-0.5, 0.5, len(x)) + rng.uniform(-0.5, 0.5, len(x))) * q
    if not shaped:
        return np.clip(np.round((x + d) / q) * q, -1, 1 - q)
    # SOURCE: common | the three-tap F-weighted error-feedback filter 1.623, -0.982, 0.109; quoted from memory, as Wannamaker's
    c = (1.623, -0.982, 0.109)
    y = np.empty_like(x)
    e1 = e2 = e3 = 0.0
    for i in range(len(x)):
        v = x[i] - (c[0] * e1 + c[1] * e2 + c[2] * e3)
        o = round((v + d[i]) / q) * q
        e3, e2, e1 = e2, e1, o - v
        y[i] = o
    return y


def limiter(x, drive_db, ceiling=0.97, look=64, release=2000):
    """Look-ahead limiter: moving minimum of the needed gain, one-pole release, box smoothing."""
    from scipy.ndimage import minimum_filter1d
    v = x * 10 ** (drive_db / 20)
    g = np.minimum(1.0, ceiling / np.maximum(np.abs(v), 1e-12))
    m = minimum_filter1d(g, look, origin=0)
    a = np.exp(-1.0 / release)
    r = signal.lfilter([1.0], [1.0], m)
    s = 1.0
    for i in range(len(m)):               # attack at once (the minimum looks ahead), release slowly
        s = m[i] if m[i] < s else m[i] + a * (s - m[i])
        r[i] = s
    k = np.ones(look // 2 + 1) / (look // 2 + 1)
    g2 = np.convolve(r, k, mode="same")
    return v * np.minimum(g2, 1.0), g2


def clip(x, drive_db, ceiling=0.97):
    return np.clip(x * 10 ** (drive_db / 20), -ceiling, ceiling)


def softclip(x, drive_db, knee=0.6, ceiling=0.97):
    v = x * 10 ** (drive_db / 20)
    a = np.abs(v)
    r = ceiling - knee
    return np.where(a <= knee, v, np.sign(v) * (knee + r * np.tanh((a - knee) / r)))


def codec(x, fs, args, ext):
    """Through a real encoder and back (ffmpeg on this machine)."""
    import subprocess, tempfile, os
    with tempfile.TemporaryDirectory() as d:
        st = np.repeat(np.asarray(x, "<f4")[:, None], 2, 1)
        r = subprocess.run(["ffmpeg", "-v", "error", "-y", "-threads", "1", "-f", "f32le", "-ar", str(fs), "-ac", "2", "-i", "-", *args, os.path.join(d, "a." + ext)], input=st.tobytes(), check=True)
        r = subprocess.run(["ffmpeg", "-v", "error", "-threads", "1", "-i", os.path.join(d, "a." + ext), "-f", "f64le", "-ar", str(fs), "-ac", "2", "-"], check=True, capture_output=True)
    return np.frombuffer(r.stdout, "<f8").reshape(-1, 2)[:, 0].copy()


def cached_44k1(kind, seed, name):
    """A source through one converter, kept on disk between studies."""
    p = os.path.join(CACHE, f"{kind}{seed}_{name}.npy")
    if not os.path.exists(p):
        np.save(p, to_44k1(cached(kind, seed), converters()[name]).astype(np.float32))
    x = np.load(p).astype(float)
    # 50 ms fades without corners: a hard start or stop, even the corner of a straight fade, is a click that reaches the band edge
    fade = 0.5 - 0.5 * np.cos(np.pi * np.arange(2205) / 2205)
    x[:2205] *= fade
    x[-2205:] *= fade[::-1]
    return x
