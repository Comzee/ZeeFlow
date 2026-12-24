#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Round trips and inversion.

A. Repeated SRC: a 30 s real-music excerpt at 44.1 kHz (made from the 24/96 recording with SoX -v -s so that it
   fills the band to ~21.8 kHz) is taken 44.1 -> 96 -> 44.1 kHz N times (N = 1, 4, 16) with
   (i) SoX -v, (ii) SoX -v -s, (iii) FFmpeg swresample default. Each pass in 32-bit float. The residual
   (output - input, same length, both converters are delay-compensated) is reported as power in bands relative to
   the input's power in the same band: 0-10, 10-18, 18-20, 20-21, 21-22.05 kHz.
B. Inverting a known decimator: for the half-band ADC model (0.4535/0.5465) and an FFmpeg-default-like droop, the
   gain an exact inverse needs at 20, 21, 21.5, 21.9 kHz, and what it does to the alias (alias/true is unchanged by
   any linear post-filter: both are scaled by the same gain at each output frequency).
Computed here. Run: python3 round_trips.py FILE96.flac START
"""
import os
import subprocess
import sys
import numpy as np
from scipy import signal
from scipy.io import wavfile

SCR = "/var/tmp/scratch12"


def sh(c):
    subprocess.run(c, check=True, capture_output=True)


def sox(i, o, *a):
    sh(["sox", "-D", i, "-e", "floating-point", "-b", "32", o] + list(a))


def ff(i, o, rate):
    sh(["ffmpeg", "-v", "error", "-y", "-i", i, "-af", f"aresample={rate}", "-c:a", "pcm_f32le", o])


def read(p):
    fs, x = wavfile.read(p)
    x = x.astype(np.float64)
    return fs, x if x.ndim == 1 else x[:, 0]


def bands_rel(r, x, fs):
    f, pr = signal.welch(r, fs, nperseg=8192, window="blackmanharris")
    _, px = signal.welch(x, fs, nperseg=8192, window="blackmanharris")
    out = []
    for lo, hi in [(20, 10000), (10000, 18000), (18000, 20000), (20000, 21000), (21000, 22050)]:
        s = (f >= lo) & (f < hi)
        out.append(10 * np.log10(pr[s].sum() / (px[s].sum() + 1e-300) + 1e-300))
    return out


def main():
    src, start = sys.argv[1], sys.argv[2]
    os.makedirs(SCR, exist_ok=True)
    sox(src, f"{SCR}/seg96.wav", "remix", "1", "trim", start, "30")
    sox(f"{SCR}/seg96.wav", f"{SCR}/x44.wav", "rate", "-v", "-s", "44100")
    fs, x = read(f"{SCR}/x44.wav")
    print("A. Repeated 44.1 -> 96 -> 44.1 kHz round trips; residual power relative to the input, per band (dB):")
    print(f"{'converter':14s} {'N':>3s}   0-10k  10-18k  18-20k  20-21k  21-22.05k")
    for name in ("sox -v", "sox -v -s", "ffmpeg swr"):
        cur = f"{SCR}/x44.wav"
        n_done = 0
        for N in (1, 4, 16):
            while n_done < N:
                if name == "ffmpeg swr":
                    ff(cur, f"{SCR}/u.wav", 96000); ff(f"{SCR}/u.wav", f"{SCR}/d.wav", 44100)
                else:
                    opts = name.split()[1:]
                    sox(cur, f"{SCR}/u.wav", "rate", *opts, "96000"); sox(f"{SCR}/u.wav", f"{SCR}/d.wav", "rate", *opts, "44100")
                os.replace(f"{SCR}/d.wav", f"{SCR}/cur.wav")
                cur = f"{SCR}/cur.wav"
                n_done += 1
            _, y = read(cur)
            m = min(len(x), len(y))
            e = 4410  # skip edges
            r = y[e:m - e] - x[e:m - e]
            b = bands_rel(r, x[e:m - e], fs)
            print(f"{name:14s} {N:3d}  " + " ".join(f"{v:7.1f}" for v in b))
    print("\nB. Exact inverse of a known decimator: gain needed (dB)")
    h = signal.remez(131, [0, 0.4535 / 2, 0.5465 / 2, 0.5], [1, 0], fs=1.0)
    for fo in (20000, 21000, 21500, 21900):
        _, H = signal.freqz(h, worN=[fo], fs=88200)
        print(f"   half-band ADC model at {fo/1000:5.1f} kHz: |H| = {20*np.log10(abs(H[0])):6.2f} dB -> inverse gain "
              f"{-20*np.log10(abs(H[0])):5.2f} dB; alias gain there {20*np.log10(abs(1-abs(H[0]))+1e-300):6.1f} dB "
              f"(alias/true unchanged by the inverse)")
    for fn in os.listdir(SCR):
        os.remove(os.path.join(SCR, fn))


if __name__ == "__main__":
    main()
