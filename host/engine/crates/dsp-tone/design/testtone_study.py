# SPDX-License-Identifier: MIT
"""How straight a line of -3 dB per octave real poles and zeros give that take turns at even distances (src/testtone.rs)."""
import numpy as np

f = np.geomspace(20, 20000, 4001)
print("largest distance from a line of -3.01 dB per octave, dB, 20 Hz to 20 kHz")
for low, high in ((10, 40e3), (2, 200e3), (0.5, 800e3)):
    for pairs in (6, 8, 10, 12, 14):
        hz = lambda i: low * (high / low) ** (i / pairs)
        k = np.arange(pairs)[:, None]
        level = 10 * np.log10(np.prod((1 + (f / hz(k + 0.75)) ** 2) / (1 + (f / hz(k + 0.25)) ** 2), axis=0))
        off = level + 10 * np.log10(2) * np.log2(f / 1000)
        print(f"{low:4} Hz to {high / 1000:3.0f} kHz, {pairs:2} pairs: {np.ptp(off) / 2:.3f}")

rng = np.random.default_rng(1)
n = 1 << 22
spectrum = np.fft.rfft(rng.uniform(-1, 1, n))
g = np.fft.rfftfreq(n, 1 / 48000)
g[0] = 1
band = 1 / np.sqrt(1 + (20 / g) ** 4) / np.sqrt(1 + (g / 20000) ** 4)
y = np.fft.irfft(spectrum * band / np.sqrt(g), n)
print(f"highest peak of 87 s of band-limited pink noise over its mean level: {20 * np.log10(np.abs(y).max() / y.std()):.1f} dB")
