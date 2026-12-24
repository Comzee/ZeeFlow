# SPDX-License-Identifier: MIT
"""The tap table of C1 (short-filter-recipe.md): 12,207 doubles, DC gain 16.
Prints the length, the sum and the sha256 of the little-endian doubles. Needs an 80-bit long double (x86).
With --check it also runs five tones through an FFT convolution (ratio 16) and prints the error against the same
tones computed at 705.6 kHz.
Usage: python3 c1_taps.py [taps.f64] [--check]"""
import hashlib
import sys
import numpy as np
from c1_spec_lib import kaiser_kernel, size

N, beta = 12207, size(260.0, 22050.0 - 21017.0)[1]     # the law gives 12,191; 16 more reach -260 dB on both sides
h = 16.0 * kaiser_kernel(N, beta, 21533.5)
assert np.array_equal(h, h[::-1])
print(f"taps {N}, beta {beta:.6f}, centre {np.argmax(h)}, h[centre] {float(h.max())!r}, sum {float(h.sum())!r}")
print("sha256", hashlib.sha256(h.astype("<f8").tobytes()).hexdigest())
if len(sys.argv) > 1 and sys.argv[1] != "--check":
    h.astype("<f8").tofile(sys.argv[1])
if "--check" in sys.argv:
    B, R = 4704, 16
    freqs = (100.0, 997.0, 9973.0, 20000.0, 21000.0)
    tone = lambda n, fs: sum(np.sin(2 * np.pi * np.mod(n * f, fs) / fs) for f in freqs) / 5
    M = 2 ** 20                             # one FFT block, longer than input and kernel together
    x = np.zeros(10 * B * R)
    x[::R] = tone(np.arange(10 * B, dtype=float), 44100.0)
    y = np.fft.irfft(np.fft.rfft(x, M) * np.fft.rfft(h.astype("<f8"), M), M)[:len(x)]
    d = (N - 1) // 2                        # kernel centre
    n = np.arange(d + N, len(y))
    e = y[n] - tone((n - d).astype(float), 705600.0)
    db = lambda v: 20 * np.log10(v)
    print(f"through an FFT convolution: delay {d} frames; error rms {db(np.sqrt(np.mean(e * e))):.1f}, peak {db(np.abs(e).max()):.1f} dBFS")
