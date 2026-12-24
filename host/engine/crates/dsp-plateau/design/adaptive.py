#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""The filters that listen: a slow, plain model, and the figures behind the constants of src/adaptive.rs.   python3 adaptive.py   (needs numpy, scipy)

Recording converters are modelled by the filter before their last halving of the rate, built to datasheet numbers: TI PCM4222 (half-band), AKM AK5578 (stop
at 0.58 of the file's rate, and its slow setting) and AK5397 (the same stop in minimum phase), as listed by Sautium, HQPlayer atlas, method page (CC BY 4.0),
https://sautium.net/hqplayer/atlas/method/ . They are models, not the converters."""
import numpy as np
from scipy import signal

FS, UP = 44100, 4
PROBE, TOP_FROM, HOLD, OPEN_STOP = 65, .90, .02, 1.08
OPEN_BELOW, CLEAN_ABOVE, QUIET = .01, .1, 1e-14
#          length, beta, spread, cut
PLATEAU = (180, 28.8292, 3.47834, .8798396)
STEEP = (180, 25.4533, 1.22736, .8800381)
PLATEAU_FAST = (90, 29.0842, 3.50822, .7247040)
db = lambda p: 10 * np.log10(p + 1e-40)
rng = np.random.default_rng(1)


def taps(shape, up=UP):
    length, beta, spread, cut = shape
    k = np.arange(-length * up // 2, length * up // 2 + 1) / up
    h = np.sinc(cut * k) * np.cos(np.pi * spread * k / length) * np.kaiser(len(k), beta)
    return h * up / h.sum()


def opened(shape):
    length, beta, spread, _ = shape
    return (*shape[:3], OPEN_STOP - (spread + 2 * np.hypot(1, beta / np.pi)) / length)


def probes(top_from=TOP_FROM):
    k = np.arange(PROBE) - PROBE // 2
    band = lambda a, b: (b * np.sinc(b * k) - a * np.sinc(a * k)) * np.kaiser(PROBE + 2, 12.)[1:-1]
    return [p / np.sqrt(np.sum(p ** 2)) for p in (band(.74, .86), band(top_from, 1.))]


def openness(x, rate=FS, length=180, top_from=TOP_FROM):
    """How far the filter opens, one value for each source sample as it arrives."""
    a, b = (np.convolve(x, p)[:len(x)] ** 2 for p in probes(top_from))
    keep, raw, ea, eb = np.exp(-1 / (HOLD * rate)), np.zeros(len(x)), 0., 0.
    for i in range(len(x)):
        ea, eb = max(a[i], ea * keep), max(b[i], eb * keep)
        raw[i] = np.clip((CLEAN_ABOVE * ea - eb) / ((CLEAN_ABOVE - OPEN_BELOW) * ea), 0, 1) if ea > QUIET else 0
    fade = length // 8
    low = np.lib.stride_tricks.sliding_window_view(np.r_[np.zeros(fade - 1), raw], fade).min(axis=1)
    w = np.sin(np.pi * (np.arange(fade) + .5) / fade) ** 2
    return np.convolve(low, w / w.sum())[:len(x)]


def play(x, shape, mode, rate=FS):
    half = shape[0] // 2
    x = np.r_[x, np.zeros(half)]
    z = np.zeros(len(x) * UP)
    z[::UP] = x
    run = lambda s: signal.fftconvolve(z, taps(s))[half * UP:len(z)]
    clean, wide = run(shape), run(opened(shape))
    g = {'clean': 0, 'open': 1}.get(mode)
    if g is None:
        g = np.repeat(openness(x, rate, shape[0]), UP)[half * UP:]
    return clean + g * (wide - clean)


def minimum(h):
    m = 1 << 17
    c = np.fft.irfft(np.log(np.abs(np.fft.rfft(h, m)) + 1e-7), m)
    c[1:m // 2] *= 2
    c[m // 2 + 1:] = 0
    return np.fft.irfft(np.exp(np.fft.rfft(c)), m)[:len(h)]


def converters():
    """Filters at twice the file's rate."""
    remez = lambda n, a, b, w: signal.remez(n, [0, a, b, 1.], [1, 0], weight=[1, w], fs=2., maxiter=200)
    half = np.zeros(131)
    half[::2] = signal.remez(66, [0, 2 * .4535], [1], fs=2., maxiter=200) / 2
    half[65] = .5
    return {'half-band': half, 'stop at 0.58': remez(63, .46, .5813, 66.), 'slow': remez(17, .26, .7604, 660.),
            'minimum': minimum(remez(69, .4531, .5827, 260.))}


def record(h, x4):
    x2 = signal.resample_poly(x4, 1, 2, window=('kaiser', 14.))
    return signal.fftconvolve(x2, h)[(len(h) - 1) // 2:][:len(x2)][::2]


def noise(slope, seconds, rate=FS):
    """Falls by 1.5 dB per kHz to 14 kHz, by `slope` above."""
    n = int(seconds * rate * 4)
    f = np.fft.rfftfreq(n, 1 / (rate * 4)) / 1000
    level = np.where(f < 14, -1.5 * f, -21 - slope * (f - 14))
    x = np.fft.irfft(np.fft.rfft(rng.standard_normal(n)) * 10 ** (np.maximum(level, -160) / 20), n)
    return x / np.std(x) * .1


def tone_level(y, hz, rate):
    y = y[len(y) // 4:3 * len(y) // 4]
    w = np.kaiser(len(y), 40)
    return 20 * np.log10(np.abs(np.sum(y * w * np.exp(-2j * np.pi * hz / rate * np.arange(len(y))))) * 2 / w.sum() + 1e-15)


def main():
    models = converters()
    for name, shape in (('tidy-plateau', PLATEAU), ('tidy-steep', STEEP)):
        at = np.array([18000, 19000, 19500, 20000, 20500, 21000])
        for state, s in (('clean', shape), ('open', opened(shape))):
            h = taps(s) / UP
            level = [20 * np.log10(abs(h @ np.cos(2 * np.pi * hz / FS / UP * (np.arange(len(h)) - len(h) // 2)))) for hz in at]
            print(f'{name} {state}, dB at 18, 19, 19.5, 20, 20.5, 21 kHz: {np.round(level, 2)}')

    print('\n1. Music falling by s dB/kHz into Nyquist. r: top band against reference band, dB per hertz. Folded sound left / music lost, dB of the music from 16 kHz up')
    f = np.linspace(10, 22050, 4409)
    turn = np.exp(-2j * np.pi * np.outer(f / FS, np.arange(PROBE)))
    heard = [np.abs(turn @ p) ** 2 for p in probes()]
    gain = lambda h, at: np.abs(np.exp(-1j * np.pi * np.outer(at, np.arange(len(h)))) @ h)
    states = [np.abs(np.cos(2 * np.pi * np.outer(f / FS / UP, np.arange(len(h)) - len(h) // 2)) @ h) for h in (taps(PLATEAU) / UP, taps(opened(PLATEAU)) / UP)]
    h = models['stop at 0.58']
    own, folded = gain(h, f / FS) ** 2, gain(h, 1 - f / FS) ** 2
    print('   s   r      clean          open           better by, dB, if folded sound counts 20 / 30 dB more: open above 0')
    for s in (0, 1, 2, 3, 4, 5, 6, 8):
        a, b = 10 ** (-s * (f - 16000) / 1e4) * own, 10 ** (-s * (FS - f - 16000) / 1e4) * folded
        r = [np.sum(((a + b) * p)[f > 14000]) for p in heard]
        top = f >= 16000
        pairs = [(np.sum((b * g ** 2)[top]) / np.sum(a[top]), np.sum((a * (1 - g) ** 2)[top]) / np.sum(a[top])) for g in states]
        cost = [[db(lost + w * left) for left, lost in pairs] for w in (100, 1000)]
        print(f'   {s} {db(r[1] / r[0]):6.1f}  ' + '  '.join(f'{db(left):6.1f} / {db(lost):5.1f}' for left, lost in pairs) + '  ' + ' / '.join(f'{c - o:5.1f}' for c, o in cost))

    print('\n2. Mean opening for noise with these slopes')
    slopes = (0, 1, 2, 3, 4, 5, 6, 8)
    print('   s           ', *(f'{s:5d}' for s in slopes))
    for name, h in models.items():
        print(f'   {name:13s}', *(f'{openness(record(h, noise(s, .6)))[6000:].mean():5.2f}' for s in slopes))

    print('\n3. A tone of 1500 Hz with partials that fall by s dB/kHz above 14 kHz, through "stop at 0.58". Level against the file, dB, of the real 19.5 kHz partial /'
          '\n   the partials of 24.0 and 22.5 kHz, folded to 20.1 / 21.6 kHz')
    t = np.arange(FS * UP) / (FS * UP)
    for s in (1, 4, 6, 8):
        x = record(models['stop at 0.58'], sum(10 ** ((-1.2 * k - max(0, 1.5 * k - 14) * s) / 20) * np.sin(2 * np.pi * 1500 * k * t + k * k) for k in range(1, 19)) * .1)
        for name, shape in (('tidy-plateau', PLATEAU), ('tidy-steep', STEEP)):
            print(f'   s={s} {name:12s} opening {openness(x)[8000:].mean():.2f}: ' + ' | '.join(
                f'{mode} ' + ' / '.join(f'{tone_level(play(x, shape, mode), hz, FS * UP) - tone_level(x, hz, FS):6.1f}' for hz in (19500, 20100, 21600)) for mode in ('clean', 'open', 'adaptive')))

    print('\n4. Source samples from the arrival of a click over treble until the opening is 0 (the filter\'s middle comes after length / 2), and until it is back at 0.5')
    for rate, length in ((44100, 180), (88200, 90)):
        for a in (.03, .8):
            x = .003 * np.sin(2 * np.pi * .39 * np.arange(rate))
            x[rate // 2] += a
            g = openness(x, rate, length)[rate // 2:]
            shut = np.argmax(g <= 0)
            back = shut + np.argmax(g[shut:] > .5)
            print(f'   {rate} Hz, length / 2 = {length // 2}, click {a}: {shut}, {back} ({back / rate * 1e3:.0f} ms)')

    print('\n5. Lower edge of the top band: opening for a folded tone as strong as the treble / 10 dB weaker, at 19.5, 20.1, 20.6, 21.6 kHz')
    t = np.arange(12000) / FS
    for edge in (.87, .90, .93):
        print(f'   {edge:.2f}: ' + '  '.join(' / '.join(f'{openness(.003 * np.sin(2 * np.pi * .4 * FS * t) + .003 * 10 ** (d / 20) * np.sin(2 * np.pi * hz * t), top_from=edge)[4000:].mean():.2f}' for d in (0, -10)) for hz in (19500, 20100, 20600, 21600)))

    print('\n6. A lone tone, as in a measuring sweep: opening, and level, dB; in brackets what the clean state does')
    for hz in (17000, 18149, 18500, 19034, 19500, 20000):
        x = .5 * np.sin(2 * np.pi * hz * t)
        print(f'   {hz} Hz: {openness(x)[4000:8000].mean():.2f}, {tone_level(play(x, PLATEAU, "adaptive"), hz, FS * UP) + 6.02:.2f} ({tone_level(play(x, PLATEAU, "clean"), hz, FS * UP) + 6.02:.2f})')

    print('\n7. 192 kHz source, music falling 1.2 dB/kHz, with and without converter noise that rises from 60 kHz: mean opening')
    f = np.fft.rfftfreq(96000, 1 / 192000) / 1000
    for label, level in (('with', np.maximum(-1.2 * f, -75 + .5 * np.maximum(0, f - 60))), ('without', np.maximum(-1.2 * f, -150))):
        x = np.fft.irfft(np.fft.rfft(rng.standard_normal(96000)) * 10 ** (level / 20), 96000)
        print(f'   {label}: {openness(x * .1 / np.std(x), 192000, PLATEAU_FAST[0])[6000:-200].mean():.2f}')


if __name__ == '__main__':
    main()
