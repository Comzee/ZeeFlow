# SPDX-License-Identifier: MIT
"""What becomes of a click, on the finished filters. (1) how late the treble comes, against 100 Hz; (2) the ringing that a
recording's own converter left (steep, flat to 21 kHz and closed at 22.05; and a usual chip, -6 dB at 22.05 kHz), after our
filter; (3) short lengths of the cascade, with one window for all lengths and with a gentler one for short filters.
Run: cargo build --release -p dsp-cascade --example cascade; python3 -I clicks.py
"""
import os, subprocess, tempfile
import numpy as np
from scipy.signal import firwin, fftconvolve
TOOL = os.environ.get("CASCADE", os.path.join(os.path.dirname(os.path.abspath(__file__)), "../../../target/release/examples/cascade"))
FS, UP = 44100, 16
hi = FS * UP
def taps(name):
    with tempfile.TemporaryDirectory() as d:
        subprocess.run([TOOL, "taps", name, str(FS), str(hi), d + "/t"], check=True, stdout=subprocess.DEVNULL)
        h = np.fromfile(d + "/t"); k = np.nonzero(abs(h) > 1e-17)[0]
        a = k[0] // UP * UP
        return h[a:k[-1] + 1]
def ringing(y, levels):
    k = np.argmax(abs(y)); a = abs(y) / abs(y[k])
    return [((k - w[0]) / hi * 1e3, (w[-1] - k) / hi * 1e3) for w in (np.nonzero(a > 10 ** (l / 20))[0] for l in levels)]
ADC = {}
for label, a, b in (("steep", 21000, 22050), ("chip", .4583 * FS, .5417 * FS)):
    n = int((100 - 7.95) / (2.285 * 2 * np.pi * (b - a) / hi)) | 1
    ADC[label] = firwin(n, (a + b) / 2, window=("kaiser", 10.06), fs=hi)
print("1. delay against 100 Hz in us at 5, 10, 15, 18, 20 kHz | 2. ringing above -60 dB in ms before / after the peak, steep converter, usual chip")
for name in "recursive-steep recursive-smooth recursive-steep-throughout recursive-smooth-throughout plain-even plain-leaning plain-minimum cascade-256 cascade-512 cascade-4096".split():
    h = taps(name); n = np.arange(len(h))
    gd = lambda f: (lambda e: ((n * h * e).sum() / (h * e).sum()).real / hi * 1e6)(np.exp(-2j * np.pi * f / hi * n))
    late = [gd(f) - gd(100) for f in (5e3, 1e4, 1.5e4, 1.8e4, 2e4)]
    rows = []
    for c in ADC.values():
        worst = np.zeros(2)
        for shift in range(0, UP, 4):
            x = np.concatenate([np.zeros(UP * 64 + shift), c, np.zeros(UP * 64)])[::UP] * UP
            y = np.zeros(len(x) * UP); y[::UP] = x
            worst = np.maximum(worst, ringing(fftconvolve(y, h), (-60,))[0])
        rows.append("%.2f / %.2f" % tuple(worst))
    print(f"{name:18}" + " ".join(f"{v:7.1f}" for v in late) + "   |   " + "   ".join(rows))
print("\n3. length, window: -0.1 dB kHz, dB at 20 kHz, at 22.05 kHz, images of 0 to 20 kHz, ringing above -60 / -100 dB")
for length in (32, 64, 96, 128, 192):
    for label, beta in (("one window", 20.795), ("gentler", min(20.795, .112 * length))):
        m = np.arange(length - 1) - (length / 2 - 1); f0 = .94527
        g = np.sinc(f0 / 2 * m) * np.kaiser(length - 1, beta); g /= g.sum(); h = np.ones(1)
        for _ in range(4):
            s = np.zeros(2 * len(h) - 1); s[::2] = h; h = np.convolve(s, g)
        N = 1 << 19; H = 20 * np.log10(abs(np.fft.rfft(h, N)) + 1e-30); f = np.arange(len(H)) * hi / N
        at = lambda x: H[int(round(x * N / hi))]
        near = np.zeros(len(f), bool)
        for k in range(1, 9): near |= abs(f - k * FS) <= 20000
        r = ringing(h, (-60, -100))
        print(f"{length:4} {label:11} {f[np.argmax(H < -.1)] / 1e3:7.2f} {at(20000):7.2f} {at(22050):7.1f} {H[near].max():7.1f}   {r[0][0]:.2f} / {r[1][0]:.2f}")
