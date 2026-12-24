# SPDX-License-Identifier: MIT
"""Why these numbers? Builds the crate with one constant changed at a time and measures what that does.

usage: sweep.py counter CONSTANT VALUE [VALUE..]      constants of src/edge.rs
       sweep.py declip  CONSTANT VALUE [VALUE..]      constants of src/declip.rs or clip.rs
counter: `hits` = counts in six 40 s tracks through a half-band converter (one per kind of music);
         `false` = counts in the same tracks through two converters that fold nothing and leave the top empty, and in
         twelve minutes of steady noise (white, violet, 16-bit dither); `bright` = counts for 158 bursts of noise that
         is flat to 44 kHz, the hardest case there is, through the converter that closes from 20 to 22 kHz.
declip : mean gain in dB on the clipped samples of the six tracks, 3 and 6 dB over; `runs` = cut-off tops "found" in
         twelve tracks that were never clipped, rounded to 16 bits; seconds for all declipping.
"""
import os, re, shutil, subprocess, sys, time
import numpy as np
from scipy import signal
import corpus as c
import run

HERE = os.path.dirname(os.path.abspath(__file__))


def build(name, value):
    d = os.path.join(run.SCRATCH, f"sweep-{os.getpid()}")
    shutil.rmtree(d, ignore_errors=True)
    shutil.copytree(os.path.join(HERE, *[".."] * 3), d, ignore=shutil.ignore_patterns("target"))
    hit = 0
    for f in ("edge.rs", "declip.rs", "clip.rs"):
        p = os.path.join(d, "crates", "dsp-source-care", "src", f)
        s = open(p).read()
        s, n = re.subn(rf"(const {name}: [^=]*= ).*?;", lambda m: f"{m[1]}{value};", s)
        hit += n
        open(p, "w").write(s)
    assert hit == 1, f"{name} found {hit} times"
    target = os.path.join(run.SCRATCH, f"sweep-target-{sys.argv[1]}")
    env = dict(os.environ, CARGO_TARGET_DIR=target)
    subprocess.run(["cargo", "build", "--release", "--quiet", "-p", "dsp-source-care", "--example", "source_care"], cwd=d, env=env, check=True)
    exe = os.path.join(run.SCRATCH, f"sweep-exe-{os.getpid()}")
    shutil.copy(os.path.join(target, "release", "examples", "source_care"), exe)
    shutil.rmtree(d)
    run.EXE = exe


def counter():
    n = lambda k, name: run.scan({"a": c.cached_44k1(k, 1, name)}, 44100)["a"]["incidents"]
    hits = [n(k, "halfband_adc") for k in c.KINDS]
    clean = [n(k, "empty_top_src") + n(k, "nonaliasing_adc") for k in c.KINDS]
    rng = np.random.default_rng(9)
    m = 44100 * 240
    noise = {"w": 1e-2 * rng.standard_normal(m), "v": 1e-2 * np.diff(rng.standard_normal(m + 1)), "d": c.dither16(np.zeros(m), 3)}
    steady = sum(r["incidents"] for r in run.scan(noise, 44100).values())
    burst = 1e-5 * rng.standard_normal(88200 * 40)
    for at in range(22050, len(burst) - 22050, 22050):
        burst[at:at + 22050] += 0.2 * rng.standard_normal(22050) * np.exp(-np.arange(22050) / 1764)
    bright = run.scan({"a": signal.oaconvolve(burst, c.converters()["empty_top_src"], mode="same")[::2]}, 44100)["a"]["incidents"]
    return f"hits {sum(hits):4d} {hits}   false: clean converters {sum(clean):3d}, steady noise {steady}, bright {bright}"


def declip():
    gain, runs, spent = {3: [], 6: []}, 0, 0.0
    for k in c.KINDS:
        for seed in (1, 2):
            x = c.cached_44k1(k, seed, "sharp_full_src")
            x = x / np.max(np.abs(x)) * 0.97
            runs += run.scan({"a": c.dither16(x)}, 44100)["a"]["clipped_runs"]
            if seed == 2:
                continue
            for drive in (3, 6):
                t = x * 10 ** (drive / 20)
                y = np.clip(t, -0.97, 0.97)
                t0 = time.time()
                z = run.through(["declip"], y, 44100)
                spent += time.time() - t0
                m = np.abs(t) > 0.97
                gain[drive].append(10 * np.log10(np.sum((y - t)[m] ** 2) / np.sum((z - t)[m] ** 2)))
    return f"gain +3 dB {np.mean(gain[3]):5.2f}  +6 dB {np.mean(gain[6]):5.2f}  worst {min(gain[3] + gain[6]):5.2f}   runs {runs}   {spent:4.1f} s"


if __name__ == "__main__":
    what, name, values = sys.argv[1], sys.argv[2], sys.argv[3:]
    for v in values:
        build(name, v)
        print(f"{name:12s} = {v:18s} {globals()[what]()}", flush=True)
    os.remove(run.EXE)
