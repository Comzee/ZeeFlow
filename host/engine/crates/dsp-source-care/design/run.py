# SPDX-License-Identifier: MIT
"""Glue between the studies and the Rust program."""
import json, os, subprocess, tempfile
import numpy as np
from corpus import SCRATCH

# the program: where cargo puts it, or wherever SOURCE_CARE says
EXE = os.environ.get("SOURCE_CARE", os.path.join(os.path.dirname(os.path.abspath(__file__)), *[".."] * 3, "target", "release", "examples", "source_care"))
os.makedirs(SCRATCH, exist_ok=True)


def _write(d, name, x):
    p = os.path.join(d, name)
    np.asarray(x, "<f8").tofile(p)
    return p


def scan(tracks, rate, channels=1):
    """Reports for a dict name -> samples (channels interleaved as (n, ch) arrays)."""
    out = {}
    with tempfile.TemporaryDirectory(dir=SCRATCH) as d:
        for name, x in tracks.items():
            p = _write(d, "a.f64", x)
            r = subprocess.run([EXE, "scan", str(rate), str(channels), p], check=True, capture_output=True, text=True).stdout
            out[name] = json.loads(r.splitlines()[0])
    return out


def through(args_before, x, rate, args_after=(), channels=1):
    """Run `source_care CMD.. RATE CH in out ..` and return the output."""
    with tempfile.TemporaryDirectory(dir=SCRATCH) as d:
        i, o = _write(d, "i.f64", x), os.path.join(d, "o.f64")
        subprocess.run([EXE, *args_before, str(rate), str(channels), i, o, *map(str, args_after)], check=True, capture_output=True)
        y = np.fromfile(o, "<f8")
    return y if channels == 1 else y.reshape(-1, channels)


def incidents(x, rate):
    with tempfile.TemporaryDirectory(dir=SCRATCH) as d:
        r = subprocess.run([EXE, "incidents", str(rate), "1", _write(d, "a.f64", x)], check=True, capture_output=True, text=True).stdout
    return np.array([[float(v) for v in l.split()[1:]] for l in r.splitlines()]).reshape(-1, 3)
