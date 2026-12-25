# SPDX-License-Identifier: MIT
"""How well does music keep its balance when it is played softer, and what gain at each frequency keeps it?

A signal becomes frames of band powers. Played `drop` dB softer through a gain curve, each place in the ear gives some share of the loudness. Balance is
kept when all shares are what they were at the reference level. The error of a place is told in dB of gain: what would still have to be added there.
0.5 to 1 dB over a broad band is about what a careful listener can just hear.
"""
import numpy as np
import hearing as h
from kinds import FS

HOP = 176                                                     # 4 ms
# Longer windows in the bass than Glasberg and Moore's 64 ms: there a note at 40 Hz leaks to 63 Hz, where the ear is 14 dB keener, and would be heard by its leak.
WINDOWS = [(8192, 0, 80), (4096, 80, 250), (2048, 250, 1250), (512, 1250, 4050), (128, 4050, 20000)]
FFT = 8192
ZONES = [(20, 60), (60, 120), (120, 250), (250, 500), (500, 1000), (1000, 2000), (2000, 4000), (4000, 8000), (8000, 15000)]
MID = (500, 2000)
KNOTS = np.array([25, 40, 63, 100, 160, 250, 400, 630, 1000, 1600, 2500, 4000, 6300, 10000, 14000.])


def band_powers(x, model, spl, take=None, seed=0, hop=HOP):
    """Power in each band of `model` (a hearing.Moore), (frames, bands), with the whole at `spl` dB(A-like, K-weighted by the caller). `take`: so many frames by chance."""
    n = (len(x) - WINDOWS[0][0]) // hop
    at = np.arange(n) * hop
    if take and take < n:
        at = np.sort(np.random.default_rng(seed).choice(at, take, replace=False))
    edges = h.hz_of(np.concatenate([model.comp - model.dcomp / 2, [model.comp[-1] + model.dcomp / 2]]))
    out = np.zeros((len(at), len(model.f)))
    for w, lo, hi in WINDOWS:
        win = np.hanning(w + 1)[:w]
        win = win / np.sqrt(np.sum(win**2) * FFT / 2)
        start = at + (WINDOWS[0][0] - w) // 2
        P = np.abs(np.fft.rfft(x[start[:, None] + np.arange(w)] * win, FFT))**2
        cum = np.concatenate([np.zeros((len(at), 1)), np.cumsum(P, 1)], 1)
        pos = np.clip(edges * FFT / FS + .5, 0, P.shape[1])
        i = np.minimum(pos.astype(int), P.shape[1] - 1)
        c = cum[:, i] + (pos - i) * P[:, i]
        sel = (model.f >= lo) & (model.f < hi)
        out[:, sel] = np.diff(c, axis=1)[:, sel]
    return out * 10**(spl / 10)


def level(x):
    """Loudness level re full scale, ITU-R BS.1770 weighting (from the analog corner figures), without gates."""
    X, f = np.fft.rfft(x), np.maximum(np.fft.rfftfreq(len(x), 1 / FS), 1e-3)
    s, w0, wh = 1j * f, 38.135, 1681.97
    hp = s**2 / (s**2 + s * w0 / .5003 + w0**2)
    vh, vb, q = 10**(3.99984 / 20), 10**(3.99984 / 20 * .49967), .70718
    sh = (vh * s**2 + vb * wh / q * s + wh**2) / (s**2 + wh / q * s + wh**2)
    return 10 * np.log10(2 * np.sum(np.abs(X * hp * sh)**2) / len(x)**2)


class Zwicker:
    """The second model, with the interface of hearing.Moore. Its places are 0.5 Bark wide here."""

    def __init__(self, like):
        self.f, self.comp, self.dcomp, self.step = like.f, like.comp, like.dcomp, .5
        hz = np.geomspace(20, 16000, 4000)
        bark = 13 * np.arctan(.00076 * hz) + 3.5 * np.arctan((hz / 7500)**2)          # Zwicker and Terhardt 1980
        self.fc = np.interp(np.arange(.25, 24, .5), bark, hz)
        i = np.argmin(np.abs(np.log(self.f)[:, None] - np.log(h.FT)), 1)
        self.sum = np.eye(28)[i] * (self.f > 22)[:, None]

    def pattern(self, power):
        return h.zwicker(10 * np.log10(power @ self.sum + 1e-9)).reshape(len(power), -1, 5).mean(2)


class Phons:
    """The third view adds nothing up: each band by itself is a tone at the phons of ISO 226:2023, and phons are as loud as 1 kHz (hearing.PUBLISHED)."""

    def __init__(self, like):
        self.like, self.f, self.comp, self.dcomp, self.step = like, like.f, like.comp, like.dcomp, like.dcomp
        self.fc = like.f
        p = h.phon(self.f, np.tile(h.LEVELS, (len(self.f), 1)))
        k = np.arange(-10, 121, 2.)
        self.table = np.interp(np.clip(p, -10, 120), k, np.log(np.maximum(h.PUBLISHED.tones(np.full(len(k), 1000.), k), 1e-12)))

    def pattern(self, power):
        x = np.clip((self.like.per_erb(power) - h.LEVELS[0]) / 2, 0, len(h.LEVELS) - 1.001)
        i, k = x.astype(int), np.arange(len(self.f))
        return np.exp(self.table[k, i] + (x - i) * (self.table[k, i + 1] - self.table[k, i]))


def views(cf=.5, comp=.25):
    m = h.Moore(cf=cf, comp=comp)
    return {"moore": m, "moore as published": h.Moore(iso=False, cf=cf, comp=comp), "zwicker": Zwicker(m), "phons": Phons(m)}


class Piece:
    """One signal at one listening level, ready to be played softer."""

    def __init__(self, x, model, spl, take=None, seed=0):
        self.model = model
        self.power = band_powers(x, model, spl - level(x), take, seed)
        self.ref = model.pattern(self.power).mean(0)
        # How much each place counts: its share of the loudness, and nothing where the music has nothing.
        s = self.ref / self.ref.sum()
        self.weight = np.sqrt(s / s.max()) * (s > .002 * s.max())
        self.mid = (model.fc >= MID[0]) & (model.fc < MID[1])

    def shares(self, drop, gain_db):
        """ln of the loudness at each place against the reference; `gain_db` at model.f."""
        g = 10**((np.asarray(gain_db) - drop) / 10)
        return np.log(np.maximum(self.model.pattern(self.power * g).mean(0), 1e-12) / np.maximum(self.ref, 1e-12))

    def error_db(self, drop, gain_db):
        """dB too much (+) or missing (-) at each place, against the middle: what is left of its share of the loudness, by how fast that grows with the
        level there. NaN where the music has nothing."""
        a, b = self.shares(drop, gain_db), self.shares(drop, np.asarray(gain_db) + .5)
        e = (a - np.average(a[self.mid], weights=self.weight[self.mid])) / np.maximum((b - a) / .5, 1e-3)
        # A place that has fallen silent has no slope. It can miss no more than what would bring its level back to the reference.
        most = drop - np.interp(np.log(self.model.fc), np.log(self.model.f), gain_db)
        return np.where(self.weight > 0, np.maximum(e, -np.maximum(most, 0) - 1), np.nan)

    def need(self, drop, start=None, steps=8, smooth=.4):
        """The gain at KNOTS that keeps the balance of this piece: Gauss-Newton on `error_db`, with a small weight on bends."""
        g = np.zeros(len(KNOTS)) if start is None else np.array(start, float)
        x, k = np.log(self.model.f), np.log(KNOTS)
        # Which knots move which place.
        near = np.stack([np.interp(np.log(self.model.fc), k, row) for row in np.eye(len(KNOTS))], 1)
        bend = np.diff(np.eye(len(KNOTS)), 2, axis=0) * smooth
        middle = np.where((KNOTS >= MID[0]) & (KNOTS <= MID[1]), 1., 0)[None] * .5
        for _ in range(steps):
            e = np.nan_to_num(self.error_db(drop, np.interp(x, k, g)))
            w = self.weight * np.sqrt(self.model.step)
            A = np.concatenate([near * w[:, None], bend, middle])
            g = np.linalg.lstsq(A, np.concatenate([(near @ g - np.clip(e, -6, 6)) * w, np.zeros(len(bend) + 1)]), rcond=None)[0]
        return g


def zones(fc, e, weight):
    """Weighted mean in each of ZONES; NaN where there is nothing."""
    out = []
    for lo, hi in ZONES:
        s = (fc >= lo) & (fc < hi) & np.isfinite(e) & (weight > 0)
        out.append(np.average(e[s], weights=weight[s]) if s.any() else np.nan)
    return np.array(out)
