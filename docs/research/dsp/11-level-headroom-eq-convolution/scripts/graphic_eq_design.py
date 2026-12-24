#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Graphic EQ by naive gains and by the interaction matrix; linear-phase EQ length and ringing.
Biquad and method: Valimaki & Liski 2017 as restated in Valimaki & Ramo 2019 (one peak filter per band, gain c*g at the band edge,
least squares in dB on centres and midpoints with a 17 dB prototype, one iteration). Usage: python3 graphic_eq_design.py"""
import numpy as np
rng = np.random.default_rng(1)


def band(fc, B, G, c, fs, f):
    """dB response of the bands (rows) at f. G in dB per band; B = bandwidth between the points where the gain is c*G dB."""
    G = np.where(np.abs(G) < 1e-9, 1e-9, G); g = 10 ** (G / 20)[:, None]; gb = 10 ** (c * G / 20)[:, None]
    wc = (2 * np.pi * fc / fs)[:, None]; t = np.tan(np.minimum(np.pi * B / fs, 1.5))[:, None]
    be = np.sqrt(np.abs(gb**2 - 1) / np.abs(g**2 - gb**2)) * t
    z = np.exp(-2j * np.pi * f / fs)[None, :]; c0 = -2 * np.cos(wc)
    return 20 * np.log10(np.abs(((1 + g * be) + c0 * z + (1 - g * be) * z * z) / ((1 + be) + c0 * z + (1 - be) * z * z)))


def rbj(fc, Q, G, fs, f):
    A = 10 ** (G / 40)[:, None]; w = (2 * np.pi * fc / fs)[:, None]; al = np.sin(w) / (2 * Q); z = np.exp(-2j * np.pi * f / fs)[None, :]; c = -2 * np.cos(w)
    return 20 * np.log10(np.abs(((1 + al * A) + c * z + (1 - al * A) * z * z) / ((1 + al / A) + c * z + (1 - al / A) * z * z)))


def design(T, fc, B, c, fs, pts, iters):
    tgt = np.interp(np.log(pts), np.log(fc), T); g = np.full(len(fc), 17.0)
    for _ in range(iters + 1):
        M = band(fc, B, g, c, fs, pts) / np.where(np.abs(g) < 1e-9, 1e-9, g)[:, None]
        g = np.linalg.lstsq(M.T, tgt, rcond=None)[0]
    return g


print("A. error at the command points, dB, over 2,000 random settings within +-12 dB (and the hardest patterns)")
for nm, fc, bw, c, Q in (("octave, 10 bands", 31.25 * 2.0 ** np.arange(10), 1.5, 0.3, 1.41), ("third octave, 30 bands", 1000 * 2.0 ** (np.arange(-17, 13) / 3), 2 ** (1 / 3) - 2 ** (-1 / 3), 0.4, 4.32)):
    pts = np.sort(np.concatenate([fc, np.sqrt(fc[1:] * fc[:-1])])); nb = len(fc)
    sets = np.vstack([rng.uniform(-12, 12, (1000, nb)), rng.choice([-12.0, 12.0], (1000, nb)), np.full((1, nb), 12.0), 12.0 * (-1.0) ** np.arange(nb)[None, :]])
    for fs in (48000, 705600):
        R = {k: [] for k in ("direct, constant-Q bells", "matrix, no iteration", "matrix, one iteration")}
        for T in sets:
            R["direct, constant-Q bells"].append(rbj(fc, Q, T, fs, fc).sum(0) - T)
            for it, k in ((0, "matrix, no iteration"), (1, "matrix, one iteration")):
                R[k].append(band(fc, bw * fc, design(T, fc, bw * fc, c, fs, pts, it), c, fs, fc).sum(0) - T)
        for k, e in R.items():
            e = np.abs(np.array(e)); m = e.max(1)
            print(f"  {nm:22s} fs {fs:6d} {k:26s} median of max {np.median(m[:2000]):5.2f}  worst {m.max():5.2f}  all +12: {m[2000]:5.2f}  alternating: {m[2001]:5.2f}")

print("\nB. linear- and minimum-phase FIR of one bell: worst error (dB) against length in time (44.1k; the length in seconds is what counts)")
fs = 44100; N = 1 << 19; f = np.fft.rfftfreq(N, 1 / fs)
def mag(f0, Q, G): return 10 ** (rbj(np.array([f0]), Q, np.array([G]), fs, f)[0] / 20)
def minph(m):
    c = np.fft.irfft(np.log(np.maximum(m, 1e-12)), N); w = np.zeros(N); w[0] = w[N // 2] = 1; w[1:N // 2] = 2; return np.fft.irfft(np.exp(np.fft.rfft(c * w)), N)
sel = (f > 5) & (f < 20000)
for f0, Q, G in ((30, 1.41, 6.0), (30, 1.41, -6.0), (50, 4.0, -9.0), (50, 4.0, 9.0), (105, 0.7, 6.0)):
    m = mag(f0, Q, G); h = np.fft.fftshift(np.fft.irfft(m, N)); hm = minph(m); s = f"  {f0:4d} Hz Q {Q:4.2f} {G:+3.0f} dB:"
    for T in (0.05, 0.1, 0.2, 0.4, 0.8):
        L = int(T * fs) | 1; k = L // 2; w = np.kaiser(L, 4)
        e1 = 20 * np.log10(np.abs(np.fft.rfft(h[N // 2 - k:N // 2 + k + 1] * w, N))) - 20 * np.log10(m)
        w2 = np.kaiser(2 * L - 1, 4)[L - 1:]; e2 = 20 * np.log10(np.abs(np.fft.rfft(hm[:L] * w2, N))) - 20 * np.log10(m)
        s += f"  {T*1e3:3.0f} ms lin {np.abs(e1[sel]).max():5.2f} min {np.abs(e2[sel]).max():5.2f}"
    print(s)
print("   latency of the linear-phase form = half the length; taps at 705.6k: " + ", ".join(f"{T*1e3:.0f} ms = {int(T*705600):,}" for T in (0.1, 0.2, 0.4)))

print("\nC. what is heard before the main impulse: pre-response of the linear-phase bell, 0-300 ms before")
for f0, Q, G in ((50, 1.0, 6.0), (50, 4.0, 6.0), (50, 4.0, -6.0), (200, 4.0, 6.0), (1000, 1.0, 6.0), (1000, 4.0, 6.0), (3000, 4.0, -6.0), (1000, 10.0, 6.0)):
    h = np.fft.fftshift(np.fft.irfft(mag(f0, Q, G), N)); pre = np.abs(h[:N // 2][::-1]); env = np.maximum.accumulate(pre[::-1])[::-1]
    # response to a tone burst at f0 that starts abruptly: level of the output before the start, re the steady tone
    n = int(0.5 * fs); burst = np.sin(2 * np.pi * f0 * np.arange(n) / fs); X = np.fft.irfft(np.fft.rfft(np.concatenate([np.zeros(N // 2), burst, np.zeros(N // 2 - n)])) * mag(f0, Q, G), N)
    p2 = np.abs(X[:N // 2][::-1]); e2 = np.maximum.accumulate(p2[::-1])[::-1]
    t = lambda e, d, r: (np.nonzero(e > r * 10 ** (d / 20))[0].max(initial=0)) / fs * 1e3
    print(f"  {f0:5d} Hz Q {Q:4.1f} {G:+.0f} dB: burst at f0: output just before the start {20*np.log10(e2[0]):6.1f} dB re input; still above -40 dB {t(e2,-40,1):6.1f} ms before, above -60 dB {t(e2,-60,1):6.1f} ms")
