#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Spectral forensics on a real 24/96 recording and on fakes made from it.

Variants (all ending at 96 kHz, one channel, 40 s):
  original           the recording
  from 44.1k         sox rate -v 44.1k, then sox rate -v 96k (a CD-sourced "hi-res")
  from 48k           sox rate -v 48k, back to 96k
  from 44.1k/16 sh   44.1k, 16-bit with SoX shaped dither (-s), back to 96k
  from MP3 320       44.1k, LAME CBR 320 (ffmpeg libmp3lame), decoded, back to 96k
  from MP3 128       same at 128 kbit/s
  from AAC 256       44.1k, ffmpeg native AAC 256 kbit/s, decoded, back to 96k
For each: band powers (dB re 0.02-20 kHz) in 16-19, 19-20.5, 20.5-22, 22-24, 24-30, 30-48 kHz, and a cliff
estimate: the highest frequency at which the 200 Hz-smoothed long-term PSD is still more than 10 dB above the
median PSD of 40-47 kHz (the file's own floor), and an 'edge': the highest frequency where the smoothed PSD is
within 40 dB of its median over 12-15 kHz. Computed here.
Run: python3 forensics_demo.py FILE96.flac START
"""
import os
import subprocess
import sys
import numpy as np
from scipy import signal
from scipy.io import wavfile

SCR = "/var/tmp/scratch12"


def sh(cmd):
    subprocess.run(cmd, check=True, capture_output=True)


def sox(i, o, *args):
    sh(["sox", "-D", i, "-e", "floating-point", "-b", "32", o] + list(args))


def read(p):
    fs, x = wavfile.read(p)
    x = x.astype(np.float64)
    return fs, x if x.ndim == 1 else x[:, 0]


def analyse(x, fs):
    f, p = signal.welch(x, fs, nperseg=16384, noverlap=8192, window="blackmanharris")
    ref = p[(f >= 20) & (f < 20000)].sum()
    bands = [(15000, 17000), (17000, 19000), (19000, 20500), (20500, 22000), (22000, 24000), (24000, 30000), (30000, 47000)]
    bp = [10 * np.log10(p[(f >= lo) & (f < hi)].sum() / ref + 1e-300) for lo, hi in bands]
    L = 10 * np.log10(p + 1e-300)
    k = max(1, int(200 / (f[1] - f[0])))
    Ls = np.convolve(L, np.ones(k) / k, mode="same")
    floor = np.median(L[(f >= 40000) & (f <= 47000)])
    idx = np.where((Ls > floor + 10) & (f > 5000) & (f < 47000))[0]
    cliff = f[idx[-1]] if len(idx) else float("nan")
    mid = np.median(L[(f >= 12000) & (f <= 15000)])
    j = np.where((Ls > mid - 40) & (f > 5000) & (f < 47000))[0]
    edge40 = f[j[-1]] if len(j) else float("nan")
    return bp, (cliff, edge40), floor


def main():
    src, start = sys.argv[1], sys.argv[2]
    os.makedirs(SCR, exist_ok=True)
    o = f"{SCR}/o96.wav"
    sox(src, o, "remix", "1", "trim", start, "40")
    v = {"original": o}
    sox(o, f"{SCR}/a44.wav", "rate", "-v", "44100"); sox(f"{SCR}/a44.wav", f"{SCR}/f44.wav", "rate", "-v", "96000")
    v["from 44.1k"] = f"{SCR}/f44.wav"
    sox(o, f"{SCR}/a48.wav", "rate", "-v", "48000"); sox(f"{SCR}/a48.wav", f"{SCR}/f48.wav", "rate", "-v", "96000")
    v["from 48k"] = f"{SCR}/f48.wav"
    sh(["sox", "-D", f"{SCR}/a44.wav", "-b", "16", f"{SCR}/a16.wav", "dither", "-s"])
    sox(f"{SCR}/a16.wav", f"{SCR}/f16.wav", "rate", "-v", "96000")
    v["from 44.1k/16 shaped"] = f"{SCR}/f16.wav"
    for name, args in [("from MP3 320", ["-c:a", "libmp3lame", "-b:a", "320k"]),
                       ("from MP3 128", ["-c:a", "libmp3lame", "-b:a", "128k"]),
                       ("from AAC 256", ["-c:a", "aac", "-b:a", "256k"])]:
        ext = "mp3" if "MP3" in name else "m4a"
        enc = f"{SCR}/enc.{ext}"
        sh(["ffmpeg", "-v", "error", "-y", "-i", f"{SCR}/a44.wav"] + args + [enc])
        sh(["ffmpeg", "-v", "error", "-y", "-i", enc, "-c:a", "pcm_f32le", f"{SCR}/dec.wav"])
        out = f"{SCR}/f_{ext}_{args[-1]}.wav"
        sox(f"{SCR}/dec.wav", out, "rate", "-v", "96000")
        v[name] = out
    print(f"{'variant':24s} band power dB re 0.02-20k: 15-17 17-19 19-20.5 20.5-22 22-24 24-30 30-47k | cliff floor+10 / edge (12-15k level -40 dB) kHz | floor 40-47k (dB/bin)")
    for name, path in v.items():
        fs, x = read(path)
        bp, cliff, floor = analyse(x, fs)
        print(f"{name:24s} " + " ".join(f"{b:7.1f}" for b in bp) + f" | {cliff[0]/1000:6.2f} / {cliff[1]/1000:6.2f} | {floor:7.1f}")
    for fn in os.listdir(SCR):
        os.remove(os.path.join(SCR, fn))


if __name__ == "__main__":
    main()
