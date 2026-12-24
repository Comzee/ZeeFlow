# SPDX-License-Identifier: MIT
"""exp4_overload_tones.py - overload recovery, stabilisers, idle tones, in-loop dither and noise modulation of a
1-bit modulator (computed here).

Loop: 7th order, Butterworth poles, max|NTF| = 1.5, Legendre zeros for 20 kHz, DSD64 (MSA about 0.52, exp2).
(a) Overload: 1 kHz sine at 0.45 with a 3 ms burst at 0.80 in the middle. Stabilisers compared:
    none; reset all states when |v| > T; clamp v to +-T before forming the error; an input clipper at 0.5.
    Reported: instability, number of events, in-band error power (20 Hz-20 kHz, output minus input) in the
    10 ms after the burst ends compared with before it.
(b) Idle tones: DC inputs 0 .. 0.1, undithered and with RPDF dither of peak-to-peak d inside the loop: the largest
    in-band spectral line above the local (513-bin median) noise level (in dB; pure noise reads about +11 to +13),
    and the in-band noise.
(c) Noise modulation: in-band noise (tone and harmonics excluded) for a 1 kHz sine from -120 dB to -6 dB re
    full scale (A = 1), undithered and dithered.
"""
import numpy as np
from sdmlib import *
from scipy.ndimage import median_filter

fs = DSD["DSD64"]
B = 20000.0
z, p, fc = butter_for_hinf(7, 1.5, fs, opt_zero_freqs(7, B))
sos = to_sos(z, p)
lp = signal.butter(8, B / (fs / 2), output="sos")  # analysis low-pass for the in-band error

# (a) overload
N = 1 << 18
t = np.arange(N) / fs
u = 0.45 * np.sin(2 * np.pi * 1000 * t)
b0, b1 = int(0.040 * fs), int(0.043 * fs)
u[b0:b1] = 0.80 * np.sin(2 * np.pi * 1000 * t[b0:b1])


def inband_err(y, uu):
    e = signal.sosfilt(lp, y - uu)
    return e


print("(a) overload burst 0.80 for 3 ms on a 0.45 sine; MSA ~0.52")
cases = [("none", dict(mode=0, vlim=100.0), u), ("input clip 0.5", dict(mode=0, vlim=100.0), np.clip(u, -0.5, 0.5))]
for T in (2.0, 3.0, 5.0):
    cases.append((f"reset |v|>{T}", dict(mode=1, vlim=T), u))
    cases.append((f"clamp v at {T}", dict(mode=2, vlim=T), u))
for name, kw, uu in cases:
    y, bad, st = run_sdm(sos, uu, **kw)
    e = inband_err(y, u)
    pre = 10 * np.log10(np.mean(e[int(0.020 * fs):b0] ** 2))
    dur = 10 * np.log10(np.mean(e[b0:b1] ** 2))
    post = 10 * np.log10(np.mean(e[b1 + int(0.001 * fs):b1 + int(0.011 * fs)] ** 2)) if bad < 0 or bad > b1 else float("nan")
    print(f"  {name:16s} unstable_at={bad} events={int(st[2])} max|v|={st[0]:.1f}  in-band error dB: before {pre:.1f}"
          f"  during {dur:.1f}  1-11 ms after {post:.1f}")

# (b) idle tones
print("(b) idle tones: DC input, largest in-band line above median noise (dB), in-band noise (dB)")
N = 1 << 20
for d in (0.0, 0.1, 0.3, 0.6):
    row = []
    for dc in (0.0, 1e-4, 1e-3, 0.01, 0.1):
        y, bad, st = run_sdm(sos, np.full(N, dc), dith=d, seed=5)
        f, P = spectrum(y - dc, fs, beta=20.0)
        m = (f > 20) & (f < B)
        loc = median_filter(P, size=513, mode="nearest")   # local noise level; pure noise gives about +11 dB
        peak = 10 * np.log10((P[m] / loc[m]).max())
        noise = 10 * np.log10(P[m].sum())
        row.append(f"dc={dc:g}: line +{peak:.0f} noise {noise:.1f}")
    print(f"  RPDF p-p {d}: " + "; ".join(row))

# (c) noise modulation
print("(c) noise modulation: in-band noise (dB) against sine level")
for d in (0.0, 0.3):
    out = []
    for lev in (-120, -100, -80, -60, -40, -20, -10, -6.02):
        u, f0 = sine(N, fs, 1000.0, 10 ** (lev / 20))
        y, bad, st = run_sdm(sos, u, dith=d, seed=9)
        m = measure(y, fs, f0)
        out.append(f"{lev}:{m['noise_db']:.1f}" if bad < 0 else f"{lev}:UNSTABLE")
    print(f"  RPDF p-p {d}: " + "  ".join(out))
