# SPDX-License-Identifier: MIT
"""Two rulers for a repaired file: error on the cut samples, and what a listener could hear of the error over the whole signal.

`nmr`: error against a masking threshold in bands of one ERB, hops of 5.8 ms. Threshold = spread power of the true signal
(27 dB per Bark towards low, 24 + 230/f - 0.2 L towards high, after Terhardt 1979) less 14.5 + z dB for tones and 5.5 dB for
noise (Johnston 1988, flatness as tonality), forward decay of 60 ms / 10 dB, and the threshold in quiet with full scale at
100 dB SPL.
`changed`: another view, without masks. How much of the time does the excitation, the level at any place along the ear, move by more than 1 dB?
That is the smallest change of a steady sound that is noticed (Zwicker, Fastl, "Psychoacoustics", the 1 dB criterion). It sees what makes the sound
duller, thicker or softer; it does not see a hiss or crackle between the partials that `nmr` sees. SOURCE: public | the papers and the book named;
the formulas from memory, as common in textbooks
"""
import numpy as np


def cut_error(q, t, cut):
    return 10 * np.log10(np.sum((q - t)[cut] ** 2) / np.sum(t[cut] ** 2) + 1e-30)


def _spec(x, fs, n):
    h = n // 4
    w = np.sin(np.pi * (np.arange(n) + 0.5) / n) ** 2
    x = np.pad(x, (n, n))
    f = np.lib.stride_tricks.sliding_window_view(x, n)[::h] * w
    return np.abs(np.fft.rfft(f, axis=1)) ** 2 / (np.sum(w) / 2) ** 2 / 1.5


def _bands(fs, n):
    f = np.fft.rfftfreq(n, 1 / fs)
    e = lambda f: 21.4 * np.log10(1 + 0.00437 * f)
    b = np.floor(e(f)).astype(int)
    use = (f > 30) & (f < 16000)
    k = np.arange(b[use].min(), b[use].max() + 1)
    M = np.array([(b == j) & use for j in k], float)
    M = M[M.sum(1) > 0]
    fc = (M @ f) / M.sum(1)
    return M, fc


def nmr(q, t, fs=44100, spl=100.0):
    """(share of error-to-threshold cells above 0 dB in %, mean over time of the worst band in dB, noise-to-mask ratio in dB)."""
    n = int(round(1024 * fs / 44100 / 2)) * 2
    M, fc = _bands(fs, n)
    T, E = _spec(t, fs, n), _spec(q - t, fs, n)
    P, D = T @ M.T, E @ M.T
    g = np.exp(np.log(T + 1e-20) @ M.T / M.sum(1)) / (T @ M.T / M.sum(1) + 1e-20)
    tone = np.clip(10 * np.log10(g + 1e-9) / -30, 0, 1)
    z = 13 * np.arctan(0.00076 * fc) + 3.5 * np.arctan((fc / 7500) ** 2)
    off = tone * (14.5 + z) + (1 - tone) * 5.5
    L = 10 * np.log10(P + 1e-20) + spl
    dz = z[None, :] - z[:, None]                      # masked - masker
    up = np.minimum(-(24 + 230 / fc[None, :] - 0.2 * L), -4)[:, :, None] * np.maximum(dz, 0)[None]
    S = 10 ** ((L[:, :, None] - off[:, :, None] + up - 27 * np.maximum(-dz, 0)[None]) / 10)
    th = S.sum(1)
    k = 10 ** (-(n / 4 / fs / 0.060))                 # forward: 10 dB in 60 ms
    for i in range(1, len(th)):
        th[i] = np.maximum(th[i], th[i - 1] * k)
    q0 = 3.64 * (fc / 1000) ** -0.8 - 6.5 * np.exp(-0.6 * (fc / 1000 - 3.3) ** 2) + 1e-3 * (fc / 1000) ** 4
    th = np.maximum(th, 10 ** (q0 / 10))
    r = D * 10 ** (spl / 10) / th
    live = P.sum(1) > 1e-7
    r = r[live]
    return 100 * np.mean(r > 1), float(np.mean(np.maximum(10 * np.log10(r.max(1) + 1e-9), -20))), float(10 * np.log10(np.mean(r) + 1e-9))


def changed(q, t, fs=44100, spl=100.0):
    """(% of the frames of 23 ms in which the excitation moves by over 1 dB somewhere, mean over the frames of the largest move in dB)."""
    n = int(round(2048 * fs / 44100 / 2)) * 2
    M, fc = _bands(fs, n)
    z = 13 * np.arctan(0.00076 * fc) + 3.5 * np.arctan((fc / 7500) ** 2)
    quiet = 10 ** ((3.64 * (fc / 1000) ** -0.8 - 6.5 * np.exp(-0.6 * (fc / 1000 - 3.3) ** 2) + 1e-3 * (fc / 1000) ** 4) / 10)
    dz = z[None, :] - z[:, None]
    spread = 10 ** (-(10 * np.maximum(dz, 0) + 27 * np.maximum(-dz, 0)) / 10)     # upwards 10 dB per Bark, as at loud levels
    level = lambda x: 10 * np.log10((_spec(x, fs, n) @ M.T) * 10 ** (spl / 10) @ spread + quiet)
    a, b = level(t), level(q)
    live = a.max(1) > 40
    move = np.abs(a - b)[live].max(1)
    return 100 * float(np.mean(move > 1)), float(np.mean(move))


def bands(q, t, fs=44100):
    """Plain error relative to the signal, dB, in 100-1000, 1000-4000, 4000-10000, 10000-20000 Hz."""
    f = np.fft.rfftfreq(len(t), 1 / fs)
    E, T = np.abs(np.fft.rfft(q - t)) ** 2, np.abs(np.fft.rfft(t)) ** 2
    e = [100, 1000, 4000, 10000, 20000]
    return [10 * np.log10(E[(f >= a) & (f < b)].sum() / T[(f >= a) & (f < b)].sum() + 1e-30) for a, b in zip(e, e[1:])]
