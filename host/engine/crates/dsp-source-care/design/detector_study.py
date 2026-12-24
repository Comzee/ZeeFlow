# SPDX-License-Identifier: MIT
"""Hits and false alarms of the incident counter. Each cell is the count in one 40 s track.

usage: detector_study.py PART KIND[,KIND..]      PART: converters | after | noise | predict
converters: nine last filters, no processing after them
after     : what is done to a file later: dither, clipping, limiting, codecs, upsampling
noise     : no music at all: steady noise, tones, silence (needs no KIND)
predict   : does the count foretell what a non-apodizing upsampler leaves? For each file the loudest image above
            22.05 kHz after doubling the rate with a half-band filter and with an apodizing one, dB re the file's peak
"""
import sys
import numpy as np
from scipy import signal
import corpus as c
import run


def up2(x, times, passband=0.4535, stop=0.4995):
    """A clean upsampler (steep, closed at the old edge)."""
    h = c._kaiser(passband, stop, 130, float(times)) * times
    z = np.zeros(len(x) * times)
    z[::times] = x
    return signal.oaconvolve(z, h, mode="same")


def table(rows, title):
    print(title)
    names = list(next(iter(rows.values())).keys())
    print(f"{'':18s}" + "".join(f"{n[:12]:>13s}" for n in names))
    for k, r in rows.items():
        print(f"{k:18s}" + "".join(f"{v:>13}" for v in r.values()), flush=True)


def converters(kinds):
    rows = {}
    conv = c.converters()
    for kind in kinds:
        for seed in range(3):
            r = run.scan({n: c.cached_44k1(kind, seed, n) for n in conv}, 44100)
            rows[f"{kind}{seed}"] = {n: f"{v['incidents']} {v['top'].split()[0]}" for n, v in r.items()}
    table(rows, "incidents and class of the top band, per converter")


def after(kinds):
    rows = {}
    for kind in kinds:
        x = c.cached(kind, 0)
        clean, fold, full = (c.cached_44k1(kind, 0, n) for n in ("nonaliasing_adc", "halfband_adc", "sharp_full_src"))
        at44 = {
            "clean+16bit": c.dither16(clean), "clean+shaped": c.dither16(clean, shaped=True), "fold+16bit": c.dither16(fold), "fold+shaped": c.dither16(fold, shaped=True),
            "clean+clip3": c.clip(clean / 0.9 * 0.97, 3), "clean+clip6": c.clip(clean / 0.9 * 0.97, 6), "clean+limit6": c.limiter(clean, 6)[0], "clean+soft6": c.softclip(clean, 6),
            "clean mp3 128": c.codec(clean, 44100, ["-c:a", "libmp3lame", "-b:a", "128k"], "mp3"), "clean mp3 320": c.codec(clean, 44100, ["-c:a", "libmp3lame", "-b:a", "320k"], "mp3"),
            "clean aac 256": c.codec(clean, 44100, ["-c:a", "aac", "-b:a", "256k"], "m4a"), "clean vorbis6": c.codec(clean, 44100, ["-c:a", "libvorbis", "-q:a", "6"], "ogg"),
            "fold mp3 128": c.codec(fold, 44100, ["-c:a", "libmp3lame", "-b:a", "128k"], "mp3"), "fold mp3 320": c.codec(fold, 44100, ["-c:a", "libmp3lame", "-b:a", "320k"], "mp3"),
            "fold aac 256": c.codec(fold, 44100, ["-c:a", "aac", "-b:a", "256k"], "m4a"),
        }
        hi = {"true 88.2k": signal.oaconvolve(x, c._STAGE1, mode="same")[::2], "clean up 88.2k": up2(clean, 2), "fold up 88.2k": up2(fold, 2, 0.4535, 0.5465), "full up 88.2k": up2(full, 2, 0.488, 0.4995)}
        r = run.scan(at44, 44100) | run.scan(hi, 88200)
        r |= {"true 176.4k": run.scan({"a": x}, 176400)["a"]}
        for n, v in r.items():
            rows.setdefault(n, {})[kind] = f"{v['incidents']} {v['top'].replace('Upsampled { from_hz: ', 'Up').replace('Empty { above_hz: ', 'E').rstrip(' }')}"
    table(rows, "incidents and class, clean = non-aliasing converter, fold = half-band converter")


def noise(_):
    rng = np.random.default_rng(5)
    n = 44100 * 240
    t = np.arange(n) / 44100
    z = np.zeros(n)
    late = np.concatenate([np.zeros(44100), np.ones(n - 44100)])
    q = {
        "silence": z, "16-bit TPDF": c.dither16(z), "16-bit TPDF from 1 s": c.dither16(z) * late, "white -20 dBFS": 0.1 * rng.standard_normal(n), "white -60 dBFS": 1e-3 * rng.standard_normal(n),
        "violet -40 dBFS": 1e-2 * np.diff(rng.standard_normal(n + 1)), "16-bit shaped, 60 s": c.dither16(z[: 44100 * 60], shaped=True),
        "997 Hz": 0.5 * np.sin(2 * np.pi * 997 * t), "21.9 kHz tone": 0.1 * np.sin(2 * np.pi * 21900 * t), "19 kHz pilot + hiss": 0.01 * np.sin(2 * np.pi * 19000 * t) + 1e-4 * rng.standard_normal(n),
        "sweep 20 Hz-22 kHz": 0.5 * signal.chirp(t, 20, 240, 22000, "logarithmic"),
    }
    for k, v in run.scan(q, 44100).items():
        print(f"{k:24s} incidents {v['incidents']:4d}  top {v['top']}", flush=True)


def predict(kinds):
    from scipy.ndimage import uniform_filter1d
    half, apod = c._kaiser(0.4535, 0.5465, 120, 2.0) * 2, c._kaiser(0.417, 0.5, 120, 2.0) * 2
    high = signal.firwin(601, 22050, window=("kaiser", 11), fs=88200, pass_zero=False)

    def image(x, h):
        z = np.zeros(2 * len(x))
        z[::2] = x
        y = signal.oaconvolve(signal.oaconvolve(z, h, mode="same"), high, mode="same")
        return 10 * np.log10(np.max(uniform_filter1d(y * y, 44)) * 2 / np.max(np.abs(x)) ** 2 + 1e-30)

    for kind in kinds:
        for name in ("halfband_adc", "early_stop58_adc", "sharp_full_src", "empty_top_src", "nonaliasing_adc"):
            x = c.cached_44k1(kind, 2, name)
            n = run.scan({"a": x}, 44100)["a"]["incidents"]
            print(f"{kind:12s}{name:18s} incidents {n:4d}   loudest image: half-band {image(x, half):7.1f} dB, apodizing {image(x, apod):7.1f} dB", flush=True)


if __name__ == "__main__":
    globals()[sys.argv[1]](sys.argv[2].split(",") if len(sys.argv) > 2 else None)
