#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Real music through models of 44.1 kHz ADC decimators and SRCs: alias/true ratio near the band edge, and how well
the band edge can be fingerprinted blind from the 44.1 kHz result.

Input: a high-rate (96 or 192 kHz) recording, read as one channel (left), a segment `start` `dur` seconds.
Steps (all in float64 numpy; memory ~ a few hundred MB for 60 s at 192 kHz):
 1. Long-term spectrum of the source in bands (dB relative to the 0-20 kHz band power), and the spectral slope.
 2. Resample the segment to 88.2 kHz with SoX `rate -v -b 99.7` (keeps content to ~44 kHz), then for each ADC model
    (Remez fits of datasheet corners, as in adc_filter_aliasing.py) filter at 88.2 kHz and split the filtered signal
    by FFT mask into the part below 22.05 kHz ("true") and above ("alias"), decimate each by 2, and report the
    alias/true power ratio in 18-19, 19-20, 20-21, 21-21.5, 21.5-22.05 kHz.
 3. Blind band-edge estimate from the 44.1 kHz output alone: fit log-PSD over 12-18 kHz against log f with a line,
    extrapolate, and read where the residual first falls below -3, -10, -20 dB. Compared with the model's true
    -3/-10/-20 dB points (from |H|).
 4. The same estimate on SoX -h, SoX -v -s and FFmpeg default conversions 96/192 -> 44.1 kHz of the same segment.
Computed here, on public Live Music Archive recordings (see sources.md). Run:
  python3 real_music_band_edge.py FILE.flac START DUR
"""
import os
import subprocess
import sys
import numpy as np
from scipy import signal
from scipy.io import wavfile

SCR = "/var/tmp/scratch12"
FS2, FS = 88200, 44100

MODELS = {
    "half-band 0.4535/0.5465 100dB": (0.4535, 0.5465, 100),
    "Cirrus 0.47/0.58 95dB": (0.47, 0.58, 95),
    "AKM AK5578 sharp 0.458/0.581": (22.0 / 48, 27.9 / 48, 85),
    "TI PCM4222 low-delay 0.4167/0.5833": (0.4167, 0.5833, 90),
}


def design(pb, sb, att_db):
    ds = 10 ** (-att_db / 20)
    dp = ds if abs(pb + sb - 1) < 1e-9 else 10 ** (0.005 / 20) - 1
    n = 31
    while n < 2001:
        try:
            h = signal.remez(n, [0, pb / 2, sb / 2, 0.5], [1, 0], weight=[1 / dp, 1 / ds], fs=1.0, maxiter=200)
        except Exception:
            n += 2
            continue
        w, H = signal.freqz(h, worN=1 << 15, fs=1.0)
        if np.abs(H[w >= sb / 2]).max() <= ds * 1.05 and np.abs(np.abs(H[w <= pb / 2]) - 1).max() <= dp * 1.5:
            return h
        n += 2
    return h


def sox(inp, out, args):
    subprocess.run(["sox", "-D", inp, "-e", "floating-point", "-b", "32", out] + args, check=True,
                   capture_output=True)


def read(path):
    fs, x = wavfile.read(path)
    return fs, x.astype(np.float64)


def psd(x, fs):
    f, p = signal.welch(x, fs, nperseg=16384, noverlap=8192, window="blackmanharris")
    return f, p


def band_db(f, p, lo, hi, ref):
    s = p[(f >= lo) & (f < hi)].sum()
    return 10 * np.log10(s / ref + 1e-300)


def split_decimate(y):
    """y at 88.2 kHz -> (true, alias) at 44.1 kHz by FFT masking at 22.05 kHz."""
    Y = np.fft.rfft(y)
    f = np.fft.rfftfreq(len(y), 1 / FS2)
    lo = np.fft.irfft(np.where(f < FS / 2, Y, 0), len(y))
    hi = np.fft.irfft(np.where(f >= FS / 2, Y, 0), len(y))
    return lo[::2], hi[::2]


def blind_edge(x, fs=FS):
    """Residual of the 44.1k PSD against a trend fitted on 12-18 kHz (line in log f), smoothed over ~200 Hz.
    Returns (first f > 18 kHz where the residual < -3/-10/-20 dB, residual at 19/20/20.5/21/21.5/22 kHz)."""
    f, p = psd(x, fs)
    L = 10 * np.log10(p + 1e-300)
    sel = (f >= 12000) & (f <= 18000)
    c = np.polyfit(np.log10(f[sel]), L[sel], 1)
    r = L - np.polyval(c, np.log10(np.maximum(f, 1)))
    k = max(1, int(200 / (f[1] - f[0])))
    r = np.convolve(r, np.ones(k) / k, mode="same")
    out = []
    for th in (-3, -10, -20):
        idx = np.where((f > 18000) & (r < th))[0]
        out.append(f[idx[0]] if len(idx) else float("nan"))
    at = [r[np.argmin(np.abs(f - q))] for q in (19000, 20000, 20500, 21000, 21500, 21950)]
    return out, at


def true_edges(h):
    f = np.linspace(15000, 22050, 7051)
    _, H = signal.freqz(h, worN=f, fs=FS2)
    g = 20 * np.log10(np.abs(H) + 1e-300)
    return [f[np.argmax(g < th)] if np.any(g < th) else float("nan") for th in (-3, -10, -20)]


def main():
    path, start, dur = sys.argv[1], float(sys.argv[2]), float(sys.argv[3])
    os.makedirs(SCR, exist_ok=True)
    seg = f"{SCR}/seg.wav"
    sox(path, seg, ["remix", "1", "trim", str(start), str(dur)])
    fs0, x = read(seg)
    print(f"File {os.path.basename(path)}, {fs0} Hz, segment {start}-{start+dur} s, left channel, "
          f"peak {20*np.log10(np.max(np.abs(x))):.1f} dBFS")
    f, p = psd(x, fs0)
    ref = p[(f >= 20) & (f < 20000)].sum()
    bands = [(20, 1000), (1000, 10000), (10000, 16000), (16000, 20000), (20000, 22050), (22050, 26000),
             (26000, 32000), (32000, 48000), (48000, 70000), (70000, 96000)]
    print("1. Source band power rel. 0.02-20 kHz:")
    for lo, hi in bands:
        if hi <= fs0 / 2:
            print(f"   {lo/1000:6.2f}-{hi/1000:6.2f} kHz: {band_db(f, p, lo, hi, ref):7.1f} dB "
                  f"(mean PSD {10*np.log10(p[(f>=lo)&(f<hi)].mean()):7.1f} dB/bin)")
    s88 = f"{SCR}/s88.wav"
    sox(seg, s88, ["rate", "-v", "-b", "99.7", str(FS2)])
    _, x88 = read(s88)
    print("2./3. ADC models at 44.1 kHz: alias/true (dB) in 18-19, 19-20, 20-21, 21-21.5, 21.5-22.05 kHz; "
          "blind edge estimate vs true -3/-10/-20 dB points (kHz)")
    eb = [(18000, 19000), (19000, 20000), (20000, 21000), (21000, 21500), (21500, 22050)]
    for name, (pb, sb, att) in MODELS.items():
        h = design(pb, sb, att)
        y = signal.fftconvolve(x88, h, mode="same")
        tr, al = split_decimate(y)
        ft, pt = psd(tr, FS)
        fa, pa = psd(al, FS)
        rat = [10 * np.log10(pa[(fa >= lo) & (fa < hi)].sum() / (pt[(ft >= lo) & (ft < hi)].sum() + 1e-300) + 1e-300)
               for lo, hi in eb]
        est, at = blind_edge(tr + al)
        te = true_edges(h)
        print(f"   {name:36s} " + " ".join(f"{v:6.1f}" for v in rat)
              + " | est " + "/".join(f"{v/1000:.2f}" for v in est) + " true " + "/".join(f"{v/1000:.2f}" for v in te)
              + " | resid 19/20/20.5/21/21.5/21.95k " + " ".join(f"{v:5.1f}" for v in at))
    print("4. SRCs from the source rate to 44.1 kHz, blind edge estimate -3/-10/-20 dB (kHz):")
    for name, args in [("sox -h", ["rate", "-h", str(FS)]), ("sox -v -s", ["rate", "-v", "-s", str(FS)]),
                       ("sox -v -b 90", ["rate", "-v", "-b", "90", str(FS)])]:
        o = f"{SCR}/o.wav"
        sox(seg, o, args)
        _, z = read(o)
        est, at = blind_edge(z)
        print(f"   {name:12s} est " + "/".join(f"{v/1000:.2f}" for v in est) + " | resid " + " ".join(f"{v:5.1f}" for v in at))
    o = f"{SCR}/o.wav"
    subprocess.run(["ffmpeg", "-v", "error", "-y", "-i", seg, "-af", "aresample=44100", "-c:a", "pcm_f32le", o],
                   check=True)
    _, z = read(o)
    est, at = blind_edge(z)
    print(f"   {'ffmpeg swr':12s} est " + "/".join(f"{v/1000:.2f}" for v in est) + " | resid " + " ".join(f"{v:5.1f}" for v in at))
    # reference: the source itself, trend residual above 18 kHz (no 44.1k filter): the music's own HF shape
    _, at = blind_edge(x, fs0) if fs0 else (None, None)
    print(f"   {'source (no filter)':12s} resid " + " ".join(f"{v:5.1f}" for v in at))
    for fn in os.listdir(SCR):
        os.remove(os.path.join(SCR, fn))


if __name__ == "__main__":
    main()
