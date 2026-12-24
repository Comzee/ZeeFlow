# SPDX-License-Identifier: MIT
"""Study 2. (a) how long the Gaussian must be, (b) the logarithm's floor and the blend for the
minimum and intermediate phase versions of the hi-res filter. Times are for a 44.1 kHz source.
Run: python3 -I 02_phase_and_length.py
"""
import numpy as np
from scipy.special import log_ndtr, ndtri, ndtr
fs = 44100.0

def lin(c, st, T, up):                       # c in source Nyquists, st in source samples, T in st
    n = int(np.floor(T * st * up)); t = np.arange(-n, n + 1) / up
    return t, c * np.sinc(c * t) * np.exp(-0.5 * (t / st) ** 2)

def ring(t, h):                              # the atlas's rule: main lobe = to the first sign change
    k = np.argmax(np.abs(h)); s = np.sign(h[k]); a = np.abs(h) / abs(h[k])
    l = k
    while l > 0 and h[l] * s > 0: l -= 1
    r = k
    while r < len(h) - 1 and h[r] * s > 0: r += 1
    out = []
    for db in (60, 100, 140):
        i = np.nonzero(a > 10 ** (-db / 20))[0]
        out.append((max(0, t[l] - t[i[0]]) / fs * 1e3, max(0, t[i[-1]] - t[r]) / fs * 1e3))
    return out
fmt = lambda R: " / ".join(f"{a:.2f}" for a, _ in R) + "  |  " + " / ".join(f"{b:.2f}" for _, b in R)

print("(a) window half-length T (in sigma_t) against the deepest stopband of the truncated filter, long filter, 16x")
for T in (6, 6.5, 7, 7.25, 7.5, 7.75, 8, 8.25):
    t, h = lin(0.930272, 31.93, T, 16); h /= h.sum()
    H = np.abs(np.fft.rfft(h, 1 << 18)); x = np.arange(len(H)) / (1 << 18) * 32   # in source Nyquists
    m = 20 * np.log10(H + 1e-40)
    print(f"  T={T:5.2f}  taps per output sample {len(h)/16:6.1f}   at Nyquist {np.interp(1, x, m):8.1f} dB   worst above 1.02 Nyquist {m[x > 1.02].max():8.1f} dB")

c, st = 27 / 32, 16.312
sig = 1 / (np.pi * st)
def minphase(floor_db, over, span=4096):
    M = span * over                          # working rate over*fs, span source samples
    x = np.abs(np.fft.fftfreq(M)) * over * 2  # in source Nyquists
    E = np.exp(log_ndtr((c - x) / sig)); eps = 10 ** (-floor_db / 20)
    cep = np.fft.ifft(np.log(E + eps)).real
    w = np.zeros(M); w[0] = 1; w[1:M // 2] = 2; w[M // 2] = 1
    return x, E, np.fft.fft(cep * w).imag, M
def synth(E, ph, up, over, M):               # band-limited resynthesis on a grid of up points per source sample
    S = E * np.exp(1j * ph); K = M // over * up; Z = np.zeros(K, complex); h2 = M // 2
    Z[:h2] = S[:h2]; Z[-h2 + 1:] = S[-h2 + 1:]
    h = np.fft.ifft(Z).real * K / M * over / up * up / over
    t = np.arange(K) / up; t[t >= K / up / 2] -= K / up
    o = np.argsort(t); return t[o], h[o]
gd = lambda x, ph, over, f: np.interp(f / 22050, x[: len(x) // 2], -np.gradient(ph[: len(x) // 2], x[: len(x) // 2]) / np.pi) / fs * 1e6

print("\n(b) minimum phase: floor of the logarithm, working rate, ringing ms (before | after, at -60/-100/-140 dB), group delay")
print("    published: before 0 | after 1.8 / 2.5 / 2.9 ms; group delay at 10 kHz 34.5 us re the peak")
for over in (2, 4, 16):
    for fl in (120, 160, 200, 240, 300, 326):
        x, E, ph, M = minphase(fl, over); t, h = synth(E, ph, 16, over, M)
        pk = t[np.argmax(np.abs(h))] / fs * 1e6; g = [gd(x, ph, over, f) for f in (20, 10000, 17000)]
        pre = np.abs(h[t < -0.5]).max() / np.abs(h).max()
        print(f"  {over:2}x floor {fl}: {fmt(ring(t, h))}   delay@20Hz {g[0]:6.1f} us, 10k re peak {g[1]-pk:6.1f}, 10k-20Hz {g[1]-g[0]:5.1f}, 17k-20Hz {g[2]-g[0]:6.1f}; acausal {20*np.log10(pre):6.1f} dB")

print("\n(c) intermediate phase = share q of the minimum phase. atlas: 0.5 / 1.0 / 1.4 | 1.0 / 1.6 / 2.0")
x, E, ph, M = minphase(326, 2)
for q in (0, .25, .4, .5, .6, .75, 1):
    t, h = synth(E, ph * q, 16, 2, M)
    print(f"  q={q:4}: {fmt(ring(t, h))}   peak {np.abs(h).max():.4f}")
