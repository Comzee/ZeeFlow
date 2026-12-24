#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Is high-pass dither safe inside a noise shaper?  Wannamaker (1997, Cor. 5.3) says: iid mRPDF dither filtered by
G with c0 a non-zero integer and m >= 2 is sufficient; high-pass dither made from the difference of two RPDF samples
(m = 1) is not, and his Fig. 5.7 shows input-dependent error spectra with a one-tap feedback coefficient of -0.5.
Here: loop  u = x + d + sum_k f_k e[n-k],  y = round(u),  e = y - (x + sum_k f_k e[n-k])  (error incl. dither),
total error eps = y - x.  Shapers: one-tap f = (-0.5,) [W97's example: NTF 1 - 0.5 z^-1 ... sign convention as in
the thesis is not recoverable from the OCR; both signs are run].  Dithers: iid TPDF; HP-RPDF r[n]-r[n-1]; HP-TPDF t[n]-t[n-1].
Static inputs x = 0, 0.25, 0.5 LSB.  Reported: total-error variance, and the largest band-averaged (32 bins of 512)
ratio between the error PSD at x and at x = 0, in dB (scatter of this statistic with these lengths: ~0.3 dB).
Run: python3 hpdither_check.py"""
import numpy as np

rng = np.random.default_rng(7)
N = 1 << 18
SEG = 1024

def loop(f, x, mode):
    u1 = rng.random(N + 1) - 0.5
    u2 = rng.random(N + 1) - 0.5
    if mode == "iid TPDF":
        d = (u1 + u2)[1:]
    elif mode == "HP-RPDF":
        d = u1[1:] - u1[:-1]
    else:
        t = u1 + u2
        d = t[1:] - t[:-1]
    fb = np.zeros(len(f)); eps = np.empty(N)
    for n in range(N):
        s = float(np.dot(f, fb))
        y = np.round(x + s + d[n])
        e = y - (x + s)
        fb[1:] = fb[:-1]; fb[0] = e
        eps[n] = y - x
    return eps

def psd(v):
    k = len(v) // SEG; w = np.hanning(SEG); P = 0
    for j in range(k):
        s = v[j * SEG:(j + 1) * SEG]
        P = P + np.abs(np.fft.rfft((s - s.mean()) * w)) ** 2
    return P / k

def main():
    for f in ((-0.5,), (0.5,)):
        for mode in ("iid TPDF", "HP-RPDF", "HP-TPDF"):
            ref = None; out = []
            for x in (0.0, 0.25, 0.5):
                e = loop(np.array(f), x, mode)
                P = psd(e)[1:513].reshape(16, 32).mean(axis=1)
                if ref is None:
                    ref = P; out.append(f"x={x}: var {e.var():.4f} mean {e.mean():+.4f}")
                else:
                    r = 10 * np.log10(P / ref)
                    out.append(f"x={x}: var {e.var():.4f} mean {e.mean():+.4f} max|PSD/PSD(x=0)| {np.abs(r).max():.2f} dB")
            print(f"f={f} {mode:9s}: " + " | ".join(out))

if __name__ == "__main__":
    main()
