# SPDX-License-Identifier: MIT
"""Two stages against one, by frequency.  Three windowed-sinc filters are each sampled at 256 x 44.1 kHz
(one stage) and at 8 or 16 x 44.1 kHz (first of two), then followed by the light filter.

The claim to check (derived in docs/dsp/resampling.md "The light second filter"), for a first stage at rate fm that samples the
same continuous filter G as the single stage does:
   pair - single = light filter's error, at most 2.8e-12 |G| (-231 dB) for all of G below fm/8 and its images,
                 + what of G lies above fm/8, where it is the chosen filter's own stopband, times at most 2.8.
The second part folds at the rate fm, so it can appear at any frequency, the audio band included.

usage: pair_against_single.py RESAMPLE_PROGRAM"""
import subprocess
import sys
import tempfile
import numpy as np

N, fs, total = 1 << 20, 44100, 256
db = lambda x: 20 * np.log10(np.maximum(np.abs(x).max(), 1e-20))
f = np.fft.rfftfreq(N, 1 / (fs * total))
bands = [(0, 20e3), (20e3, 22.05e3), (22.05e3, 44.1e3), (44.1e3, 176.4e3), (176.4e3, 6e6)]


def run(d, *more):
    subprocess.run([sys.argv[1], f"{d}/in", f"{d}/out", "--from", str(fs), "--to", str(fs * total), "--write-taps", f"{d}/t", *more],
                   check=True, stderr=subprocess.DEVNULL)


def response(h, centre):
    H = np.fft.rfft(h, N) / total
    return H * np.exp(2j * np.pi * np.arange(N // 2 + 1) * centre / N)


print("Largest value in each band, dB re the passband")
print("filter                first stage   what              " + "".join(f"{a / 1e3:7.4g}-{b / 1e3:<7.4g}" for a, b in bands) + "kHz")
with tempfile.TemporaryDirectory() as d:
    open(f"{d}/in", "wb").write(np.zeros(8).tobytes())
    for name, opts in [("steep, 217 dB", ("128", "0.9", "23")), ("steep, 117 dB", ("128", "0.9", "12")), ("gentle, 217 dB", ("24", "1.0", "23"))]:
        opts = ("--periods", opts[0], "--cut", opts[1], "--beta", opts[2])
        run(d, *opts)
        single = np.fromfile(f"{d}/t0.f64")
        S = response(single, len(single) // 2)
        for flag, first in (("--two-stage", 8), ("--two-stage-dsd", 16)):
            run(d, flag, *opts)
            a, b = np.fromfile(f"{d}/t0.f64"), np.fromfile(f"{d}/t1.f64")
            step = total // first
            spread = np.zeros(len(a) * step)
            spread[::step] = a
            P = np.fft.rfft(spread, N) * np.fft.rfft(b, N) / total
            P *= np.exp(2j * np.pi * np.arange(N // 2 + 1) * ((len(a) // 2) * step + 8 * step) / N)
            for what, v in (("single stage", S), ("pair", P), ("pair - single", P - S)):
                if what == "single stage" and first == 16:
                    continue
                cells = "".join(f"{db(v[(f >= lo) & (f < hi)]):15.1f}" for lo, hi in bands)
                print(f"{name:22s} {'-' if what == 'single stage' else str(first) + 'x':>6s}      {what:14s} {cells}")
