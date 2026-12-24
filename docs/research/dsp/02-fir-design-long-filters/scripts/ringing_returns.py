# SPDX-License-Identifier: MIT
"""(1) Ringing extent of million-tap Kaiser filters; (2) diminishing returns: rms
reconstruction error of full-band content versus length (topic 02, computed here).

(1) Pre-ringing extent = time before the peak during which |h| exceeds a threshold relative to the peak.
(2) For a white input filling 0..fs_in/2 the error power of a Nyquist-cutoff windowed sinc against the ideal
    (brick-wall) interpolator, relative to the signal power, is  e2 = 2 * kappa * L / N  with
    kappa = int_0^inf (T(b)^2 + T(b)^2) db ... in bins; i.e. kappa = 2*int_0^inf T(b)^2 db, bin = fs/N.
    So error power falls 3 dB per doubling of N.  kappa is computed from winlaw.tail().
Usage: python3 ringing_returns.py"""
import sys
import numpy as np
sys.argv = [sys.argv[0], "4096", "64"]
import winlaw as W
import kernel_lib as K

FS = 705600.0
print("# (1) pre-ringing extent at 705.6k (ms before the peak with |h| above the threshold)")
print("#   filter                       -60 dB   -100 dB  -120 dB  -144 dB  -200 dB  -240 dB  half-length")
for name, (h, N) in (("Kaiser b=28, fc 21025", K.kaiser(16, 28.0, 21025.0)),
                     ("Kaiser b=21.3, fc 21025", K.kaiser(16, 21.3, 21025.0))):
    c = int(np.argmax(np.abs(h)))
    a = np.abs(h[:c]) / np.abs(h[c])
    row = []
    for t in (-60, -100, -120, -144, -200, -240):
        idx = np.nonzero(a > 10 ** (t / 20))[0]
        row.append((c - idx[0]) / FS * 1e3 if len(idx) else 0.0)
    print(f"  {name:32s}" + "".join(f"{v:9.1f}" for v in row) + f"{c/FS*1e3:9.1f}")
    del h
print("# (2) kappa = 2*int T^2 db (bins) and the rms error of white full-band input at L=16 for N taps")
print("#   window              kappa     N=65536   N=1,048,560  N=16,777,216   (dB re signal)")
from scipy.signal import windows as sw
for name, w in (("rectangular", np.ones(W.M + 1)), ("kaiser b=21.3", np.kaiser(W.M + 1, 21.3)),
                ("kaiser b=28", np.kaiser(W.M + 1, 28.0)), ("HFT248D", W.fixed["HFT248D"] if False else
                 W.cosum([1, -1.985844164102, 1.791176438506, -1.282075284005, 0.667777530266, -0.240160796576,
                          0.056656381764, -0.008134974479, 0.000624544650, -0.000019808998, 0.000000132974], W.M)),
                ("lanczos", np.sinc(np.linspace(-1, 1, W.M + 1))), ("tukey 0.5", sw.tukey(W.M + 1, 0.5)),
                ("hann", sw.hann(W.M + 1))):
    b, T = W.tail(w)
    db = b[1] - b[0]
    kappa = 2 * np.sum(T ** 2) * db
    errs = [10 * np.log10(2 * kappa * 16 / N) for N in (65536, 1048560, 16777216)]
    print(f"  {name:18s} {kappa:8.4f}  " + "  ".join(f"{e:10.1f}" for e in errs))
