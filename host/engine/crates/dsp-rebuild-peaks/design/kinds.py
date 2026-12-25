# SPDX-License-Identifier: MIT
"""Stand-in music for the peak rebuilder, at any rate, from seeds; what mastering does to it; and sounds that must stay as they are.

Nothing here is a recording. It differs from real music: every sound is built from partials and shaped noise, rooms and
microphones are missing, notes repeat more exactly, and nothing was compressed before it was clipped. SOURCE: own
"""
import os

import numpy as np
from scipy import signal


def shaped(rng, n, fs, pts):
    """Noise whose spectrum follows (Hz, dB) points."""
    S = np.fft.rfft(rng.standard_normal(n))
    f = np.maximum(np.fft.rfftfreq(n, 1 / fs), 1)
    p = np.array(pts, float)
    y = np.fft.irfft(S * 10 ** (np.interp(np.log(f), np.log(p[:, 0]), p[:, 1]) / 20), n)
    return y / np.std(y)


def add(x, y, at, g=1.0):
    at = int(at)
    m = min(len(y), len(x) - at)
    if m > 0:
        x[at:at + m] += g * y[:m]


def note(rng, f0, fs, dur, roll=1.3, decay=0.8, attack=0.003, bright=9000., inharm=1e-4, vib=0.0, formants=None, hold=False):
    n = int(dur * fs)
    t = np.arange(n) / fs
    ph = 2 * np.pi * f0 * t + (vib * f0 / 5.5) * np.sin(2 * np.pi * 5.5 * t + rng.uniform(0, 6.28)) if vib else 2 * np.pi * f0 * t
    y = np.zeros(n)
    top = min(0.46 * fs, 20000)
    k = 1
    while k * f0 < top and k < 90:
        s = np.sqrt(1 + inharm * k * k)
        if k * f0 * s >= top:
            break
        a = k ** -roll * np.exp(-0.5 * (k * f0 / bright) ** 2)
        if formants:
            a *= sum(g / (1 + ((k * f0 - fc) / bw) ** 2) for fc, bw, g in formants)
        if a > 1e-6:
            y += a * np.sin(k * s * ph + rng.uniform(0, 6.283)) * (1.0 if hold else np.exp(-t * (1 + 0.15 * k) / decay))
        k += 1
    r = max(1, int(0.01 * fs))
    y *= np.minimum(1, t / attack)
    y[-r:] *= np.linspace(1, 0, r)
    return y


def hat(rng, fs, d=0.03):
    n = int(8 * d * fs)
    t = np.arange(n) / fs
    return shaped(rng, n, fs, [(1, -80), (3000, -40), (7000, 0), (14000, 0), (22000, -14), (48000, -60)]) * np.exp(-t / d) * np.minimum(1, t / 2e-4)


def snare(rng, fs):
    n = int(0.35 * fs)
    t = np.arange(n) / fs
    return shaped(rng, n, fs, [(1, -60), (150, -6), (2000, 0), (8000, -8), (20000, -26), (48000, -60)]) * np.exp(-t / 0.05) + 1.5 * np.sin(2 * np.pi * rng.uniform(170, 210) * t) * np.exp(-t / 0.06)


def kick(rng, fs):
    n = int(0.4 * fs)
    t = np.arange(n) / fs
    f, s = rng.uniform(45, 58), rng.uniform(60, 110)
    return np.sin(2 * np.pi * (f * t + s * 0.03 * (1 - np.exp(-t / 0.03)))) * np.exp(-t / 0.12) * np.minimum(1, t / 5e-4) + 0.15 * shaped(rng, n, fs, [(1, -60), (1000, 0), (6000, -10), (20000, -40), (48000, -80)]) * np.exp(-t / 0.004)


def tom(rng, fs):
    n = int(0.5 * fs)
    t = np.arange(n) / fs
    f = rng.uniform(85, 180)
    return np.sin(2 * np.pi * (f * t + 0.4 * f * 0.04 * (1 - np.exp(-t / 0.04)))) * np.exp(-t / 0.15) + 0.1 * shaped(rng, n, fs, [(1, -40), (400, 0), (3000, -10), (20000, -40), (48000, -80)]) * np.exp(-t / 0.02)


SCALE = 110 * 2 ** (np.array([0, 2, 3, 5, 7, 8, 10, 12, 14, 15, 17, 19]) / 12)
KINDS = ["chords", "plucked", "cymbals", "drums", "rock", "electronic", "strings", "speech", "bass", "voice", "piano", "jazz"]


SCRATCH = os.environ.get("SCRATCH", os.path.join(os.path.dirname(os.path.abspath(__file__)), "scratch"))   # a cache; delete it when done


def make(kind, seed, fs=44100, seconds=6.0):
    p = os.path.join(SCRATCH, f"{kind}-{seed}-{fs}-{seconds}.npy")
    if not os.path.exists(p):
        os.makedirs(SCRATCH, exist_ok=True)
        q = f"{p}.{os.getpid()}.npy"
        np.save(q, _make(kind, seed, fs, seconds))
        os.replace(q, p)
    return np.load(p)


def _make(kind, seed, fs, seconds):
    rng = np.random.default_rng([KINDS.index(kind), seed])
    n = int(seconds * fs)
    x = np.zeros(n)
    beat = rng.uniform(0.42, 0.55)
    has = lambda *k: kind in k
    if has("drums", "rock", "electronic", "jazz"):
        hs, ks, ss, ts = [hat(rng, fs, rng.uniform(0.015, 0.05)) for _ in range(4)], [kick(rng, fs) for _ in range(2)], [snare(rng, fs) for _ in range(3)], [tom(rng, fs) for _ in range(2)]
        for i, b in enumerate(np.arange(0.1, seconds - 0.1, beat / 2)):
            j = 0 if has("electronic") else rng.normal(0, 0.005)
            add(x, hs[rng.integers(4)], (b + abs(j)) * fs, rng.uniform(0.05, 0.12))
            if has("jazz"):
                continue
            if i % 4 == 0 or (rng.random() < 0.2 and not has("electronic")):
                add(x, ks[rng.integers(2)], b * fs, rng.uniform(0.75, 1))
            if i % 4 == 2:
                add(x, ss[rng.integers(3)], b * fs, rng.uniform(0.28, 0.4))
            if has("drums") and rng.random() < 0.2:
                add(x, ts[rng.integers(2)], b * fs, rng.uniform(0.4, 0.8))
    if has("cymbals", "jazz"):
        for b in np.arange(0.05, seconds, beat):
            add(x, hat(rng, fs, 0.25), b * fs, 0.06 if has("cymbals") else 0.04)
    if has("chords", "cymbals"):
        for b in np.arange(0, seconds, 1.5):
            for f0 in rng.choice(SCALE, 4, replace=False):
                add(x, note(rng, f0, fs, 1.6, 1.5, attack=0.05, inharm=0, hold=True), b * fs, rng.uniform(0.15, 0.3))
    if has("plucked", "rock", "electronic"):
        for b in np.arange(0.05, seconds - 0.2, beat / 2):
            for f0 in rng.choice(SCALE, 1 if has("plucked") else 2, replace=False):
                add(x, note(rng, f0 * (1 if has("rock") else rng.choice([1, 2])), fs, beat * 1.3, 1.2 if has("electronic") else 1.4, 0.35, 0.002, 9000), b * fs, rng.uniform(0.12, 0.3))
    if has("rock", "electronic", "bass", "jazz"):
        for b in np.arange(0.0, seconds - 0.1, beat):
            add(x, note(rng, rng.choice(SCALE[:7]) / 2, fs, beat, 1.8 if has("bass", "rock") else 1.3, 0.6, 0.006, 2500), b * fs, 0.45)
    if has("strings"):
        t = np.arange(n) / fs
        for f0 in np.concatenate([SCALE[::3], 2 * SCALE[::4]]):
            for _ in range(2):
                e = 0.5 + 0.5 * np.sin(2 * np.pi * rng.uniform(0.1, 0.3) * t + rng.uniform(0, 6.28))
                x += 0.1 * e * note(rng, f0 * (1 + rng.normal(0, 0.002)), fs, seconds, 1.4, attack=0.05, inharm=0, vib=0.004, hold=True)
    if has("voice", "speech"):
        vowels = [[(700, 110, 1), (1200, 120, .6), (2600, 180, .3)], [(300, 60, 1), (2300, 150, .4), (3000, 200, .3)], [(450, 80, 1), (850, 100, .7), (2500, 180, .2)]]
        b = 0.05
        while b < seconds - 0.1:
            if has("speech") and rng.random() < 0.35:
                m = int(rng.uniform(0.05, 0.14) * fs)
                add(x, shaped(rng, m, fs, [(1, -60), (2000, -20), (5000, 0), (9000, 0), (16000, -18), (48000, -70)]) * np.hanning(m), b * fs, 0.05)
                b += m / fs
                continue
            d = rng.uniform(0.1, 0.35) if has("speech") else rng.uniform(0.4, 1.0)
            f0 = rng.uniform(100, 180) if has("speech") else rng.choice(SCALE) * 1.5
            y = note(rng, f0, fs, d, 0.8, 9, 0.01, 6000, 0, 0.012 if has("voice") else 0.02, vowels[rng.integers(3)])
            add(x, y * np.hanning(len(y)) ** 0.5, b * fs, 0.5 * rng.uniform(0.6, 1))
            b += d + (rng.choice([0.02, 0.1, 0.3]) if has("speech") else 0.03)
    if has("piano", "jazz"):
        for b in np.arange(0.05, seconds - 0.2, beat * 0.4):
            f0 = rng.choice(SCALE) * rng.choice([0.5, 1, 2, 4])
            add(x, note(rng, f0, fs, 1.5, 1.6, rng.uniform(0.3, 1.0), 0.002, 7000, 3e-4), b * fs, rng.uniform(0.05, 0.5))
    x += np.std(x) * 10 ** (-65 / 20) * shaped(rng, n, fs, [(1, 0), (100, 0), (1000, -10), (20000, -18), (48000, -25)])
    return x / np.max(np.abs(x))


# ---------------------------------------------------------------- what mastering does
def fir(y, h):
    return signal.oaconvolve(np.pad(y, len(h) // 2), h, "valid")


def coded(x, fs, name):
    """`x` through a lossy coder and back, in step again; `name` as in mp3_320: format and kbit/s for one channel. Needs ffmpeg."""
    import subprocess
    import tempfile
    kind, rate = name.split("_")
    raw = ["-f", "f64le", "-ar", str(fs), "-ac", "1"]
    with tempfile.TemporaryDirectory(dir=os.environ.get("TMPDIR", "/tmp")) as d:
        np.asarray(x, "<f8").tofile(d + "/i")
        c = d + "/c." + {"mp3": "mp3", "aac": "m4a"}[kind]
        subprocess.run(["ffmpeg", "-v", "error", *raw, "-i", d + "/i", "-b:a", rate + "k", c], check=True)
        subprocess.run(["ffmpeg", "-v", "error", "-i", c, *raw, d + "/o"], check=True)
        z = np.fromfile(d + "/o")
    n = len(x)
    c = np.fft.irfft(np.fft.rfft(z, 2 * n + 8192) * np.conj(np.fft.rfft(x, 2 * n + 8192)))
    return np.pad(z, (0, 5000))[int(np.argmax(np.abs(c[:5000]))):][:n]


def damage(x, how, over, fs=44100, ceiling=0.97, seed=0):
    """(t, y): the music as it should have been, on the scale of the file, and the file. `over`: dB the loudest sample goes over. `how`: a clipper,
    then what came after it, such as hard+eq+16, over4+down+16, knee+16+mp3_320."""
    t = x / np.max(np.abs(x)) * ceiling * 10 ** (over / 20)
    a, s = np.abs(t), np.sign(t)
    how, _, after = how.partition("+")
    if how == "hard":
        y = np.clip(t, -ceiling, ceiling)
    elif how == "knee":            # straight to 0.6, then a rounded top: the crate's `softclip`
        k, r = 0.6, ceiling - 0.6
        y = np.where(a <= k, t, s * (k + r * np.tanh((a - k) / r)))
    elif how == "tanh":            # no straight part at all
        y = ceiling * np.tanh(t / ceiling)
    elif how == "cubic":           # x - x^3/6.75 to its top at 1.5, flat from there
        u = np.minimum(a / ceiling, 1.5)
        y = s * ceiling * (u - u ** 3 / 6.75)
    elif how == "p4":              # x / (1 + x^4)^(1/4)
        y = t / (1 + (a / ceiling) ** 4) ** 0.25
    elif how == "over4":           # hard, at four times the rate, and back
        u = signal.resample_poly(t, 4, 1, window=("kaiser", 12.0))
        y = signal.resample_poly(np.clip(u, -ceiling, ceiling), 1, 4, window=("kaiser", 12.0))[:len(t)]
    else:
        raise ValueError(how)
    rng = np.random.default_rng(seed + 99)
    for step in after.split("+") if after else []:
        if step == "down":         # turned down by 4.3 dB
            t, y = 0.61 * t, 0.61 * y
        elif step == "lp20":       # a low-pass at 20 kHz
            h = signal.firwin(255, 20000 / (fs / 2), window=("kaiser", 9.0))
            t, y = fir(t, h), fir(y, h)
        elif step == "lp16":
            h = signal.firwin(255, 16000 / (fs / 2), window=("kaiser", 9.0))
            t, y = fir(t, h), fir(y, h)
        elif step == "dc":         # a DC blocker at 10 Hz
            b, c = signal.butter(1, 10 / (fs / 2), "high")
            t, y = signal.lfilter(b, c, t), signal.lfilter(b, c, y)
        elif step == "eq":         # +1.5 dB shelf from 6 kHz, -1 dB below 100 Hz
            for f0, g, high in ((6000, 1.5, True), (100, -1.0, False)):
                k, v = np.tan(np.pi * f0 / fs), 10 ** (g / 20)
                b, c = ([v + k, k - v], [1 + k, k - 1]) if high else ([1 + v * k, v * k - 1], [1 + k, k - 1])
                t, y = signal.lfilter(b, c, t), signal.lfilter(b, c, y)
        elif step[:4] in ("mp3_", "aac_"):
            y = coded(y, fs, step)
        elif step == "16":
            y = np.clip(np.round(y * 32768 + rng.uniform(-.5, .5, len(y)) + rng.uniform(-.5, .5, len(y))), -32768, 32767) / 32768
    return t, y


# ---------------------------------------------------------------- sounds where nothing was wrong
def clean(fs=44100, seconds=6.0):
    """Yields (name, samples): flat, square, distorted, loud, limited; all as their makers wanted them."""
    n = int(seconds * fs)
    t = np.arange(n) / fs
    rng = np.random.default_rng(77)
    r16 = lambda v: np.round(v * 32767) / 32768
    nyq = fs / 2
    lp = lambda v, f: signal.sosfilt(signal.butter(4, f / nyq, output="sos"), v)
    saw = lambda f: 2 * ((f * t) % 1) - 1
    melody = np.repeat(SCALE[rng.integers(0, 12, int(seconds * 4) + 1)], int(fs / 4) + 1)[:n]
    ph = np.cumsum(melody) / fs
    guitar = sum(note(rng, f, fs, seconds, 1.0, 2.0, 0.003, 5000) for f in (110, 164.8, 220))
    guitar /= np.max(np.abs(guitar))
    env = np.exp(-((t * 2) % 1) * 3)
    yield "square, naive", r16(0.8 * np.sign(np.sin(2 * np.pi * 110.3 * t)))
    yield "square, band-limited", r16(0.7 * sum(np.sin(2 * np.pi * 220 * k * t) / k for k in range(1, int(20000 / 220), 2)))
    yield "square melody with decay", r16(0.8 * env * np.sign(np.sin(2 * np.pi * ph)))
    yield "pulse 25 %", r16(0.6 * np.where((ph % 1) < 0.25, 1.0, -0.4))
    yield "flat-topped synth", r16(np.clip(1.6 * np.sin(2 * np.pi * ph), -0.9, 0.9))
    yield "trapezoid pad", r16(np.clip(2.5 * signal.sawtooth(2 * np.pi * 130.8 * t, 0.5), -0.8, 0.8) * (0.8 + 0.2 * np.sin(2 * np.pi * 0.5 * t)))
    yield "saw", r16(0.9 * saw(110.0))
    yield "fuzz guitar", r16(np.clip(12 * guitar, -0.85, 0.85))
    yield "tube guitar", r16(0.9 * np.tanh(6 * guitar))
    yield "distorted guitar, cabinet", r16(0.8 * (lambda v: v / np.max(np.abs(v)))(lp(np.tanh(10 * guitar), 4500)))
    x = 0.6 * lp(np.clip(10 * guitar, -0.6, 0.6), 5000) + 0.35 * make("drums", 5, fs, seconds)
    yield "distorted guitar and drums", r16(0.95 * x / np.max(np.abs(x)))
    x = np.clip(1.5 * np.sin(2 * np.pi * ph), -0.6, 0.6) + 0.35 * make("drums", 6, fs, seconds)
    yield "flat-topped synth and drums", r16(0.95 * x / np.max(np.abs(x)))
    yield "sine at full scale", r16(np.sin(2 * np.pi * 997 * t))
    yield "low sine", r16(0.99 * np.sin(2 * np.pi * 40 * t))
    yield "sweep", r16(0.95 * signal.chirp(t, 30, seconds, 18000, "log"))
    yield "white noise", r16(np.clip(0.2 * rng.standard_normal(n), -1, 1))
    yield "even noise", r16(rng.uniform(-0.9, 0.9, n))
    yield "stepped, 8 bit", np.round(0.9 * make("piano", 5, fs, seconds) * 127) / 128
    yield "samples and holds", r16(0.8 * np.repeat(rng.uniform(-1, 1, n // 50 + 1), 50)[:n])
    x = make("rock", 5, fs, seconds) * 2.0
    from scipy.ndimage import minimum_filter1d, uniform_filter1d
    g = uniform_filter1d(minimum_filter1d(np.minimum(1, 0.97 / np.maximum(np.abs(x), 1e-9)), 67), 45)
    yield "limited by 6 dB, look-ahead", r16(np.clip(x * g, -0.97, 0.97))
    for k in KINDS:
        yield k + ", at full scale", r16(0.999 * make(k, 5, fs, seconds))
