# SPDX-License-Identifier: MIT
"""The gain curves that are compared: ours, the present shelves of dsp-tone, two shelves as in other programs, nothing. All analog, dB at `f`.

    python3 law.py        half a minute: the curve in figures, its phase, what it does to the BS.1770 loudness of music, how near the digital filters come
"""
import numpy as np

LOW_HZ, HIGH_HZ, ONCE, LOW, HIGH, HOLD_DB = 30., 8000., .2, .23, .09, 50.
sum_high = lambda once: 2 * (1 + once) + 2 * np.exp(-2 - once)     # absolute sum of the impulse response of upper(): 1 + once at the start, then
SUM_HIGH = sum_high(ONCE)                                          # exp(-u) (u - 2 - once), which sums to minus that and is negative up to u = 2 + once


def upper(lowpass, once=ONCE):
    """The upper way: two high-passes in a row, and a little of the first."""
    return (1 - lowpass)**2 + once * (1 - lowpass)


def boosts(drop, ceiling=0.):
    """Gains of the two parts against the plain signal. `ceiling`: dB above the reference volume that no sample may pass, whatever the signal."""
    d = min(max(drop, 0.), HOLD_DB)
    lo, hi = min(LOW * d, 10**(d / 20) - 1), HIGH * d          # the lowest tone is never louder than at the reference
    most, free = lo + SUM_HIGH * hi, 10**((d + ceiling) / 20) - 1
    part = min(1., free / most) if most > 0 else 1.
    return lo * part, hi * part


def whole(f, drop, ceiling=10.):
    """Level and phase, as a complex number."""
    lo, hi = boosts(drop, ceiling)
    s = 1j * np.asarray(f, float)
    return 1 + lo / (1 + s / LOW_HZ) + hi * upper(1 / (1 + s / HIGH_HZ))


def ours(f, drop, ceiling=10.):
    return 20 * np.log10(np.abs(whole(f, drop, ceiling)))


def _shelf(x, g, q):
    """Low shelf of R. Bristow-Johnson, x = s / corner; the high one is the same with 1/x."""
    a = 10**(g / 40)
    return a * (x * x + np.sqrt(a) / q * x + a) / (a * x * x + np.sqrt(a) / q * x + 1)


def shelves(f, drop):
    """Default LoudnessSpec of dsp-tone: low 110 Hz Q 0.4 +22 dB, high 10 kHz Q 0.7 +6 dB, in proportion, full at 40 dB of drop."""
    p, s = np.clip(drop / 40, 0, 1), 1j * np.asarray(f, float)
    return 20 * np.log10(np.abs(_shelf(s / 110, 22 * p, .4) * _shelf(10000 / s, 6 * p, .7)))


def practice(f, drop):
    """What CamillaDSP documents as "the same as the one implemented by the RME ADI-2 DAC FS": below 70 Hz and above 3.5 kHz, 10 dB each at 20 dB of drop
    and further down. Our own shelves of 12 dB per octave, Q 0.7: the documents, not the program, were read."""
    g, s = 10 * np.clip(drop / 20, 0, 1), 1j * np.asarray(f, float)
    return 20 * np.log10(np.abs(_shelf(s / 70, g, .7) * _shelf(3500 / s, g, .7)))


def nothing(f, drop):
    return np.zeros(len(f))


def one_pole(hz, rate, fit=(.059, .105, .008)):
    """Low-pass y = b0 x + b1 x[-1] + p y[-1], b0 + b1 = 1 - p, all three >= 0, so its impulse response is positive and sums to 1.
    SOURCE: own | the three corrections in w are fitted below, so that `ours` is within 0.35 dB of the analog curve to 20 kHz at 44.1 kHz."""
    w = 2 * np.pi * hz / rate
    p = np.exp(-w * (1 + fit[0] * w * w))
    b1 = (1 - p) * np.clip(.5 - fit[1] * w + fit[2] * w * w, 0, .5)
    return 1 - p - b1, b1, p


def digital(f, drop, rate, ceiling=10., **fit):
    """`ours` as the program makes it at a sample rate."""
    z = np.exp(-2j * np.pi * np.asarray(f, float) / rate)
    lp = [(b0 + b1 * z) / (1 - p * z) for b0, b1, p in (one_pole(LOW_HZ, rate, **fit), one_pole(HIGH_HZ, rate, **fit))]
    lo, hi = boosts(drop, ceiling)
    return 20 * np.log10(np.abs(1 + lo * lp[0] + hi * upper(lp[1])))


if __name__ == "__main__":
    import balance, kinds
    from scipy.optimize import differential_evolution
    np.set_printoptions(precision=1, suppress=True, linewidth=200, floatmode='fixed')
    at = np.array([20, 30, 50, 80, 100, 200, 300, 500, 1000, 2000, 3000, 4000, 6000, 8000, 10000, 16000.])
    print("gain in dB, with headroom, and at the end the gains of the two ways\n          ", at.astype(int))
    for d in (5, 10, 20, 30, 40, 50):
        print(f"{d:3d} dB down", ours(at, d), np.array(boosts(d, 10.)))
    print("with the reference at the ceiling")
    for d in (5, 10, 15, 20):
        print(f"{d:3d} dB down", ours(at, d, 0.), np.array(boosts(d, 0.)))
    ds = np.arange(.05, 50, .05)
    all_in = np.array([20 * np.log10(1 + boosts(d, 99.)[0] + SUM_HIGH * boosts(d, 99.)[1]) - d for d in ds])
    print(f"the worst signal there is, with headroom: {all_in.max():.1f} dB over the reference, {ds[all_in.argmax()]:.1f} dB down, and under it from {ds[all_in > 0].max():.1f} dB down")
    f = np.geomspace(20, 20000, 600)
    phase = np.array([np.degrees(np.unwrap(np.angle(whole(f, d)))) for d in np.arange(0, 50.1, 1)])
    step = np.abs(np.diff(phase, axis=0))
    for d in (10, 20, 40):
        print(f"phase {d} dB down: at most {np.abs(phase[d]).max():.0f} degrees, at {f[np.abs(phase[d]).argmax()]:.0f} Hz; from 150 Hz to 4 kHz {np.abs(phase[d][(f > 150) & (f < 4000)]).max():.0f}")
    # A tone's frequency while the phase moves: the steepest moment of the ramp of 100 ms is 630/256 of its mean.
    print(f"one dB of volume turns it by at most {step.max():.1f} degrees, which shifts a tone by {step.max() / 360 / .1 * 630 / 256:.2f} Hz for a moment; 40 dB at once {np.abs(phase[40]).max() / 360 / .1 * 630 / 256:.1f} Hz")
    rise = []
    for kind in kinds.SPECTRA:
        x = kinds.make(kind, 31)
        X, hz = np.fft.rfft(x), np.fft.rfftfreq(len(x), 1 / balance.FS) + 1e-3
        rise.append([balance.level(np.fft.irfft(X * whole(hz, d), len(x))) - balance.level(x) for d in (10, 20, 30, 40)])
    print("BS.1770 loudness over that of the plain volume, 10 20 30 40 dB down: mean", np.mean(rise, 0), " most", np.max(rise, 0))
    RATES = (32000, 44100, 48000, 88200, 96000, 176400, 705600)
    f = np.geomspace(20, 20000, 300)
    off = lambda q, r: max(np.abs(digital(f, d, r, 99., fit=q) - ours(f, d, 99.))[f < min(20000, .45 * r)].max() for d in (10, 20, 30, 40, 50))
    cost = lambda q: max(off(q, r) for r in RATES[1:]) + .05 * sum(off(q, r) for r in RATES)
    for seed in (1, 2):
        r = differential_evolution(cost, [(0, .3), (0, .4), (-.1, .2)], seed=seed, maxiter=25, popsize=8, tol=1e-5)
        print(f"fit of the digital filters, start {seed}: {r.x[0]:.3f} {r.x[1]:.3f} {r.x[2]:.3f}, cost {r.fun:.3f}; as used {cost((.059, .105, .008)):.3f}")
    print("largest distance from the analog curve, dB, at", *(f"{r}: {off((.059, .105, .008), r):.2f}" for r in RATES))
