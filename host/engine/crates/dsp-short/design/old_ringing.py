# SPDX-License-Identifier: MIT
"""What happens to the ringing that the recording's own converter left in a 44.1 kHz file?

A click passes a model of the converter's filter, becomes a 44.1 kHz file (at four positions between two samples, the worst
counts) and is brought to 705.6 kHz by each filter. Printed: how long the result stays above a level below its peak, before
and after it, and the energy left within 0.6 kHz of 22.05 kHz, where the old filter rang.
Run: python3 -I old_ringing.py
"""
import os, subprocess, tempfile
import numpy as np
from scipy.signal import firwin, remez, fftconvolve
SHORT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "../../../target/release/examples/short")   # cargo build --release -p dsp-short --example short
FS, UP = 44100, 16
def taps(name):
    with tempfile.TemporaryDirectory() as d:
        subprocess.run([os.environ.get("SHORT", SHORT), "taps", name, str(FS), str(FS * UP), d + "/t"], check=True, stdout=subprocess.DEVNULL)
        return np.fromfile(d + "/t")
hi = FS * UP
# SOURCE: own | three kinds of converter: flat to 21 kHz and 100 dB down at 22.05 (a steep mastering converter), a chip that is
# 6 dB down at 22.05 kHz (0.4583 to 0.5417 of the rate), and a slow one (0.40 to 0.60)
ADC = {}
for label, a, b in (("steep, done by 22.05", 21000, 22050), ("chip, -6 dB at 22.05", .4583 * FS, .5417 * FS), ("slow, -6 dB at 22.05", .40 * FS, .60 * FS)):
    beta, n = 10.06, int((100 - 7.95) / (2.285 * 2 * np.pi * (b - a) / hi)) | 1
    ADC[label] = firwin(n, (a + b) / 2, window=("kaiser", beta), fs=hi)
names = ["half-band-34", "half-band-64", "half-band-128", "half-band-256", "least-ringing-44", "least-ringing-44-min", "early-fall-52", "early-fall-52-min", "crossfade-2", "cubic-4"]
for label, h in ADC.items():
    print(f"\n{label}: {len(h) / hi * 1e3:.1f} ms long")
    print(f"{'filter':22}{'before / after the peak, ms above -40 dB':>42}{'-60 dB':>16}{'-80 dB':>16}{'left near 22.05 kHz, dB re the click':>40}")
    for name in names:
        g = taps(name); worst = np.zeros((3, 2)); energy = 0
        for shift in range(0, UP, 4):
            x = np.concatenate([np.zeros(UP * 64 + shift), h, np.zeros(UP * 64)])[::UP] * UP
            y = np.zeros(len(x) * UP); y[::UP] = x; y = fftconvolve(y, g) / UP * 1.0
            k = np.argmax(abs(y)); a = abs(y) / abs(y[k])
            for i, level in enumerate((-40, -60, -80)):
                w = np.nonzero(a > 10 ** (level / 20))[0]; worst[i] = np.maximum(worst[i], [(k - w[0]) / hi * 1e3, (w[-1] - k) / hi * 1e3])
            n = 1 << 19; Y = abs(np.fft.rfft(y, n)) ** 2; f = np.arange(len(Y)) * hi / n
            energy = max(energy, Y[abs(f - 22050) < 600].sum() / Y.sum())
        print(f"{name:22}" + "".join(f"{a:{w}.2f} / {b:4.2f}" for (a, b), w in zip(worst, (35, 9, 9))) + f"{10 * np.log10(energy + 1e-30):34.1f}")
