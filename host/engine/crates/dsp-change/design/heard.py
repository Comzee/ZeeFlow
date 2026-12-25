# SPDX-License-Identifier: MIT
"""How loud is each change a listener can make, in what the player really sends?

    python3 heard.py signals DIR            tones from 30 Hz to 16 kHz as DIR/*.raw
    ZF_HEARD=DIR ZF_HEARD_SETUP="pcm176" cargo test --release -p engine-core --test heard     renders them through the engine
    python3 heard.py judge DIR              the tables
    python3 heard.py ruler                  the ruler on ramps whose answer bound.py has in closed form, and its own floor

A tone: the spectrum of half a second, taken every 25 ms over the change; in each auditory band that the tone itself does not cover, the energy
against the threshold of hearing. "start" and "end" are those of a play whose track is cut in the middle of the tone. Music, which hides much
of it: in_music.py.
"""
import glob, os, sys
from concurrent.futures import ProcessPoolExecutor
import numpy as np
from ear import *

TONES = [30, 40, 60, 100, 200, 400, 1000, 2000, 4000, 8000, 16000]
FS = 44100
WINDOW = 0.5

def way(x, a=(-0.550931, 0.058732, 0.001376)):
    x = np.clip(x, 0, 1)
    return x + sum(c * np.sin(2 * np.pi * (n + 1) * x) / (np.pi * (n + 1)) for n, c in enumerate(a))

def window(n):
    """Flat for a fifth, with flanks of 0.2 s so soft that they add nothing themselves."""
    flank = int(0.4 * n)
    t = np.linspace(-1, 1, flank)
    k = np.cumsum(np.i0(16 * np.sqrt(np.maximum(0, 1 - t ** 2)))); k /= k[-1]
    return np.r_[k, np.ones(n - 2 * flank), k[::-1]]

def tone_excess(y, rate, f0):
    """dB over the threshold, worst band and worst place, and the band."""
    n = int(WINDOW * rate)
    y = np.r_[y, np.zeros(max(0, n - len(y)))]
    w, hop = window(n), int(0.025 * rate)
    e = np.arange(2, 38, 0.25)
    c = from_erb_number(e)
    c = c[(c >= 25) & (c <= 16000)]
    c = c[apart(c, f0)]
    worst = (-300, 0)
    f = np.fft.rfftfreq(n, 1 / rate)
    lo, hi = np.searchsorted(f, c - erb(c) / 2), np.searchsorted(f, c + erb(c) / 2)
    ref = 0.5 * 10 ** ((threshold(c) - SPL) / 10) * INTEGRATION
    for s in range(0, max(1, len(y) - n + 1), hop):
        d = np.r_[0, np.cumsum(2 * np.abs(np.fft.rfft(y[s:s + n] * w)[:len(f)] / rate) ** 2) * (f[1] - f[0])]
        x = 10 * np.log10((d[hi] - d[lo]) / ref + 1e-30)
        i = np.argmax(x)
        if x[i] > worst[0]: worst = (x[i], c[i])
    return worst

def envelope(y, rate, f0):
    """Amplitude of the tone over time."""
    n = np.arange(len(y))
    z = y * np.exp(-2j * np.pi * f0 * n / rate)
    m = max(1, int(round(rate / f0)))
    if m > 1:
        c = np.r_[0, np.cumsum(z)]
        z = np.pad((c[m:] - c[:-m]) / m, (m // 2, m - 1 - m // 2), mode="edge")
    return 2 * np.abs(z)

def span(y, rate, f0):
    """First and last moment, in s from the start of y, at which the level is neither the old nor the new one (by 2 %)."""
    a = envelope(y, rate, f0)
    size = max(a.max(), 1e-9)
    edge = int(0.02 * rate)
    old, new = np.median(a[:edge]), np.median(a[-int(0.1 * rate):])
    off = np.nonzero(np.abs(a - old) > 0.02 * size)[0]
    late = np.nonzero(np.abs(a - new) > 0.02 * size)[0]
    return (off[0] / rate if len(off) else 0.0, late[-1] / rate if len(late) else 0.0)

class Sent:
    """What the engine sent for one signal, and the frame of each command."""
    def __init__(self, path):
        ev = [l.split() for l in open(path + ".txt")]
        info = {k: int(v) for k, v in ev}
        self.order = [k for k, _ in ev if k not in ("rate", "streams")]
        self.at, self.frames, self.streams = info, info["rate"], info["streams"]
        self.words = np.memmap(path + ".out", dtype="<i4", mode="r").reshape(-1, 2)
        self.dsd = "dsd" in open(path + ".setup").read()
        self.rate = 176400 if self.dsd else self.frames

    def cut(self, s, e, after=0.0, before=0.0):
        """Frames s to e as numbers at self.rate, both ends faded over 40 ms, with silence behind and ahead of them, in s."""
        w = np.array(self.words[max(0, s):e, 0])
        edge = np.sin(np.linspace(0, np.pi / 2, int(0.04 * self.rate))) ** 2
        if self.dsd:                                       # 32 bits a frame: the lowest byte is the first, its highest bit first; 0 dB is half of full modulation
            quiet = lambda s: np.full(int(s * self.frames), 0x69696969, np.int32)
            w = np.r_[quiet(before), w, quiet(after)]
            x = np.unpackbits(w.astype("<i4").view(np.uint8)).astype(np.float64) * 4 - 2
            long = np.sin(np.linspace(0, np.pi / 2, int(0.04 * self.frames * 32))) ** 2
            x[:len(long)] *= long; x[-len(long):] *= long[::-1]
            n = len(x) * self.rate // (self.frames * 32)
            return np.fft.irfft(np.fft.rfft(x)[:n // 2 + 1], n) * n / len(x)
        x = np.r_[np.zeros(int(before * self.rate)), w / 2.0 ** 31, np.zeros(int(after * self.rate))]
        x[:len(edge)] *= edge; x[-len(edge):] *= edge[::-1]
        return x

    def stretch(self, k):
        """From 0.25 s ahead of command k to the next one, and where in it the command is, in s. A stream that ended has silence behind it."""
        i = self.order.index(k)
        s, e = self.at[k], self.at[self.order[i + 1]]
        if k == "start": return self.cut(s, s + int(0.9 * self.frames), 0.0, 0.35), 0.35
        s0 = max(0, s - int(0.25 * self.frames))
        if k == "end": s0, s = e - self.frames, e
        return self.cut(s0, e, 0.35 if k in ("stop", "end") else 0.0), (s - s0) / self.frames

def judge_tone(path):
    x = Sent(path)
    f0 = float(os.path.basename(path)[1:])
    out = {}
    for k in x.order[:-1]:
        y, before = x.stretch(k)
        edge = int(0.05 * x.rate)
        over, band = tone_excess(y[edge:-edge], x.rate, f0)
        a, b = span(y[int((before - 0.05) * x.rate):-edge], x.rate, f0)
        out[k] = (over, band, (a - 0.05) * 1e3, (b - 0.05) * 1e3)
    return f0, out, x.streams, float(np.max(np.abs(x.words[:, 0]))) / 2 ** 31 if not x.dsd else 0.0

def signals(d):
    sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "../../dsp-level/design"))
    os.makedirs(d, exist_ok=True)
    n = 14 * FS
    save = lambda name, x: np.round(np.clip(x, -1, 1) * 8388607).astype("<i4").T.tofile(f"{d}/{name}.raw")
    only = sys.argv[3].split(",") if len(sys.argv) > 3 else None
    for f in TONES:
        if only and str(f) not in only: continue
        x = 0.99 * np.sin(2 * np.pi * f * np.arange(n) / FS + 0.3)
        save(f"t{f}", np.stack([x, x]))

def judge(d):
    paths = sorted((p[:-4] for p in glob.glob(d + "/t*.out")), key=lambda p: float(os.path.basename(p)[1:]))
    with ProcessPoolExecutor(2) as pool: rs = list(pool.map(judge_tone, paths))
    keys = list(rs[0][1])
    print("dB over the threshold of hearing, full scale = 100 dB SPL, tone at -0.1 dBFS")
    print(f"{'':10}" + "".join(f"{r[0]:8.0f}" for r in rs) + "    worst")
    for k in keys: print(f"{k:10}" + "".join(f"{r[1][k][0]:8.1f}" for r in rs) + f"{max(r[1][k][0] for r in rs):9.1f}")
    print("ms from the command to the last moment that is not the new level yet (what the host sends)")
    for k in keys: print(f"{k:10}" + "".join(f"{r[1][k][3]:8.0f}" for r in rs) + f"{max(r[1][k][3] for r in rs):9.0f}")
    print("streams", {r[2] for r in rs}, "highest sample", max(r[3] for r in rs))

def ruler():
    from bound import excess, line, smooth
    rate = 176400
    t = np.arange(int(1.2 * rate)) / rate
    print("tone   nothing |  line 20 ms: measured, exact | degree 5, 10 ms | the 80 ms curve | a jump")
    for f0 in TONES:
        x = 0.99 * np.sin(2 * np.pi * f0 * t + 0.3)
        q = lambda y: np.round(y * 2 ** 23) / 2 ** 23
        s = lambda T: np.clip((t - 0.6) / T, 0, 1)
        lin, five = s(0.02), s(0.01)
        r = [tone_excess(q(x * (1 - g)), rate, f0)[0] for g in (0, lin, five ** 3 * (five * (6 * five - 15) + 10), way(s(0.08)), (t > 0.6) * 1.0)]
        print(f"{f0:6d} {r[0]:7.1f} | {r[1]:7.1f} {excess(line, f0, .02):7.1f} | {r[2]:7.1f} {excess(smooth(2), f0, .01):7.1f} | {r[3]:7.1f} | {r[4]:7.1f}")

if __name__ == "__main__":
    {"signals": lambda: signals(sys.argv[2]), "judge": lambda: judge(sys.argv[2]), "ruler": ruler}[sys.argv[1]]()
