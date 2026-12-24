#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""The word-length and shaper question on many random ladders: a fifth-order shaper, (1-z^-1)^5 ("NS5"), against TPDF.
705.6k, 997 Hz.  Static ladders: offset binary at 100 / 10 / 1 ppm, sign-magnitude
at 100 ppm; 12 random ladders each, medians.  Columns: in-band error (dBFS) / level error (dB).
Then per-toggle injection (illustrative scale, weight-scaled 10 ps) and toggles per second for each output word."""
import numpy as np
from ladderlib import *
f0 = 997.0; n = 1 << 17; t = np.arange(n)/FS; rng = np.random.default_rng(15)
W = [("24b TPDF", 24, 0), ("24b NS5", 24, 5), ("20b NS5", 20, 5), ("18b NS5", 18, 5), ("16b NS5", 16, 5), ("16b TPDF", 16, 0)]
print("total noise of each output word (dBFS re full-scale sine), 705.6k, 997 Hz at -60 dBFS")
x = 10**(-60/20)*(HALF-1)*np.sin(2*np.pi*f0*t)
for nm, b, o in W:
    e = shape(x, rng, b, o) - x; print(f"   {nm:10s} {20*np.log10(e.std()/HALF*np.sqrt(2)):7.1f} dBFS   rms {e.std():9.1f} LSB24")
lad = []
for s in (1e-4, 1e-5, 1e-6):
    lad.append((f"OB {s*1e6:.0f}ppm", [(lambda e: (lambda c: ob(c, e)))(rng.normal(0, s, NB)) for _ in range(12)]))
lad.append(("SM 100ppm", [(lambda p, q: (lambda c: sm(c, p, q)))(rng.normal(0, 1e-4, NB-1), rng.normal(0, 1e-4, NB-1)) for _ in range(12)]))
print("\nmedian in-band error / median |level error| over 12 ladders")
print("level  word        " + "".join(f"{l[0]:>20s}" for l in lad))
for db in (-20, -60, -90, -110):
    amp = 10**(db/20)*(HALF-1); x = amp*np.sin(2*np.pi*f0*t)
    for nm, b, o in W:
        c = shape(x, rng, b, o); row = []
        for _, fs_ in lad:
            r = np.array([inband(c + f(c), f0, FS, amp) for f in fs_]); row.append((np.median(r[:, 0]), np.median(np.abs(r[:, 1]))))
        print(f"{db:5d}  {nm:10s}  " + "".join(f"{a:11.1f} /{g:6.2f} " for a, g in row), flush=True)
print("\nper-toggle injection, weight-scaled (10 ps x weight), -60 dBFS tone: in-band error dBFS and toggles/s")
q = 10e-12*FS; amp = 10**(-60/20)*(HALF-1); x = amp*np.sin(2*np.pi*f0*t)
for nm, b, o in W:
    c = shape(x, rng, b, o); out = []
    for kind in ("OB", "SM"):
        u = c + HALF if kind == "OB" else np.abs(c); a = np.zeros(n); tg = 0
        for k in range(NB):
            for part in ((u >> k) & 1,) if kind == "OB" else (((u >> k) & 1)*(c >= 0), ((u >> k) & 1)*(c < 0)):
                d = np.abs(np.diff(part, prepend=part[0])); a += d*q*2.0**k; tg += d.sum()
        out += [inband(a, f0)[0], tg/n*FS]
    print(f"   {nm:10s}  OB {out[0]:7.1f} dBFS {out[1]:9.2e}/s    SM {out[2]:7.1f} dBFS {out[3]:9.2e}/s")
