# SPDX-License-Identifier: MIT
"""Choices behind the clean-up filters.

usage: cleanup_design.py edges | soft | cepstrum | built      (built reads the taps from the Rust program)
edges: where converters fold to, and what the wall and the 20 kHz cut leave of it
soft : three shapes for a gentle low-pass "centred" at 30, 40, 50 kHz, at 192 kHz
cepstrum: how long the transform behind a minimum-phase filter must be
built: the Rust filters, checked in 40-digit arithmetic (mpmath) at a few hundred frequencies
"""
import os, subprocess, sys
import numpy as np
from scipy import signal
from scipy.special import erfc
import run

ERF = 2.273   # Q(2.273) = 0.01151: 1 - Q = -0.1006 dB


def edges():
    print("Fold of the first frequency a converter's stop band catches, at 44.1 and 48 kHz (kHz). Everything between this and the")
    print("edge may be folded ultrasonics; a wall must be closed below it to remove all of them.")
    for name, stop in (("AK5394A, PCM4222   0.5465 fs", 0.5465), ("CS5381             0.58 fs", 0.58), ("AK5397 min. phase  0.5827 fs", 0.5827), ("AK5578 slow        0.76 fs", 0.76)):
        print(f"  {name:30s} {44.1 * (1 - stop):6.2f}  {48 * (1 - stop):6.2f}")
    print("  wall: closed at 18.40; cut: closed at 22.0 (first image of 20 kHz at 44.1 kHz lies at 24.1)")
    print("Taps at 44.1 kHz for 160 dB by Kaiser's formula, wall 18 kHz to:")
    for stop in (18.2, 18.4, 18.6, 19.0):
        print(f"  {stop:5.2f} kHz: {int((160 - 7.95) / (14.36 * (stop - 18) / 44.1)) | 1:6d} taps, ringing up to {(160 - 7.95) / (14.36 * (stop - 18)) / 2:5.1f} ms before a sound (linear phase)")


def soft():
    fs = 192000.0
    t = np.arange(-400, 401) / fs
    f = np.arange(0, 96001, 50.0)
    print(f"{'centre':>7s} {'shape':28s}{'20 kHz':>8s}{'centre':>8s}{'60 kHz':>8s}{'90 kHz':>8s}{'overshoot':>11s}{'>-60 dB for':>13s}")
    for centre in (30e3, 40e3, 50e3):
        s = ERF / (2 * np.pi * (centre - 20e3))
        shapes = {
            "sinc under a Gaussian (ours)": np.sinc(2 * centre * t) * np.exp(-0.5 * (t / s) ** 2),
            # exp(-(f/a)^2) with -6.02 dB at the centre frequency
            "pure Gaussian": np.exp(-((np.pi * centre / np.sqrt(np.log(2)) * t) ** 2)),
            "sharp, 2 kHz wide edge": np.sinc(2 * centre * t) * np.where(np.abs(t) < 0.0022, np.kaiser(801, 9), 0),
        }
        for name, h in shapes.items():
            h = h / h.sum()
            H = np.abs(np.exp(-2j * np.pi * np.outer(f, t)) @ h)
            at = lambda x: 20 * np.log10(H[int(x / 50)] + 1e-15)
            over = 100 * (np.cumsum(h).max() - 1)
            loud = np.flatnonzero(np.abs(h) > np.abs(h).max() * 1e-3)
            print(f"{centre / 1e3:5.0f} k {name:28s}{at(20e3):8.2f}{at(centre):8.2f}{at(60e3):8.0f}{at(90e3):8.0f}{over:10.2f}%{1e6 * (loud[-1] - loud[0]) / fs:10.0f} us")


def cepstrum():
    fs, n = 44100.0, 235
    h = signal.firwin(n, 21000, window=("kaiser", 0.1102 * (160 - 8.7)), fs=fs)
    print("20 kHz cut, 235 taps, minimum phase; the original's stop band is the target")
    for times in (0, 2, 4, 8, 16, 32, 64, 128):
        g = h
        if times:
            m = 1 << int(np.ceil(np.log2(n * times)))
            mag = np.abs(np.fft.rfft(h, m))
            c = np.fft.irfft(np.log(np.maximum(mag, mag.max() * 1e-10)), m)
            c[1:m // 2] *= 2
            c[m // 2 + 1:] = 0
            g = np.fft.irfft(np.exp(np.fft.rfft(c)), m)[:n]
            g /= g.sum()
        H = 20 * np.log10(np.abs(np.fft.rfft(g, 1 << 18)) + 1e-15)
        f = np.fft.rfftfreq(1 << 18, 1 / fs)
        print(f"  {'original' if not times else f'transform {times:3d} times the length':32s} pass band within {np.abs(H[f <= 20e3]).max():.1e} dB, stop band {H[f >= 22e3].max():7.1f} dB")


def built():
    import mpmath as mp
    mp.mp.dps = 40
    for name, rate, p, s in (("edge20-linear", 44100, 20e3, 22e3), ("edge20-minimum", 44100, 20e3, 22e3), ("wall18-linear", 44100, 18e3, 18400.0), ("band2x", 192000, 96e3 / 2.205 , 48e3)):
        subprocess.run([run.EXE, "taps", name, str(rate), os.path.join(run.SCRATCH, "taps.f64")], check=True)
        h = np.fromfile(os.path.join(run.SCRATCH, "taps.f64"), "<f8")
        ph = [mp.mpf(float(v)) for v in h]

        def level(freq):
            z = mp.expjpi(-2 * mp.mpf(float(freq)) / rate)
            v = mp.mpc(0)
            for c in reversed(ph):
                v = v * z + c
            return float(20 * mp.log10(abs(v) + mp.mpf(10) ** -30))
        # the worst places found with a dense FFT, then computed in 40 digits
        H = np.abs(np.fft.rfft(h, 1 << 20))
        f = np.fft.rfftfreq(1 << 20, 1 / rate)
        sb, pb = np.flatnonzero(f >= s), np.flatnonzero(f <= p)
        worst = sb[np.argsort(-H[sb])[:3]]
        rip = pb[np.argsort(-np.abs(H[pb] - 1))[:3]]
        print(f"{name:16s} at {rate:6d}: {len(h):5d} taps, pass band within {max(abs(level(f[i])) for i in rip):.1e} dB, stop band {max(level(f[i]) for i in worst):.1f} dB (40 digits), {20 * np.log10(H[sb].max()):.1f} dB (FFT)", flush=True)


if __name__ == "__main__":
    globals()[sys.argv[1]]()
