# SPDX-License-Identifier: MIT
"""The ruler faint.py designs with: how far the ringing of a filter lies below what the keenest listener could hear.

  python3 -I ear.py            checks the ruler on things whose answer is known (a second)

A click of one full-scale sample goes in: the worst a filter can get, its spectrum is flat to half the rate. Looked at is only what
the filter CHANGES: E(f) = H(f) - exp(i p(f)), with p the phase of H up to 20 kHz and from there on the delay that 20 kHz has. So E is
nothing where the filter passes all, and the lost treble with its ringing where it does not. E passes a weight a(f) = 1 / threshold and
is squared; every moment is discounted by what the click itself hides there; the sum over time is compared with a tone at threshold for
0.2 s, the time over which hearing adds up energy. 0 dB = just heard. `before` and `after`: only what is more than 0.4 ms from the click.
"""
import numpy as np

FULL_SCALE = 110.0      # dB SPL of a full-scale sine: very loud
KEEN = 20.0             # dB below the median: the most sensitive 1 to 2 of 100 listeners
INTEGRATE = 0.2         # s
# SOURCE: public | ISO 389-7:2005, Table 1, through docs/research/dsp/05-psychoacoustics-audibility/hearing-limits-and-ultrasound.md section 1
MEDIAN = [(3000, -5.8), (4000, -5.4), (6000, 4.3), (8000, 12.6), (10000, 13.9), (12500, 12.3), (14000, 18.4), (16000, 40.2), (18000, 73.2)]
# SOURCE: public | above 18 kHz the LOWEST thresholds anybody had: over 75 dB SPL above 20 kHz, over 88 at 24 kHz, 3 ears of 32 at 28 kHz up
# to 110 dB, none at 30 (Ashihara et al. 2006, Ashihara 2007, same page, section 3). 100 dB per 10 kHz beyond is a guess; nothing hangs on it
LOWEST = [(20000, 73.0), (21000, 76.0), (22000, 80.0), (24000, 88.0), (28000, 105.0), (30000, 115.0), (40000, 215.0)]

def threshold(f, keen=KEEN):
    """dB SPL. For any f the lowest threshold from there upwards, so nothing gains by a dip, smoothed over 300 Hz."""
    k = np.array([(hz, db - keen) for hz, db in MEDIAN] + LOWEST)
    k[:, 1] = np.minimum.accumulate(k[::-1, 1])[::-1]
    g = np.arange(-20000, 120001, 25.0)
    t = np.interp(np.abs(g), k[:, 0], k[:, 1]); t[np.abs(g) > 40000] = 215.0
    w = np.exp(-0.5 * (np.arange(-60, 61) * 25 / 300.0) ** 2)
    return np.interp(np.abs(f), g[60:-60], np.convolve(t, w / w.sum(), "valid"))      # "same" would let the ends sink: to the ear a sound at 130 kHz

def hidden(ms):
    """dB by which the click itself raises the threshold, `ms` after it (negative: before)."""
    ms = np.asarray(ms, float); b = np.maximum(-ms, 1e-9); a = np.maximum(ms, 1e-9)
    # SOURCE: public | Feth and O'Malley 1977, fig. 3: a click before a louder one is heard at -12 dB 1 ms ahead, -22 at 1.5, -29 at 2,
    # -33 at 2.5, -34 to -45 at 5 (temporal-resolution-and-masking.md section 5). Against the last, taken as quiet: 28, 18, 11, 7, 0
    before = np.interp(b, [0, 0.4, 1, 1.5, 2, 2.5, 3.5, 5], [40, 40, 28, 18, 11, 7, 2.5, 0])
    # SOURCE: common | masking after a sound falls with the logarithm of time and ends near 200 ms (Jesteadt, Bacon and Lehman 1982); from
    # the same 40 dB as before the click
    after = 40 * np.clip(1 - np.log10(np.maximum(a, 1)) / np.log10(200), 0, 1)
    return np.where(ms < 0, before, after)

def change(y, rate, at):
    """E(f) of the taps y with the click at index `at`, on the grid of an FFT of size n: (E, f, n)."""
    n = 1 << int(np.ceil(np.log2(4 * len(y)))); f = np.fft.rfftfreq(n, 1 / rate)
    H = np.fft.rfft(y, n) * np.exp(2j * np.pi * f * at / rate); H /= abs(H[0])
    k = np.searchsorted(f, TOP); p = np.unwrap(np.angle(H[:k + 1])); far = max(1, int(50 / f[1]))
    p = np.concatenate([p, p[-1] + (p[-1] - p[-1 - far]) / far * np.arange(1, len(f) - k)])
    return H - np.exp(1j * p), f, n

TOP = 20000.0
def ear(y, rate, at, keen=KEEN):
    """(ear, before, after) in dB; `at` = index of the click in y."""
    E, f, n = change(y, rate, at)
    e = np.fft.irfft(E * 10 ** ((FULL_SCALE - threshold(f, keen)) / 20), n) * rate / SOURCE
    ms = np.fft.fftfreq(n, 1 / n) / rate * 1e3
    s = 2 * e ** 2 * 10 ** (-hidden(ms) / 10)                                # 2: from amplitude to power of a tone
    d = lambda v: 10 * np.log10(v.sum() / rate / INTEGRATE + 1e-40)
    return d(s), d(s[ms < -0.4]), d(s[ms > 0.4])

SOURCE = 44100.0    # one sample of this rate is the click, whatever the file's own rate: so rates compare

def rings(y, rate, at, level):
    """ms before and after the main lobe above `level` dB of the peak."""
    k = np.argmax(np.abs(y)); s = y * np.sign(y[k]); a = k; b = k
    while s[a - 1] > 0: a -= 1
    while s[b + 1] > 0: b += 1
    w = np.nonzero(np.abs(y) >= abs(y[k]) * 10 ** (level / 20))[0]
    return max(0, a - w[0]) / rate * 1e3, max(0, w[-1] - b) / rate * 1e3

if __name__ == "__main__":
    rate = 705600; n = int(0.8 * rate); t = np.arange(n) / rate
    # a tone of 0.2 s at the threshold, a second after the click, must read 0 in the energy sum
    for hz in (4000, 16000, 20000, 22000):
        m = int(.2 * rate); y = 10 ** ((threshold(hz) - FULL_SCALE) / 20) * np.sin(2 * np.pi * hz * t[:m]) * np.minimum(1, np.minimum(t[:m], t[m - 1] - t[:m]) / 5e-3)
        f = np.fft.rfftfreq(1 << 19, 1 / rate); e = np.fft.irfft(np.fft.rfft(y, 1 << 19) * 10 ** ((FULL_SCALE - threshold(f)) / 20), 1 << 19)
        print(f"tone of 0.2 s at {hz} Hz at the threshold of {threshold(hz):.1f} dB SPL: {10 * np.log10(2 * (e ** 2).sum() / rate / INTEGRATE):+.2f} dB")
    print("hidden before 1 / 2 / 5 ms:", *hidden([-1, -2, -5]), " after 1 / 5 / 20 / 100:", *np.round(hidden([1, 5, 20, 100]), 1))
    # an echo of -60 dB 10 ms before the click has the click's own spectrum: its sensation can be summed by hand; half of it is phase and half size, and only the size counts: -6 dB
    y = np.zeros(1 << 17); y[1 << 16] = 16.0; y2 = y.copy(); y2[(1 << 16) - 7056] = 16e-3
    f = np.fft.rfftfreq(1 << 20, 1 / rate); by_hand = -6.02 + 10 * np.log10(4 * (1e-6 * 10 ** ((FULL_SCALE - threshold(f)) / 10)).sum() * f[1] / SOURCE ** 2 / INTEGRATE)
    print("no filter: %.0f / %.0f / %.0f dB, the ruler's floor. Echo of -60 dB, 10 ms ahead: before = %.2f, by hand %.2f" % (*ear(y, rate, 1 << 16), ear(y2, rate, 1 << 16)[1], by_hand))
