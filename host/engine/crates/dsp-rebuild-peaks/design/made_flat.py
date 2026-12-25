# SPDX-License-Identifier: MIT
"""The hardest test for "nothing where nothing was wrong": instruments alone in the file, through distorters that make flat or rounded tops because
the player wants them. 240 of them: guitar lines and chords, sine, triangle, saw and frequency-modulated oscillators; five curves; driven 3 to 30
times; some of the guitars behind a loudspeaker; at full scale, 0.8 and 0.5 of it.

usage: made_flat.py [SEED,..] [riff,chord,sine,tri,saw,fm] [RATE]       about 5 minutes for the eight seeds 1 to 8 at 44.1 kHz
prints what each process changed. A light drive makes a sound that is the same as a recording clipped by a few dB: no program can tell.
"""
import sys

import numpy as np
from scipy.signal import butter, sosfilt

import compare as C

FS = int(sys.argv[3]) if len(sys.argv) > 3 else 44100
CURVES = {
    "hard": lambda v: np.clip(v, -1, 1),
    "tanh": np.tanh,
    "asym": lambda v: np.where(v > 0, np.tanh(v), np.maximum(v, -0.6)),
    "atan": lambda v: np.arctan(v) * 2 / np.pi,
    "cubic": lambda v: np.where(abs(v) < 1.5, v - v ** 3 / 6.75, np.sign(v)),
}
CABINET = butter(3, [90, 4500], "bandpass", fs=FS, output="sos")


def strings(rng, seconds, length, decay, chord):
    n = int(seconds * FS)
    x, at = np.zeros(n), 0
    while at < n:
        m = min(int(length * FS * rng.uniform(0.7, 1.3)), n - at)
        t = np.arange(m) / FS
        f0 = 82.4 * 2 ** (rng.integers(0, 24) / 12)
        for q in [1, 1.5, 2] if chord else [1]:
            for h in range(1, 16):
                x[at:at + m] += np.sin(2 * np.pi * f0 * q * h * (1 + 1e-4 * h * h) * t + rng.uniform(0, 6.3)) / h * np.exp(-t * decay * (1 + 0.2 * h)) * (1 - np.exp(-t * 300))
        at += m
    return x / np.max(np.abs(x))


def oscillator(rng, seconds, kind, length):
    n = int(seconds * FS)
    x, at = np.zeros(n), 0
    while at < n:
        m = min(int(length * FS * rng.uniform(0.7, 1.3)), n - at)
        t = np.arange(m) / FS
        p = 2 * np.pi * 55 * 2 ** (rng.integers(0, 30) / 12) * t
        y = {"sine": np.sin(p), "tri": 2 / np.pi * np.arcsin(np.sin(p)), "saw": (p / np.pi) % 2 - 1, "fm": np.sin(p + 2 * np.sin(2 * p) * np.exp(-3 * t))}[kind]
        x[at:at + m] = y * (1 - np.exp(-t * 400)) * np.exp(-t * rng.choice([0.3, 1, 4]))
        at += m
    return x


if __name__ == "__main__":
    seeds = [int(s) for s in (sys.argv[1] if len(sys.argv) > 1 else "1,2,3,4,5,6,7,8").split(",")]
    kinds = (sys.argv[2] if len(sys.argv) > 2 else "riff,chord,sine,tri,saw,fm").split(",")
    wrong, all_ = [0, 0], 0
    for seed in seeds:
        rng = np.random.default_rng(seed)
        for kind in kinds:
            if kind in ("riff", "chord"):
                x = strings(rng, 3, rng.choice([0.25, 0.6, 1.5]), rng.choice([0.5, 2, 5]), kind == "chord")
            else:
                x = oscillator(rng, 3, kind, rng.choice([0.25, 0.6, 1.5]))
            for name, curve in CURVES.items():
                drive = float(rng.choice([3, 6, 12, 30]))
                y, where = curve(drive * x), ""
                if kind in ("riff", "chord") and rng.random() < 0.4:
                    y, where = sosfilt(CABINET, y), ", loudspeaker"
                y = np.round(y / np.max(np.abs(y)) * float(rng.choice([1, 0.8, 0.5])) * 32767) / 32768
                z = [C.through(w, y, FS)[0] for w in ("old", "new")]
                n = [int(np.sum(v != y)) for v in z]
                all_ += 1
                wrong = [w + (k > 0) for w, k in zip(wrong, n)]
                if n[1]:
                    print(f"seed {seed}: {kind} {name} x{drive:.0f}{where}: rebuild-peaks changed {n[1]} of {len(y)}, peak x{np.max(np.abs(z[1])) / np.max(np.abs(y)):.2f}", flush=True)
    print(f"of {all_} sounds declip changed {wrong[0]}, rebuild-peaks {wrong[1]}")
