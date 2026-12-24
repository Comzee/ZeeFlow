#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Do the bit errors of a real ladder DAC simply add up?  Published measured levels of a 16-bit DAC (PINACL group,
github.com/eielsen/DAC-Linearisation, "16bit_NI_card"; two channels).  Shaper: (1-z^-1)^3.  usage: script <level_measurements.mat>
A. superposition: each bit's measured step in 400 random settings of the other bits.
B. a shaper that feeds back (none / one weight per bit / 15 top segments + 12 weights / the full table)."""
import sys, numpy as np
from scipy.io import loadmat
ML = np.asarray(loadmat(sys.argv[1])["ML"], float)
if ML.shape[0] < ML.shape[1]: ML = ML.T
print("levels", ML.shape); N = 65536; H = 32768; FS = 705600.0; c = np.arange(N); rng = np.random.default_rng(8)
bits = ((c[:, None] >> np.arange(16)) & 1).astype(float)
top = (c >> 12)[:, None] >= np.arange(1, 16)[None, :]
def fit(A, y): return A @ np.linalg.lstsq(A, y, rcond=None)[0]
one = np.ones((N, 1)); n = 1 << 16; t = np.arange(n)/FS; f0 = 997.0
def run(x, tab, d):
    e1 = e2 = e3 = 0.0; y = np.empty(n, int); T = tab.tolist(); X = x.tolist(); D = d.tolist()
    for i in range(n):
        v = X[i] - 3*e1 + 3*e2 - e3; q = int(np.floor(v + D[i] + 0.5)); q = min(max(q, -H), H-1); y[i] = q
        e3 = e2; e2 = e1; e1 = T[q + H] - v
    return y
def nd(y):
    M = np.stack([np.sin(2*np.pi*f0*t), np.cos(2*np.pi*f0*t), np.ones(n)], 1); r = y - M @ np.linalg.lstsq(M, y, rcond=None)[0]
    w = np.blackman(n); P = np.abs(np.fft.rfft(r*w))**2/np.sum(w**2)*2/n; f = np.fft.rfftfreq(n, 1/FS)
    return 10*np.log10(P[(f > 20) & (f < 20000)].sum()/(0.5*H*H))
for ch in range(2):
    a, b = np.polyfit(c, ML[:, ch], 1); L = (ML[:, ch] - b)/a          # best-fit straight line, in LSB, code 0..65535
    print(f"\nchannel {ch+1}: INL rms {np.std(L-c):.3f}, max {np.abs(L-c).max():.2f} LSB")
    print(" A. bit: mean step error / spread over settings of the other bits (rms, LSB)")
    out = []
    for k in range(15, 7, -1):
        u = rng.integers(0, N, 400) & ~(1 << k); s = L[u | (1 << k)] - L[u] - 2.0**k; out.append(f"{k}: {s.mean():+.2f}/{s.std():.2f}")
    print("   " + "  ".join(out))
    models = [("plain shaper (codes)", c.astype(float)), ("one weight per bit", fit(np.hstack([one, bits]), L)),
              ("15 segments + 12 weights", fit(np.hstack([one, top, bits[:, :12]]), L)), ("full table", L)]
    print(" B. feedback model              model error rms    N+D dBFS at -60 / -20 / -1 dBFS")
    for nm, m in models:
        r = []
        for db in (-60, -20, -1):
            x = 10**(db/20)*(H-20)*np.sin(2*np.pi*f0*t); d = rng.random(n) - rng.random(n); r.append(nd(L[run(x, m - H, d) + H] - H))
        print(f"    {nm:26s} {np.std(L-m):8.3f} LSB        " + " / ".join(f"{v:7.1f}" for v in r), flush=True)
