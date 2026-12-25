# SPDX-License-Identifier: MIT
"""Two loudness models that have nothing in common but the ear, and the equal-loudness contours they are checked with.

`moore`  : B. C. J. Moore, B. R. Glasberg, T. Baer, "A model for the prediction of thresholds, loudness, and partial loudness",
           JAES 45:224, 1997; tables as in ANSI S3.4-2007 / ISO 532-2; frames of time after Glasberg and Moore, "A model of loudness
           applicable to time-varying sounds", JAES 50:331, 2002 (ISO 532-3).
`zwicker`: E. Zwicker and H. Fastl, the critical bands of ISO 532-1 / DIN 45631, stationary, each moment by itself.
`contour`: ISO 226, editions 2003 and 2023.

The tables were written down from memory: there was no network. `python3 hearing.py` therefore checks them against each other, and none of them
may be trusted beyond what it prints. The code is our own.
"""
import os
os.environ.setdefault("OMP_NUM_THREADS", "2")
os.environ.setdefault("OPENBLAS_NUM_THREADS", "2")
import numpy as np

# ---- ISO 226 ---------------------------------------------------------------------------------------------------------------------
F226 = np.array([20, 25, 31.5, 40, 50, 63, 80, 100, 125, 160, 200, 250, 315, 400, 500, 630, 800, 1000, 1250, 1600, 2000, 2500, 3150, 4000, 5000, 6300, 8000, 10000, 12500])
A03 = np.array([.532, .506, .480, .455, .432, .409, .387, .367, .349, .330, .315, .301, .288, .276, .267, .259, .253, .250, .246, .244, .243, .243, .243, .242, .242, .245, .254, .271, .301])
L03 = np.array([-31.6, -27.2, -23.0, -19.1, -15.9, -13.0, -10.3, -8.1, -6.2, -4.5, -3.1, -2.0, -1.1, -.4, 0, .3, .5, 0, -2.7, -4.1, -1.0, 1.7, 2.5, 1.2, -2.1, -7.1, -11.2, -10.7, -3.1])
T03 = np.array([78.5, 68.7, 59.5, 51.1, 44.0, 37.5, 31.5, 26.5, 22.1, 17.9, 14.4, 11.4, 8.6, 6.2, 4.4, 3.0, 2.2, 2.4, 3.5, 1.7, -1.3, -4.2, -6.0, -5.4, -1.5, 6.0, 12.6, 13.9, 12.3])
A23 = np.array([.635, .602, .569, .537, .509, .482, .456, .433, .412, .391, .373, .357, .343, .330, .320, .311, .303, .300, .295, .292, .290, .290, .289, .289, .289, .293, .303, .323, .354])
L23 = np.array([-31.5, -27.2, -23.1, -19.3, -16.1, -13.1, -10.4, -8.2, -6.3, -4.6, -3.2, -2.1, -1.2, -.5, 0, .4, .5, 0, -2.7, -4.2, -1.2, 1.4, 2.3, 1.0, -2.3, -7.2, -11.2, -10.9, -3.5])
T23 = np.array([78.1, *T03[1:]])


def contour(phon, edition=2023):
    """Sound pressure level of the tones at F226 that are as loud as 1 kHz at `phon` dB."""
    p = np.asarray(phon, float)[..., None]
    if edition == 2003:
        A = 4.47e-3 * (10**(.025 * p) - 1.15) + (.4 * 10**((T03 + L03) / 10 - 9))**A03
        return 10 / A03 * np.log10(A) - L03 + 94
    r = .300
    A = (4e-10)**(r - A23) * (10**(.03 * p) - 10**.072) + 10**(A23 * (T23 + L23) / 10)
    return 10 / A23 * np.log10(A) - L23


def tones_need(f, reference, drop, edition=2023):
    """What single tones ask for: the gain in dB that keeps them in balance with 1 kHz when `reference` phon is played `drop` dB softer."""
    softer, ref = (contour(x, edition) - x for x in (reference - drop, reference))
    return np.interp(np.log(f), np.log(F226), softer - ref)


def phon(f, spl, edition=2023):
    """Loudness level of tones after ISO 226, carried on in straight lines below 0 and above 100 phon. `f`: (n,), `spl`: (n, levels)."""
    grid = np.arange(0, 101, 1.)
    table = contour(grid, edition)                                                          # (phon, F226)
    out = np.empty_like(spl)
    for i, hz in enumerate(f):
        y = np.array([np.interp(np.log(hz), np.log(F226), row) for row in table])           # from 12.5 kHz up as there
        out[i] = np.interp(spl[i], y, grid)
        for end, slope in ((0, 1 / (y[1] - y[0])), (-1, 1 / (y[-1] - y[-2]))):
            beyond = spl[i] < y[0] if end == 0 else spl[i] > y[-1]
            out[i][beyond] = grid[end] + (spl[i][beyond] - y[end]) * slope
    return out


LEVELS = np.arange(-20, 121, 2.)


def _follow_iso(tones, f):
    """For each band and each of LEVELS, the level that this model has to be given to hear a tone as loud as ISO 226:2023 says."""
    p = phon(f, np.tile(LEVELS, (len(f), 1)))
    k = np.arange(-10, 121, 2.)
    s = np.interp(np.clip(p, -10, 120), k, np.log(np.maximum(tones(np.full(len(k), 1000.), k), 1e-9)))
    out = np.empty_like(s)
    for i, hz in enumerate(f):
        y = np.log(np.maximum(tones(np.full(len(k), hz), k), 1e-9))
        keep = np.concatenate([[True], np.diff(np.maximum.accumulate(y)) > 1e-9])
        out[i] = np.interp(s[i], y[keep], k[keep])
        # Silence has no loudness to compare: there the map goes on as it was at the threshold.
        first = np.searchsorted(LEVELS, np.interp(np.log(hz), np.log(F226), T23))
        out[i, :first] = out[i, first] + LEVELS[:first] - LEVELS[first]
    return out


# ---- Moore, Glasberg and Baer ----------------------------------------------------------------------------------------------------
# From the free field, in front, to the eardrum; and through the middle ear. dB.
FE = np.array([20, 25, 31.5, 40, 50, 63, 80, 100, 125, 160, 200, 250, 315, 400, 500, 630, 750, 800, 1000, 1250, 1500, 1600, 2000, 2500, 3000, 3150, 4000, 5000, 6000, 6300, 8000, 9000, 10000, 11200, 12500, 14000, 15000, 16000])
OUTER = np.array([0, 0, 0, 0, 0, 0, 0, 0, .1, .3, .5, .9, 1.4, 1.6, 1.7, 2.5, 2.7, 2.6, 2.6, 3.2, 5.2, 6.6, 12.0, 16.8, 15.3, 15.2, 14.2, 10.7, 7.1, 6.4, 1.8, -.9, -1.6, 1.9, 4.9, 2.0, -2.0, 2.5])
MIDDLE = np.array([-39.6, -32.0, -25.85, -21.4, -18.5, -15.9, -14.1, -12.4, -11.0, -9.6, -8.3, -7.4, -6.2, -4.8, -3.8, -3.3, -2.9, -2.6, -2.6, -4.5, -5.4, -6.1, -8.5, -10.4, -7.3, -7.0, -6.6, -7.0, -9.2, -10.2, -12.2, -10.8, -10.1, -12.7, -15.0, -18.2, -23.8, -32.3])
C, ALPHA0, A0, THRESHOLD_DB = 0.046871, 0.2, 4.62, 2.31
# The exponent against the gain of the cochlea at low frequencies, dB.
GAIN_DB = np.array([-25, -20, -15, -10, -5, 0.])
ALPHA = np.array([.26692, .25016, .23679, .22228, .21055, .20000])

erb = lambda f: 24.673 * (.004368 * f + 1)
cam_of = lambda f: 21.366 * np.log10(.004368 * f + 1)
hz_of = lambda cam: (10**(cam / 21.366) - 1) / .004368
loge = lambda f, F, y: np.interp(np.log(f), np.log(F), y)


def ear_db(f):
    """Outer and middle ear."""
    return loge(f, FE, OUTER) + loge(f, FE, MIDDLE)


_K = 10**(THRESHOLD_DB / 10)
_P51_1K = 4000 / erb(1000.)


def _solve_a(alpha):
    """A follows from the rest: at the threshold every place is equally loud."""
    a, at = np.full_like(alpha, A0), (_K + A0)**ALPHA0 - A0**ALPHA0
    for _ in range(200):
        g = (_K + a)**alpha - a**alpha - at
        a = np.clip(a - g / (alpha * ((_K + a)**(alpha - 1) - a**(alpha - 1))), .5, 200)
    return a


class Moore:
    """`iso`: hears single tones as ISO 226:2023 has them; else as published.

    `cf`: steps between the places in the ear, `comp`: between the bands of the spectrum, both in ERB. `cam`, `fc`: the places. `f`: the bands.
    """

    def __init__(self, iso=True, cf=.25, comp=.125):
        self.step, self.cam, self.comp = cf, np.arange(1.75, 39 + 1e-9, cf), np.arange(cam_of(20), cam_of(15500), comp)
        self.fc, self.f, self.dcomp = hz_of(self.cam), hz_of(self.comp), comp
        self.ear, self.map = ear_db, None
        # Excitation of a tone at the threshold of hearing: 2.31 dB from 500 Hz up; below, what the ear lets through of the threshold in ISO 226.
        thr = np.where(self.fc >= 500, THRESHOLD_DB, np.maximum(THRESHOLD_DB, loge(self.fc, F226, T23) + ear_db(self.fc)))
        self.alpha = np.interp(THRESHOLD_DB - thr, GAIN_DB, ALPHA)
        self.g, self.thr, self.a = 10**((THRESHOLD_DB - thr) / 10), 10**(thr / 10), _solve_a(self.alpha)
        self.ear_power = 10**(ear_db(self.f) / 10)
        self.p = 4 * self.fc / erb(self.fc)
        g = (self.f[None] - self.fc[:, None]) / self.fc[:, None]
        self.up = np.where(g >= 0, (1 + self.p[:, None] * g) * np.exp(-self.p[:, None] * np.maximum(g, 0)), 0.)
        # Below a place: how far down the bands still count.
        self.below = [(np.count_nonzero(g[j] < 0), -g[j]) for j in range(len(self.fc))]

        if iso:
            self.map = _follow_iso(self.tones, self.f) - LEVELS

    def per_erb(self, power):
        """Level in one ERB around each band, dB."""
        n = power.shape[1]
        k, i = max(int(round(1 / self.dcomp)), 1), np.arange(n)
        c = np.concatenate([np.zeros((len(power), 1)), np.cumsum(power, 1)], 1)
        return 10 * np.log10(np.maximum(c[:, np.minimum(i + (k + 1) // 2, n)] - c[:, np.maximum(i - k // 2, 0)], 1e-12))

    def excitation(self, power):
        """`power`: (frames, bands) at the inner ear, 1 = 0 dB. The filters' lower side opens with the level."""
        out = power @ self.up.T
        tilt = np.clip(1 - .35 / _P51_1K * (self.per_erb(power) - 51), .02, None)
        for j, (m, g) in enumerate(self.below):
            if m:
                pg = tilt[:, :m] * (self.p[j] * g[:m])
                out[:, j] += np.einsum("ij,ij->i", (1 + pg) * np.exp(-pg), power[:, :m])
        return out

    def specific(self, E):
        """Sones per ERB of one ear, from the excitation."""
        mid = C * ((E * self.g + self.a)**self.alpha - self.a**self.alpha)
        n = np.where(E < self.thr, mid * (2 * E / (E + self.thr))**1.5, mid)
        return np.where(E > 1e10, C * (np.maximum(E, 1e10) / 1.04e6)**.5, n)

    def pattern(self, power):
        """`power`: (frames, bands) in the free field, 1 = 0 dB SPL. Sones per ERB at each place, both ears."""
        if self.map is not None:
            x = np.clip((self.per_erb(power) - LEVELS[0]) / 2, 0, len(LEVELS) - 1.001)
            i, k = x.astype(int), np.arange(len(self.f))
            power = power * 10**((self.map[k, i] + (x - i) * (self.map[k, i + 1] - self.map[k, i])) / 10)
        return 2 * self.specific(self.excitation(power * self.ear_power))

    def tones(self, f, spl):
        """Loudness in sones of single steady tones, as published."""
        f, spl = np.broadcast_arrays(np.atleast_1d(np.asarray(f, float)), np.asarray(spl, float))
        x, g = (spl + self.ear(f))[:, None], (f[:, None] - self.fc) / self.fc
        pg = self.p * np.abs(g) * np.where(g < 0, np.clip(1 - .35 / _P51_1K * (x - 51), .02, None), 1)
        return 2 * self.specific(10**(x / 10) * (1 + pg) * np.exp(-pg)).sum(1) * self.step


# ---- Zwicker ---------------------------------------------------------------------------------------------------------------------
FT = np.array([25, 31.5, 40, 50, 63, 80, 100, 125, 160, 200, 250, 315, 400, 500, 630, 800, 1000, 1250, 1600, 2000, 2500, 3150, 4000, 5000, 6300, 8000, 10000, 12500.])
_RAP = np.array([45, 55, 65, 71, 80, 90, 100, 120.])
_DLL = np.array([[-32, -24, -16, -10, -5, 0, -7, -3, 0, -2, 0], [-29, -22, -15, -10, -4, 0, -7, -2, 0, -2, 0], [-27, -19, -14, -9, -4, 0, -6, -2, 0, -2, 0], [-25, -17, -12, -9, -3, 0, -5, -2, 0, -2, 0],
                 [-23, -16, -11, -7, -3, 0, -4, -1, 0, -1, 0], [-20, -14, -10, -6, -3, 0, -4, -1, 0, -1, 0], [-18, -12, -9, -6, -2, 0, -3, -1, 0, -1, 0], [-15, -10, -8, -4, -2, 0, -3, -1, 0, -1, 0.]])
_LTQ = np.array([30, 18, 12, 8, 7, 6, 5, 4, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3.])
_AO = np.array([0, 0, 0, 0, 0, 0, 0, 0, 0, 0, -.5, -1.6, -3.2, -5.4, -5.6, -4, -1.5, 2, 5, 12])
_DCB = np.array([-.25, -.6, -.8, -.8, -.5, 0, .5, 1.1, 1.5, 1.7, 1.8, 1.8, 1.7, 1.6, 1.4, 1.2, .8, .5, 0, -.5])
_ZUP = np.array([.9, 1.8, 2.8, 3.5, 4.4, 5.4, 6.6, 7.9, 9.2, 10.6, 12.3, 13.8, 15.2, 16.7, 18.1, 19.3, 20.6, 21.8, 22.7, 23.6, 24.])
_RNS = np.array([21.5, 18, 15.1, 11.5, 9, 6.1, 4.4, 3.1, 2.13, 1.36, .82, .42, .30, .22, .15, .10, .035, 0])
_USL = np.array([[13, 8.2, 6.3, 5.5, 5.5, 5.5, 5.5, 5.5], [9, 7.5, 6, 5.1, 4.5, 4.5, 4.5, 4.5], [7.8, 6.7, 5.6, 4.9, 4.4, 3.9, 3.9, 3.9], [6.2, 5.4, 4.6, 4, 3.5, 3.2, 3.2, 3.2], [4.5, 3.8, 3.6, 3.2, 2.9, 2.7, 2.7, 2.7],
                 [3.7, 3, 2.8, 2.35, 2.2, 2.2, 2.2, 2.2], [2.9, 2.3, 2.1, 1.9, 1.8, 1.7, 1.7, 1.7], [2.4, 1.7, 1.5, 1.35, 1.3, 1.3, 1.3, 1.3], [1.95, 1.45, 1.3, 1.15, 1.1, 1.1, 1.1, 1.1],
                 [1.5, 1.2, .94, .86, .82, .82, .82, .82], [.72, .67, .64, .63, .62, .62, .62, .62], [.59, .53, .51, .5, .42, .42, .42, .42], [.4, .33, .26, .24, .22, .22, .22, .22],
                 [.27, .21, .2, .18, .17, .17, .17, .17], [.16, .15, .14, .12, .11, .11, .11, .11], [.12, .11, .1, .08, .08, .08, .08, .08], [.09, .08, .07, .06, .06, .06, .06, .05], [.06, .05, .03, .02, .02, .02, .02, .02]])
_ZMAP = None
BARK_DZ = .1
BARK = np.arange(1, 241) * BARK_DZ


def zwicker(thirds, iso=True):
    """`thirds`: (frames, 28) third-octave levels, dB SPL. Specific loudness, sones per Bark, at BARK, free field. `iso`: as for `Moore`."""
    L = np.atleast_2d(thirds)
    if iso:
        global _ZMAP
        if _ZMAP is None:
            _ZMAP = _follow_iso(zwicker_tones, FT)
        L = np.stack([np.interp(L[:, i], LEVELS, _ZMAP[i]) for i in range(28)], 1)
    row = np.array([np.argmax(lv[None] <= _RAP[:, None] - _DLL, 0) for lv in L[:, :11]])
    low = 10**((L[:, :11] + _DLL[row, np.arange(11)]) / 10)
    crit = np.stack([low[:, :6].sum(1), low[:, 6:9].sum(1), low[:, 9:].sum(1)], 1)
    lc = np.concatenate([10 * np.log10(np.maximum(crit, 1e-12)), L[:, 11:]], 1)
    le = lc - _AO
    s = .25
    main = .0635 * 10**(.025 * _LTQ) * ((1 - s + s * 10**(.1 * (le - _DCB - _LTQ)))**.25 - 1)
    main = np.where(le > _LTQ, np.maximum(main, 0), 0)
    k = .4 + .32 * main[:, 0]**.2
    main[:, 0] *= np.minimum(k, 1)
    main = np.concatenate([main, np.zeros((len(L), 1))], 1)
    # Up the scale in small steps: at a place the loudness is that of its own band, or what is left of the bands below, whichever is more. What is left
    # falls by a slope that depends on itself and on the band, and falls of different height never cross: so one pass does for all.
    band = np.searchsorted(_ZUP + 1e-4, BARK)
    out, n = np.zeros((len(L), len(BARK))), np.zeros(len(L))
    for i, b in enumerate(band):
        for _ in range(4):
            n = n - _USL[np.minimum(np.searchsorted(-_RNS, -n), 17), min(max(b - 1, 0), 7)] * BARK_DZ / 4
        n = np.maximum(n, main[:, min(b, 20)])
        out[:, i] = n
    return out


def zwicker_tones(f, spl):
    """Steady tones, as published, each in the third-octave band it falls into."""
    f, spl = np.broadcast_arrays(np.atleast_1d(np.asarray(f, float)), np.asarray(spl, float))
    L = np.full((len(f), 28), -60.)
    L[np.arange(len(f)), np.argmin(np.abs(np.log(f)[:, None] - np.log(FT)), 1)] = spl
    return zwicker(L, False).sum(1) * BARK_DZ


PUBLISHED = Moore(iso=False)


def level_of(model, f, sones, lo=-10., hi=130.):
    """The level at which tones at `f` have this loudness."""
    lo, hi = np.full(len(f), lo), np.full(len(f), hi)
    for _ in range(40):
        mid = (lo + hi) / 2
        up = model(f, mid) < sones
        lo, hi = np.where(up, mid, lo), np.where(up, hi, mid)
    return (lo + hi) / 2


if __name__ == "__main__":
    np.set_printoptions(precision=1, suppress=True, linewidth=200)
    print("1. The threshold of ISO 226, seen through outer and middle ear: the model wants one number from 500 Hz up (2.31 dB) and a smooth rise below")
    print("  ", (T23 + ear_db(F226)))
    print("2. ISO 226:2023 minus :2003, largest difference in dB at 20, 40, 60, 80 phon (up to 4 kHz the standard goes to 90 phon)")
    for p in (20, 40, 60, 80):
        d = contour(p, 2023) - contour(p, 2003)
        print(f"   {p} phon: {np.abs(d).max():.2f} at {F226[np.abs(d).argmax()]:g} Hz;  at 1 kHz the contour is {contour(p, 2023)[17]:.2f} / {contour(p, 2003)[17]:.2f} dB")
    print("3. Sones of a tone of 1 kHz at 40, 50, 60, 70, 80 dB (by definition 1 2 4 8 16)")
    s = np.array([40, 50, 60, 70, 80.])
    print("   moore  ", np.round(PUBLISHED.tones(np.full(5, 1000.), s), 2), " zwicker", np.round(zwicker_tones(np.full(5, 1000.), s), 2))
    print("4. Contours of the models minus ISO 226:2023, dB")
    f = F226[1:]
    print("   Hz      ", f.astype(int))
    for name, model in (("moore", PUBLISHED.tones), ("zwicker", zwicker_tones)):
        for p in (40, 60, 80):
            lv = level_of(model, f, model(np.array([1000.]), p)[0])
            e = lv - contour(p)[1:]
            print(f"   {name:8s}{p} ", e, f" rms {np.sqrt(np.mean(e**2)):.1f}")
    print("5. What matters here, the change of a contour with level: gain for tones, reference 80 phon, 20 and 40 dB down; model minus ISO 226:2023")
    for name, model in (("moore", PUBLISHED.tones), ("zwicker", zwicker_tones)):
        ref = level_of(model, f, model(np.array([1000.]), 80)[0]) - 80
        for d in (20, 40):
            need = level_of(model, f, model(np.array([1000.]), 80 - d)[0]) - (80 - d) - ref
            e = need - tones_need(f, 80, d)
            print(f"   {name:8s}{d} ", e, f" rms {np.sqrt(np.mean(e**2)):.1f}")
    print("6. The same with the level map (iso=True), tones sent through the whole model as music is")
    m = Moore()
    def through(f, spl):
        p = np.zeros((len(f), len(m.f)))
        p[np.arange(len(f)), np.argmin(np.abs(np.log(f)[:, None] - np.log(m.f)), 1)] = 10**(np.asarray(spl) / 10)
        return m.pattern(p).sum(1) * m.step
    def zthrough(f, spl):
        L = np.full((len(f), 28), -60.)
        L[np.arange(len(f)), np.argmin(np.abs(np.log(f)[:, None] - np.log(FT)), 1)] = spl
        return zwicker(L).sum(1) * BARK_DZ
    for name, model in (("moore", through), ("zwicker", zthrough)):
        ref = level_of(model, f, model(np.array([1000.]), 80)[0]) - 80
        for d in (20, 40):
            e = level_of(model, f, model(np.array([1000.]), 80 - d)[0]) - (80 - d) - ref - tones_need(f, 80, d)
            print(f"   {name:8s}{d} ", e, f" rms {np.sqrt(np.mean(e**2)):.1f}")
