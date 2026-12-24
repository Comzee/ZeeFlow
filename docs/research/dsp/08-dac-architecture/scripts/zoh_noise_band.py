#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""What a NOS ladder at 705.6k/768k puts out above 20 kHz that the ZOH does NOT remove: the noise shaper's
ultrasonic noise lies in the BASEBAND of the stream (0..fs/2), so the hold attenuates it only by sinc(f/fs).
Table: ZOH and ZOH+analog-filter gain (dB) at 100/200/275/350 kHz, and the rms of a -60 dBFS (re FS sine)
noise band 200-350 kHz after each filter, in dBFS and in mV for a 2 V rms full-scale output.
Also: the same for the first music image (fs-20k) and for images of the noise band (fs-350k..fs-200k).
Computed here."""
import numpy as np
from scipy import signal

def amag(spec, f):
    if spec is None:
        return np.ones_like(f)
    kind, n, fc = spec
    if kind == "butter":
        b, a = signal.butter(n, 2*np.pi*fc, analog=True)
    else:
        b, a = signal.bessel(n, 2*np.pi*fc, analog=True, norm="mag")
    return np.abs(signal.freqs(b, a, worN=2*np.pi*f)[1])

filters = [("none", None), ("BW1@100k", ("butter", 1, 100e3)), ("BW2@100k", ("butter", 2, 100e3)),
           ("Bessel3@100k", ("bessel", 3, 100e3)), ("BW3@60k", ("butter", 3, 60e3)), ("BW3@40k", ("butter", 3, 40e3))]
for fs in (705600, 768000):
    print(f"fs = {fs}")
    print(f"{'filter':14s} {'@100k':>8s} {'@200k':>8s} {'@275k':>8s} {'@350k':>8s}   noise200-350k: dBFS    mV(2Vrms FS)   image(fs-20k)  noise-image band")
    for name, spec in filters:
        pts = np.array([100e3, 200e3, 275e3, 350e3])
        g = np.abs(np.sinc(pts/fs))*amag(spec, pts)
        fb = np.linspace(200e3, 350e3, 3000)
        gb2 = np.mean((np.sinc(fb/fs)*amag(spec, fb))**2)
        nd = -60 + 10*np.log10(gb2)
        mv = 2000*10**(nd/20)
        fi = np.array([fs-20e3]); gi = 20*np.log10(np.abs(np.sinc(fi/fs))*amag(spec, fi))[0]
        fbi = fs - fb; gbi = 10*np.log10(np.mean((np.sinc(fbi/fs)*amag(spec, fbi))**2)) - 60
        print(f"{name:14s} " + " ".join(f"{20*np.log10(v):8.2f}" for v in g) + f"   {nd:8.1f}        {mv:8.4f}       {gi:8.1f}     {gbi:8.1f}")
    print()
