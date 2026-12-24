#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""K-weighting (BS.1770-5 Table 1-2) away from 48 kHz: what goes wrong if the 48k coefficients are used at another rate, and how well
the standard two-section design from analogue parameters (f0 1681.974 Hz, G 3.99984 dB, Q 0.70718; f0 38.1355 Hz, Q 0.50033, as in
libebur128/pyloudnorm) reproduces the 48k table. Loudness error for pink noise (power per octave constant, 20 Hz-20 kHz)."""
import numpy as np
from scipy.signal import freqz
T = [([1.53512485958697, -2.69169618940638, 1.19839281085285], [1, -1.69065929318241, 0.73248077421585]), ([1., -2., 1.], [1, -1.99004745483398, 0.99007225036621])]


def design(fs):
    K = np.tan(np.pi * 1681.974450955533 / fs); Q = .7071752369554196; Vh = 10 ** (3.999843853973347 / 20); Vb = Vh ** .4996667741545416; a0 = 1 + K / Q + K * K
    s1 = ([(Vh + Vb * K / Q + K * K) / a0, 2 * (K * K - Vh) / a0, (Vh - Vb * K / Q + K * K) / a0], [1, 2 * (K * K - 1) / a0, (1 - K / Q + K * K) / a0])
    K = np.tan(np.pi * 38.13547087602444 / fs); Q = .5003270373238773; a0 = 1 + K / Q + K * K
    return [s1, ([1., -2., 1.], [1, 2 * (K * K - 1) / a0, (1 - K / Q + K * K) / a0])]


f = np.geomspace(20, 20000, 4000)
def db(s, fs): return sum(20 * np.log10(np.abs(freqz(b, a, f, fs=fs)[1])) for b, a in s)
ref = db(T, 48000.); L = lambda r: 10 * np.log10(np.mean(10 ** (r / 10)))
for fs in (44100., 48000., 96000., 192000., 705600.):
    d, t = db(design(fs), fs) - ref, db(T, fs) - ref if fs > 40000 else None
    print(f"fs {fs/1000:.1f}k: redesigned vs 48k table: max diff {np.max(np.abs(d)):.3f} dB, pink-noise loudness {L(db(design(fs), fs))-L(ref):+.3f} LU | "
          f"48k coefficients used as they are: max diff {np.max(np.abs(t)):.2f} dB, pink-noise loudness {L(db(T, fs))-L(ref):+.3f} LU")
