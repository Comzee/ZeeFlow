# SPDX-License-Identifier: MIT
"""Three rough models of what music hides, each taking music and noise apart and giving noise over mask in dB, by time and band.

    bark(music, noise, fs)       FFT frames of 21 ms, Bark bands, spreading that depends on the level. For tuning.
    gammatone(music, noise, fs)  filters in the time domain and the ear's temporal window, 1 ms steps. HELD OUT: never used to choose a constant.
    plain(noise, fs)             noise in bands of the ear in dBFS, no masking at all
The third view of masking is the one in the shaper itself (follow.py).

Levels: a sine at 0 dBFS is `spl` dB SPL. 105 is a loud system: a modern master at -10 LUFS would play at 95 dB. Most listen 10 to 25 dB lower.
"""
import numpy as np
from scipy.signal import resample_poly

# SOURCE: research | ISO 389-7:2005 Table 1, as given in docs/research/dsp/05-psychoacoustics-audibility/hearing-limits-and-ultrasound.md section 1; the
#         points between are from ISO 226:2003 (threshold column). 20 kHz: Ashihara 2006, same page, section 3 (thresholds from 75 dB up, most above 90)
THRESHOLD = np.array([[20, 78.5], [31.5, 59.5], [50, 44.0], [80, 31.5], [100, 26.5], [125, 22.1], [160, 17.9], [200, 14.4], [250, 11.4], [315, 8.6],
                      [400, 6.2], [500, 4.4], [630, 3.0], [800, 2.2], [1000, 2.4], [1250, 3.5], [1600, 1.7], [2000, -1.3], [2500, -4.2], [3000, -5.8],
                      [4000, -5.4], [5000, -1.5], [6000, 4.3], [8000, 12.6], [10000, 13.9], [12500, 12.3], [14000, 18.4], [16000, 40.2], [18000, 73.2],
                      [20000, 90.0]])


def threshold(hz):
    return np.interp(np.log(np.maximum(hz, 20)), np.log(THRESHOLD[:, 0]), THRESHOLD[:, 1])


# SOURCE: public | B. R. Glasberg, B. C. J. Moore, "Derivation of auditory filter shapes from notched-noise data", Hearing Research 47, 1990
cam = lambda hz: 21.4 * np.log10(4.37e-3 * np.asarray(hz, float) + 1)
hz_of_cam = lambda c: (10 ** (np.asarray(c, float) / 21.4) - 1) / 4.37e-3
erb = lambda hz: 24.7 * (4.37e-3 * np.asarray(hz, float) + 1)
db = lambda p: 10 * np.log10(np.maximum(p, 1e-40))


# What the ear loses above 14 kHz it loses ahead of its filters: a tone at 17 kHz is not heard through the filter at 16. Without this a tone right
# at the threshold reads up to 20 dB above it from 15 kHz on. `strict` leaves it out: the view of somebody who hears higher than the median.
TOP = 14000.
lost = lambda hz, strict: np.where(strict, 1, 10 ** ((threshold(TOP) - np.maximum(threshold(np.maximum(hz, TOP)), threshold(TOP))) / 10))
floor = lambda hz, strict: threshold(hz) if strict else threshold(np.minimum(hz, TOP))


def to_48k(x, fs):
    """Everything above 21 kHz is out of hearing: the models run at 44.1 or 48 kHz."""
    m = fs // 44100 if fs % 11025 == 0 else fs // 48000
    return (x, fs) if m == 1 else (resample_poly(x, 1, m, axis=-1, window=('kaiser', 14.)), fs // m)


def bark(music, noise, fs, spl=105., hop=256, known=None, n=1024, strict=False):
    """In the manner of the FFT ear model of Recommendation ITU-R BS.1387 (public text), written from its description: own code, quarter-Bark bands,
    27 dB per Bark downward, 24 + 230/f - 0.2 L upward, powers added with exponent 0.4, forward masking of 8 to 30 ms, offset 3 to 6 dB. Two
    changes: the threshold is ISO's, and pure tones hide 12 dB less noise than noise does (offset by the flatness of the spectrum in each band).
    `known`: a list that keeps the music's mask for the next noise. `n`: samples in a frame; 256 sees the gaps between drum strokes."""
    rate = fs
    noise, fs = to_48k(noise, rate)
    w = np.hanning(n + 1)[:n]
    f = np.fft.rfftfreq(n, 1 / fs)
    z = lambda hz: 7 * np.arcsinh(np.asarray(hz) / 650)
    edges = np.arange(z(80), z(min(18000, fs / 2)), .25)
    centre = 650 * np.sinh((edges + .125) / 7)
    low, high = 650 * np.sinh(edges / 7), 650 * np.sinh((edges + .25) / 7)
    half = fs / n / 2
    share = np.clip(np.minimum(f[None] + half, high[:, None]) - np.maximum(f[None] - half, low[:, None]), 0, None) / (2 * half) * lost(f, strict)
    frames = lambda x: np.lib.stride_tricks.sliding_window_view(x, n)[::hop]
    scale = 10 ** (spl / 10) * 2 * 2 / (w.sum() ** 2) * (w.sum() ** 2 / n / np.sum(w ** 2))  # power, a sine of 1 is `spl`
    # Noise and mask over one Bark, so that a lone tone counts whole wherever it lies between the bands.
    over = lambda x: sum(np.pad(x, ((0, 0), (2, 1)))[:, i:i + x.shape[1]] for i in range(4))
    Bn = over((np.abs(np.fft.rfft(frames(noise) * w)) ** 2 * scale) @ share.T + 1e-12)
    times = (np.arange(len(Bn)) * hop + n / 2) / fs
    if known:
        return db(Bn) - known[0], centre, times
    Pm = np.abs(np.fft.rfft(frames(to_48k(music, rate)[0]) * w)) ** 2 * scale
    Bm = Pm @ share.T + 1e-9
    # Tonal or not: geometric over arithmetic mean, over two Bark around
    wide = np.array([(np.abs(z(f) - c) < 1) for c in edges + .125], float)
    wide /= np.maximum(wide.sum(1, keepdims=True), 1)
    flat = np.exp(np.log(Pm + 1e-9) @ wide.T) / (Pm @ wide.T + 1e-9)
    tonal = np.clip(db(flat) / -25, 0, 1)
    L = db(Bm)
    k = np.arange(len(edges))
    d = (k[None] - k[:, None]) * .25  # to band [col] from band [row]
    E = np.zeros_like(Bm)
    up = np.clip(24 + 230 / centre - .2 * L, 5, 60)
    for j in range(len(k)):
        att = np.where(d[j][None] < 0, 27 * -d[j][None], up[:, j:j + 1] * d[j][None])
        E += (Bm[:, j:j + 1] * 10 ** (-att / 10)) ** .4
    norm = sum(10 ** (-(27 * -x if x < 0 else 20 * x) / 10 * .4) for x in np.arange(-8, 8.1, .25))
    E = (E / norm) ** (1 / .4)
    tau = .008 + 100 / centre * .022
    keep = np.exp(-hop / fs / np.minimum(tau, .03))
    for t in range(1, len(E)):
        E[t] = np.maximum(E[t], keep * E[t - 1])
    offset = np.where(edges + .125 <= 12, 3, .25 * (edges + .125)) + 12 * tonal
    mask = db(over(E * 10 ** (-offset / 10)) + 10 ** (floor(centre, strict) / 10))
    if known is not None:
        known.append(mask)
    return db(Bn) - mask, centre, times


def gammatone(music, noise, fs, spl=105., known=None, strict=False):
    """Fourth-order gammatone filters, half a band apart, then the temporal window of the ear, then 1 ms steps.

    A steady output (a tone) hides noise 20 dB below it, a fluctuating one (noise) 6 dB: read off the output's own fluctuation.
    `known`: as above."""
    # SOURCE: public | gammatone: R. D. Patterson et al. 1987, bandwidth 1.019 ERB; recursive form: four equal complex one-pole filters (common)
    # SOURCE: public | temporal window: A. J. Oxenham, B. C. J. Moore, "Modeling the additivity of nonsimultaneous masking", Hearing Research 80, 1994:
    #         after the sound two decays, 4.6 ms and, 20 to 30 dB down, 16.6 ms; before it 3.5 ms. As remembered, the originals were not at hand
    rate = fs
    noise, fs = to_48k(noise, rate)
    music = None if known else to_48k(music, rate)[0]
    step = fs // 1000
    centres = hz_of_cam(np.arange(cam(100), cam(min(18000, fs / 2 - 1500)), .5))
    t = np.arange(int(.12 * fs / step)) * step / fs
    after = (1 - .003) * np.exp(-t / .0046) + .003 * np.exp(-t / .0166)
    before = np.exp(-np.arange(1, int(.02 * fs / step)) * step / fs / .0035)
    window = np.concatenate([before[::-1], after])
    window /= window.sum()
    scale = 10 ** (spl / 10)
    def through(x, c):
        # The filter in the frequency domain, down to -86 dB, and its output's envelope at only as many points as it needs.
        n = len(x) // step * step
        count, width = n // step, 1.019 * erb(c)
        X = spectrum(x, n + 100 * step)
        many = count + 100
        around = np.arange(max(1, int((c - 12 * width) / fs * n)), min(len(X), int((c + 12 * width) / fs * (n + 100 * step))))
        q = int(np.ceil(len(around) / many)) + 1
        y = np.zeros(many * q, complex)
        middle = int(round(c / fs * (n + 100 * step)))
        y[(around - middle) % len(y)] = X[around] / (1 + 1j * (around / (n + 100 * step) * fs - c) / width) ** 4
        e = np.abs(np.fft.ifft(y) * len(y) * 2 / (n + 100 * step)) ** 2  # a sine of 1 gives 1
        return e.reshape(many, q).mean(1)[:count] * scale

    last = {}

    def spectrum(x, n):
        if last.get('of') is not x:
            last.update(of=x, X=np.fft.rfft(x, n) * np.sqrt(lost(np.fft.rfftfreq(n, 1 / fs), strict)))
        return last['X']

    late = lambda e: np.convolve(e, window)[len(before):][:len(e)]
    if not known:
        masks = []
        for c in centres:
            e = through(music, c)
            long = np.ones(50) / 50
            mean = np.convolve(e, long, 'same')
            swing = np.sqrt(np.maximum(np.convolve(e ** 2, long, 'same') / np.maximum(mean, 1e-30) ** 2 - 1, 0))
            ratio = 6 + 14 * (1 - np.clip(swing / .5, 0, 1))
            masks.append(db(late(e) * 10 ** (-ratio / 10) + 10 ** (floor(c, strict) / 10)))
        if known is None:
            known = []
        known.append(np.array(masks))
    heard = np.array([db(late(through(noise, c))) for c in centres])
    return (heard - known[0]).T, centres, np.arange(heard.shape[1]) * step / fs


def plain(noise, fs):
    """Mean power of noise in bands one ear-filter wide, dBFS (a full-scale sine is 0)."""
    edges = hz_of_cam(np.arange(2, cam(min(fs / 2, 20000)), 1.))
    P = np.abs(np.fft.rfft(noise)) ** 2 * 2 / len(noise) ** 2 * 2
    f = np.fft.rfftfreq(len(noise), 1 / fs)
    return np.array([db(P[(f >= a) & (f < b)].sum()) for a, b in zip(edges, edges[1:])]), (edges[1:] + edges[:-1]) / 2


def verdict(nmr, centres, percentile=99):
    """Over time: the worst band, and the sum over bands one ear-filter wide, at a percentile of the moments and on average (dB of the mean power)."""
    each = 10 ** (nmr / 10) * np.gradient(cam(centres))
    total = db(each.sum(1))
    worst = nmr.max(1)
    return dict(worst=np.percentile(worst, percentile), sum=np.percentile(total, percentile), worst_mean=worst.mean(), sum_mean=total.mean())


def self_test():
    """The rulers against figures one can work out."""
    fs, n = 48000, 96000
    t, rng = np.arange(n) / fs, np.random.default_rng(1)
    for name, model in (('bark', bark), ('gammatone', gammatone)):
        silence = np.zeros(n)
        at = []
        for hz in (500, 1000, 3000, 8000, 12500, 15000, 16000, 17000, 18000):  # a sine right at the threshold in silence must read near 0
            tone = 10 ** ((threshold(hz) - 105) / 20) * np.sin(2 * np.pi * hz * t)
            v, c, _ = model(silence + 1e-12 * rng.normal(size=n), tone, fs)
            at.append(np.median(v.max(1)))
        big = np.sin(2 * np.pi * 1000 * t) * .1  # noise 60 dB under a tone at 85 dB SPL: 1 kHz hidden, 12.5 kHz heard as in silence
        v, c, _ = model(big, 1e-4 * rng.normal(size=n), fs)
        m = np.median(v, 0)
        print('%-10s tones at threshold read %s dB (should be 0); noise under a 1 kHz tone: at the tone %.0f, at 8 kHz %.0f dB'
              % (name, ' '.join('%.1f' % a for a in at), m[np.argmin(abs(c - 1000))], m[np.argmin(abs(c - 8000))]))
        floor, _, _ = model(silence, np.zeros(n), fs)
        print('%-10s with no noise at all: %.0f dB' % ('', np.max(floor)))


if __name__ == '__main__':
    self_test()
