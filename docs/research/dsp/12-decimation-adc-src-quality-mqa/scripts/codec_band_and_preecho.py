#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Bandwidth and pre-echo of one PC's lossy encoders.  Usage: python3 codec_band_and_preecho.py HIRES_MUSIC SCRATCH   (needs ffmpeg, sox)
1. 40 s of a 24/96 stereo recording is made into a full-band 44.1 kHz file (SoX -v -s), encoded and decoded; the decoded file is aligned
   by cross-correlation and compared band by band: level change, and error relative to the source.  "Edge": highest 250 Hz band whose level is
   within 6 dB of the source.
2. Pre-echo: 40 bursts of decaying white noise (peak about -6 dBFS, 25 ms decay) out of near silence (-96 dBFS noise), at onset times that
   do not repeat relative to the codec's blocks.  Error power in windows before each onset, relative to the burst's power in its first 5 ms:
   mean over bursts and the worst burst.
A generated burst is a worst case, not music.  Computed here."""
import os
import subprocess
import sys
import numpy as np
from scipy import signal
from scipy.io import wavfile

SRC, D = sys.argv[1], sys.argv[2]; FS = 44100
run = lambda *a: subprocess.run(a, check=True, capture_output=True)
ENC = [("MP3 128 CBR", "mp3", ["-c:a", "libmp3lame", "-b:a", "128k"]), ("MP3 192 CBR", "mp3", ["-c:a", "libmp3lame", "-b:a", "192k"]),
       ("MP3 256 CBR", "mp3", ["-c:a", "libmp3lame", "-b:a", "256k"]), ("MP3 320 CBR", "mp3", ["-c:a", "libmp3lame", "-b:a", "320k"]),
       ("MP3 V0", "mp3", ["-c:a", "libmp3lame", "-q:a", "0"]), ("MP3 V2", "mp3", ["-c:a", "libmp3lame", "-q:a", "2"]),
       ("AAC 128 (FFmpeg)", "m4a", ["-c:a", "aac", "-b:a", "128k"]), ("AAC 256 (FFmpeg)", "m4a", ["-c:a", "aac", "-b:a", "256k"]),
       ("Vorbis q3", "ogg", ["-c:a", "libvorbis", "-q:a", "3"]), ("Vorbis q6", "ogg", ["-c:a", "libvorbis", "-q:a", "6"]), ("Vorbis q9", "ogg", ["-c:a", "libvorbis", "-q:a", "9"]),
       ("Opus 96", "opus", ["-c:a", "libopus", "-b:a", "96k"]), ("Opus 160", "opus", ["-c:a", "libopus", "-b:a", "160k"]), ("Opus 256", "opus", ["-c:a", "libopus", "-b:a", "256k"]),
       ("AC-3 448", "ac3", ["-c:a", "ac3", "-b:a", "448k"])]


def codec(x, ext, args):
    wavfile.write(f"{D}/i.wav", FS, x.astype(np.float32)); e = f"{D}/e.{ext}"
    run("ffmpeg", "-v", "error", "-y", "-i", f"{D}/i.wav", *args, e)
    kb = os.path.getsize(e) * 8 / (len(x) / FS) / 1000
    run("ffmpeg", "-v", "error", "-y", "-i", e, "-af", "aresample=44100:resampler=soxr:precision=28:cutoff=0.997", "-c:a", "pcm_f32le", f"{D}/o.wav")
    y = wavfile.read(f"{D}/o.wav")[1].astype(float); n = min(len(x), len(y), FS * 20)
    c = signal.fftconvolve(y[:n, 0], x[:n, 0][::-1]); lag = int(np.argmax(np.abs(c))) - (n - 1)
    y = y[lag:] if lag >= 0 else np.vstack([np.zeros((-lag, 2)), y]); m = min(len(x), len(y)); return x[:m], y[:m], lag, kb


run("sox", "-D", SRC, "-e", "floating-point", "-b", "32", f"{D}/m.wav", "trim", "60", "40", "gain", "-3", "rate", "-v", "-s", "44100")
mus = wavfile.read(f"{D}/m.wav")[1].astype(float)[:, :2]
rng = np.random.default_rng(3); L = FS * 14; b = rng.normal(0, 10 ** (-96 / 20), (L, 2)); on = (np.arange(40) * 14700 + 14000 + rng.integers(0, 2304, 40)).astype(int)
for o in on:
    n = 11000; e = np.exp(-np.arange(n) / (0.025 * FS)); b[o:o + n] += (rng.uniform(-0.5, 0.5, n) * e)[:, None]
W = [(0, 1), (1, 2.5), (2.5, 5), (5, 10), (10, 20), (20, 40)]
psd = lambda x: signal.welch(x, FS, nperseg=8192, window="blackmanharris")
BD = [(14, 16), (16, 18), (18, 20), (20, 21.5)]
print("encoder            kbit/s  edge  | level change 14-16 / 16-18 / 18-20 / 20-21.5 kHz, dB | error re source 1-4 / 4-10 / 10-16 kHz, dB || pre-echo mean (worst) dB re the attack, ms before the onset:")
print(" " * 110 + "".join(f"{a:g}-{c:g}".rjust(15) for a, c in W))
for name, ext, args in ENC:
    x, y, lag, kb = codec(mus, ext, args); f, X = psd(x[:, 0]); _, Y = psd(y[:, 0]); _, E = psd((y - x)[:, 0])
    B = lambda P, a, c: P[(f >= a * 1000) & (f < c * 1000)].sum()
    q = np.arange(8000, 22000, 250); r = np.array([10 * np.log10(B(Y, a / 1000, (a + 250) / 1000) / B(X, a / 1000, (a + 250) / 1000) + 1e-12) for a in q]); ok = np.flatnonzero(r > -6); edge = (q[ok[-1]] + 250) / 1000
    x2, y2, lag2, _ = codec(b, ext, args); er = (y2 - x2)[:, 0]; pre = np.zeros((len(on), len(W)))
    for i, o in enumerate(on):
        if o + 220 > len(er): pre[i] = np.nan; continue
        ref = np.mean(x2[o:o + 220, 0] ** 2)
        for j, (a, c) in enumerate(W): pre[i, j] = np.mean(er[o - int(c * 44.1):o - int(a * 44.1)] ** 2) / ref
    lv = " / ".join(f"{10*np.log10(B(Y, a, c)/B(X, a, c)+1e-12):6.1f}" for a, c in BD); ee = " / ".join(f"{10*np.log10(B(E, a, c)/B(X, a, c)):5.1f}" for a, c in ((1, 4), (4, 10), (10, 16)))
    print(f"{name:18s} {kb:5.0f}  {edge:5.2f}  | {lv} | {ee} ||" + "".join(f"{10*np.log10(np.nanmean(pre[:, j])+1e-14):7.0f} ({10*np.log10(np.nanmax(pre[:, j])+1e-14):4.0f})" for j in range(len(W))), flush=True)
