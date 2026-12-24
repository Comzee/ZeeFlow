# SPDX-License-Identifier: MIT
"""Study 10. Does a "Gaussian" filter pass a step without overshoot, as a Bessel or a true Gaussian low-pass does?
Run: python3 -I 10_step.py   (a second)
"""
import os, subprocess, tempfile, numpy as np
BELL = os.path.join(os.path.dirname(os.path.abspath(__file__)), "../../../target/release/examples/bell")   # cargo build --release -p dsp-gauss --example bell
print("44.1 -> 705.6 kHz: overshoot of the step response, and 10-90 % rise time")
for name in "bell-short bell-long bell-xlong-low bell-gentle-linear bell-gentle-blend bell-gentle-minimum bell-half bell-clean".split():
    with tempfile.TemporaryDirectory() as d:
        subprocess.run([BELL, "taps", name, "44100", "705600", d + "/t"], check=True, stdout=subprocess.DEVNULL); h = np.fromfile(d + "/t")
    s = np.cumsum(h) / h.sum(); print(f"  {name:20} {100 * (s.max() - 1):5.1f} %   {(np.argmax(s > .9) - np.argmax(s > .1)) / .7056:5.1f} us")
t = np.arange(-4000, 4001) / 705.6e3; w = np.sqrt(np.log(2)) / (2 * np.pi * 20387); g = np.exp(-t * t / 2 / w**2); s = np.cumsum(g) / g.sum()
print(f"  a true Gaussian low-pass, -3 dB at 20.387 kHz like bell-long: {max(0, 100 * (s.max() - 1)):.1f} %; level at 10 kHz {-10 * np.log10(np.exp((2 * np.pi * 10e3 * w)**2)):.2f} dB, at 22.05 kHz {-10 * np.log10(np.exp((2 * np.pi * 22050 * w)**2)):.1f} dB")
