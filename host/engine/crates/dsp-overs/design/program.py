# SPDX-License-Identifier: MIT
"""Builds the example program `overs`, finds the older limiters' program, and runs either on arrays."""
import json, os, subprocess, sys, tempfile
import numpy as np
CRATE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
LEVEL = os.path.join(os.path.dirname(CRATE), "dsp-level", "design")
sys.path.insert(0, LEVEL)

def build():
    out = subprocess.run(["cargo", "build", "--release", "-j2", "--example", "overs", "--message-format=json"], cwd=CRATE, check=True, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True).stdout
    return next(j["executable"] for j in map(json.loads, out.splitlines()) if j.get("executable"))

EXE = build()
TMP = tempfile.mkdtemp(prefix="overs"); import atexit, shutil; atexit.register(shutil.rmtree, TMP)

def run(exe, y, rate, *options):
    """y: channels x samples."""
    a, b = os.path.join(TMP, "in"), os.path.join(TMP, "out")
    np.atleast_2d(y).T.astype("<f8").tofile(a)
    said = subprocess.run([exe, "limit", a, b, str(rate), str(len(np.atleast_2d(y))), *options], capture_output=True, text=True)
    if said.returncode: raise SystemExit(said.stderr)
    return np.fromfile(b, "<f8").reshape(-1, len(np.atleast_2d(y))).T, said.stdout.strip()

def overs(y, rate, *options): return run(EXE, y, rate, *options)
