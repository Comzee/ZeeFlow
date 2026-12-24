#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Measure open sample-rate converters in the DOWNSAMPLING direction, 96 kHz -> 44.1 kHz (what mastering does).

Multitone test (each tone -20 dBFS, 4 s, float):
  passband tones 18.0, 20.0, 21.0, 21.5, 21.9 kHz  -> level at the same frequency in the output
  alias tones    22.3, 23.0, 25.0, 30.0, 40.0 kHz  -> level at 44.1 - f (21.8, 21.1, 19.1, 14.1, 4.1 kHz)
Impulse test: one sample of 0.5 at 96 kHz -> output impulse; ring above -60 / -100 dB before and after the peak.
Converters: SoX `rate` presets (-q, -l, -m, -h default, -v, -v -s, -v -I, -v -M, -v -a, -v -b 90) and FFmpeg
swresample (default, cutoff 0.97 with 64 filter length, soxr precision 28). All run as subprocesses on scratch files
under /var/tmp. Computed here with the installed sox and ffmpeg builds.
Run: python3 measure_downsampling.py
"""
import os
import subprocess
import numpy as np
from scipy.io import wavfile
from scipy.signal import get_window

SCR = "/var/tmp/scratch12"
FS_IN, FS_OUT = 96000, 44100
PASS = [18000, 20000, 21000, 21500, 21900]
ALIAS = [22300, 23000, 25000, 30000, 40000]

SOX = {
    "sox -q (quick)": ["-q"],
    "sox -l (low)": ["-l"],
    "sox -m (medium)": ["-m"],
    "sox -h (default)": ["-h"],
    "sox -v": ["-v"],
    "sox -v -s (steep)": ["-v", "-s"],
    "sox -v -I (interm. phase)": ["-v", "-I"],
    "sox -v -M (min phase)": ["-v", "-M"],
    "sox -v -a (allow alias)": ["-v", "-a"],
    "sox -v -b 90": ["-v", "-b", "90"],
}
FF = {
    "ffmpeg swr default": "aresample=44100",
    "ffmpeg swr cutoff .97 fl 64": "aresample=44100:filter_size=64:cutoff=0.97",
    "ffmpeg soxr prec 28": "aresample=44100:resampler=soxr:precision=28",
}


def write(path, x, fs):
    wavfile.write(path, fs, x.astype(np.float32))


def run_sox(inp, out, opts):
    subprocess.run(["sox", "-D", inp, "-e", "floating-point", "-b", "32", out, "rate"] + opts + [str(FS_OUT)],
                   check=True, capture_output=True)


def run_ff(inp, out, af):
    subprocess.run(["ffmpeg", "-v", "error", "-y", "-i", inp, "-af", af, "-c:a", "pcm_f32le", out],
                   check=True, capture_output=True)


def level_at(x, fs, f):
    n = len(x)
    w = get_window("blackmanharris", n)
    X = np.abs(np.fft.rfft(x * w)) / (np.sum(w) / 2)
    k = int(round(f * n / fs))
    return 20 * np.log10(np.max(X[max(k - 3, 0):k + 4]) + 1e-30)


def ring(y):
    a = np.abs(y) / np.max(np.abs(y))
    pk = int(np.argmax(a))
    out = []
    for th in (1e-3, 1e-5):
        idx = np.where(a > th)[0]
        out.append(((pk - idx[0]) / FS_OUT * 1e3, (idx[-1] - pk) / FS_OUT * 1e3))
    return out


def main():
    os.makedirs(SCR, exist_ok=True)
    t = np.arange(4 * FS_IN) / FS_IN
    tones = PASS + ALIAS
    x = sum(0.1 * np.sin(2 * np.pi * f * t) for f in tones)
    fade = np.minimum(1, np.minimum(t, t[-1] - t) / 0.05)
    x *= fade
    imp = np.zeros(FS_IN); imp[FS_IN // 2] = 0.5
    mt, im = f"{SCR}/mt96.wav", f"{SCR}/imp96.wav"
    write(mt, x, FS_IN); write(im, imp, FS_IN)
    ref = 20 * np.log10(0.1)
    print("96 -> 44.1 kHz. Levels in dB relative to the -20 dBFS input tones.")
    print(f"{'converter':28s} pass 18/20/21/21.5/21.9k | alias of 22.3->21.8 23->21.1 25->19.1 30->14.1 40->4.1 | "
          f"ring before/after peak above -60 dB, -100 dB (ms)")
    jobs = [(n, "sox", o) for n, o in SOX.items()] + [(n, "ff", a) for n, a in FF.items()]
    for name, kind, opt in jobs:
        o1, o2 = f"{SCR}/o_mt.wav", f"{SCR}/o_imp.wav"
        try:
            if kind == "sox":
                run_sox(mt, o1, opt); run_sox(im, o2, opt)
            else:
                run_ff(mt, o1, opt); run_ff(im, o2, opt)
        except subprocess.CalledProcessError as e:
            print(f"{name:28s} FAILED {e.stderr[:200]}")
            continue
        fs, y = wavfile.read(o1); y = y.astype(np.float64)
        y = y[FS_OUT // 4: -FS_OUT // 4]
        p = [level_at(y, fs, f) - ref for f in PASS]
        a = [level_at(y, fs, FS_OUT - f) - ref for f in ALIAS]
        fs2, z = wavfile.read(o2); z = z.astype(np.float64)
        r = ring(z)
        print(f"{name:28s} " + " ".join(f"{v:6.2f}" for v in p) + " | " + " ".join(f"{v:7.1f}" for v in a)
              + f" | {r[0][0]:5.2f}/{r[0][1]:5.2f}, {r[1][0]:5.2f}/{r[1][1]:5.2f}")
    for f in os.listdir(SCR):
        os.remove(os.path.join(SCR, f))


if __name__ == "__main__":
    main()
