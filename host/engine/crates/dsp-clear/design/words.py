# SPDX-License-Identifier: MIT
"""Noise and errors in the finished 24-bit words, against the exact interpolation of the source in 80-bit arithmetic.

    cargo build --release -p dsp-clear --example figures
    python3 words.py PATH/TO/target/release/examples/figures 44100 [level in dB] [filter shaper]

The source is one second of 14 tones, repeated, so its interpolation is known exactly: a longer inverse FFT.
Levels are in dBFS: a full-scale sine is 0 dB. Needs numpy and scipy, and a machine with
80-bit long doubles (x86)."""
import os, subprocess, sys, tempfile
import numpy as np, scipy.fft as sf
LD = np.longdouble
program, source, level = sys.argv[1], int(sys.argv[2]), float(sys.argv[3]) if len(sys.argv) > 3 else -1.0
rate = 705600 if source % 44100 == 0 else 768000
tones = [20, 63, 199, 499, 997, 1999, 3001, 5003, 7001, 9973, 12007, 15013, 18013, 19901]
phase = np.random.default_rng(3).uniform(0, 1, len(tones))
k = np.arange(source)
x = sum(np.sin(2 * np.pi * (f * k % source / source + p)) for f, p in zip(tones, phase))
x = x / np.abs(x).max() * 10 ** (level / 20)
X = sf.rfft(x.astype(LD))
bins = 20301                      # exact to 20.3 kHz, where the filter is flat; the source's own rounding above is left out
Y = np.zeros(rate // 2 + 1, np.clongdouble); Y[:bins] = X[:bins] * (rate // source)
exact = sf.irfft(Y, rate)
with tempfile.TemporaryDirectory() as folder:
    np.tile(x, 5).astype('<f8').tofile(folder + '/in')
    subprocess.run([program, folder + '/in', folder + '/out', str(source), *sys.argv[4:6]], check=True)
    words = (np.fromfile(folder + '/out', '<i4') >> 8).astype(LD) / 8388608
    before = np.fromfile(folder + '/out.f64', '<f8').astype(LD)
size = 1 << 20
start = 2 * rate
window = np.kaiser(size, 32.0); window = (window / np.sqrt((window ** 2).sum())).astype(LD)
hz = np.arange(size // 2 + 1) * rate / size
db = lambda v: 10 * np.log10(v)
for name, y in ('filter alone', before), ('24-bit words', words):
    y = y[start:start + size]
    c = sf.irfft(sf.rfft(exact.astype(float)) * np.conj(sf.rfft(y[:rate].astype(float))), rate)
    want = exact[(np.arange(size) + int(np.argmax(c))) % rate]
    gain = (want * y).sum() / (want * want).sum()
    B = sf.rfft(want * window); band = slice(30, int(20000 * size / rate))
    for _ in range(3):
        E = sf.rfft((y - gain * want) * window)
        gain += (np.conj(B[band]) * E[band]).sum().real / (np.abs(B[band]) ** 2).sum()
    P = 4 * np.abs(sf.rfft((y - gain * want) * window)).astype(float) ** 2 / size
    at = lambda f: db(np.median(P[abs(hz - f) < f * .02]) / np.log(2) / (rate / size))
    print(f'{source} Hz, {level:g} dB, {name}: level {20 * float(np.log10(gain)):+.6f} dB; noise and errors 20 Hz to 20 kHz '
          f'{db(P[(hz >= 20) & (hz <= 20000)].sum()):.1f} dBFS, whole band {db(P.sum()):.1f}; per Hz',
          ' '.join(f'{f / 1000:g}k:{at(f):.0f}' for f in (1e3, 1e4, 19e3, 25e3, 5e4, 1e5, 145e3, 2e5, 3e5)))
