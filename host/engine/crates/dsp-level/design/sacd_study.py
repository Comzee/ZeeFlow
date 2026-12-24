# SPDX-License-Identifier: MIT
"""The guard with SACD peaks: how long may a peak stay between 0 dB and +3.10 dB SACD?

Two rules of the Scarlet Book part 2, Annex D.3:
peaks at most 20/28 of full modulation (+3.10 dB SACD), and the L-Level, a peak-hold with 258 ms decay followed by a 64 ms
low-pass, at most +1.51 dB SACD. The first is the ceiling. This script feeds bursts of a 1 kHz tone, 6 dB and 20 dB
too loud, of many lengths and spacings, on top of a steady tone at 0 dB, and reads the L-Level of what comes out.
Run at 176.4 kHz: the limiter's timing is the same at every rate. 1.0 = 0 dB SACD = 50 % modulation.
"""
import os, subprocess, sys, tempfile
import numpy as np
from scipy.signal import lfilter
from level_program import EXE
FS = 176400;
T = tempfile.gettempdir(); A, B = f"{T}/sacd_a", f"{T}/sacd_b"

def l_level(y):
    """Peak per 0.25 ms, then the two time constants. Dense enough: the tone peaks every 0.5 ms; the hold bridges it."""
    d = FS/44; p = np.abs(y[:len(y)//44*44]).reshape(-1, 44).max(1); a = np.exp(-1/(0.258*d)); h = 0.0; o = np.empty(len(p))
    for i, v in enumerate(p): h = v if v > h*a else h*a; o[i] = h
    b = np.exp(-1/(0.064*d)); return lfilter([1-b], [1, -b], o).max()

def run(grace, x):
    x.astype("<f8").tofile(A)
    subprocess.run([EXE, "limit", A, B, str(FS), "1", "peaks", f"grace={grace}"], check=True, capture_output=True)
    return np.fromfile(B, "<f8")

t = np.arange(int(3*FS))/FS; tone = np.sin(2*np.pi*1000*t)
print("grace ms   highest L-Level, dB SACD (limit +1.51)   highest peak (limit 1.428571)   worst case")
for grace in (5, 10, 20, 30, 50):
    worst = (-99, ""); peak = 0
    for db in (6, 20):
        for on, every in ((1, 50), (5, 50), (10, 100), (30, 200), (50, 300), (100, 600), (300, 1000), (2000, 3000)):
            env = np.where((t*1000 % every) < on, 10**(db/20), 1.0); env[:FS//2] = 1.0
            y = run(grace, tone*env); peak = max(peak, np.abs(y).max())
            worst = max(worst, (20*np.log10(l_level(y)), f"+{db} dB for {on} ms every {every} ms"))
    print(f"{grace:8d}   {worst[0]:10.2f} {'':33s} {peak:.6f} {'':14s} {worst[1]}"); sys.stdout.flush()
