# SPDX-License-Identifier: MIT
"""Candidate C1, completely specified and compared with a million-tap Kaiser filter (computed here).
Kernel: h[n] = (2 fc/fs) sinc(2 fc n/fs) w(2n/(N-1)), w = Kaiser(beta), fs = 705,600, N odd, taps computed in 80 bits
and rounded once.  Response by a 2^22 FFT.  The long reference: 1,048,559 taps, Kaiser beta 28.0316, cutoff 21,025 Hz, on a 2^23 grid.
Usage: python3 c1_spec.py"""
import numpy as np
import kernel_lib as K
from c1_spec_lib import FS, L, i0l, kai, kaiser_kernel, resp, ring, size

mx, Nm = K.kaiser(16, 28.0316, 21025.0)
mx /= mx.sum()
fm, Hm = resp(mx, 1 << 23)
rm = ring(mx)
stepm = np.cumsum(mx).max()
fp, fst = 21017.0, 22050.0
fc = (fp + fst) / 2
print("# 1. the published candidate and the corrected one: passband 0-21,017 Hz, stopband from 22,050 Hz, fc 21,533.5 Hz")


def report(N, beta, fp, fst, tag):
    fc = (fp + fst) / 2
    h = kaiser_kernel(N, beta, fc)
    f, H = resp(h)
    pe = np.abs(H[f <= fp] - 1).max(); se = np.abs(H[f >= fst]).max()
    # white-spectrum difference against the long filter over 0..22,050 Hz (input band), relative to the input power
    Hi = np.interp(fm[fm <= 22050], f, H)
    d2 = np.mean((Hi - Hm[fm <= 22050]) ** 2)
    band = np.mean(((Hi - Hm[fm <= 22050]) ** 2) * (fm[fm <= 22050] < 21000))
    r = ring(h)
    print(f"{tag:26s} N={N:7d} ({(N+1)/16:7.1f}/phase) beta={beta:8.4f}: pass err {20*np.log10(pe):7.1f} dB, stop "
          f"{20*np.log10(se):7.1f} dB, latency {(N-1)/2/FS*1e3:7.3f} ms, step peak {np.cumsum(h).max():.4f}, diff from "
          f"long filter on white input {10*np.log10(d2):6.1f} dB (below 21 kHz {10*np.log10(band):6.1f})")
    print("      pre-ringing ms above -40/-60/-80/-100/-120/-144/-200 dB: " + " ".join(f"{v:.2f}" for v in r), flush=True)
    return f, H, h


print(f"long filter: N={Nm}, latency {Nm/2/FS*1e3:.2f} ms, step peak {stepm:.4f}; pre-ringing " + " ".join(f"{v:.2f}" for v in rm))
report(12207, 28.0, fp, fst, "published (beta 28)")
N, b = size(260.0, fst - fp)
f, H, h = report(N, b, fp, fst, "law, exactly 260 dB")
for extra in (2, 4, 8, 16):
    report(N + extra, b, fp, fst, f"  +{extra}")
print("# 2. response of the corrected C1 and of the long filter, dB")
for q in (20000, 21000, 21017, 21020, 21025, 21030, 21032.3, 21050, 21100, 21200, 21300, 21400, 21533.5, 21600, 21700,
          21800, 21900, 22000, 22050, 23000, 24100):
    a = 20 * np.log10(max(abs(np.interp(q, f, H)), 1e-300)); m = 20 * np.log10(max(abs(np.interp(q, fm, Hm)), 1e-300))
    print(f"   {q:9.1f} Hz   C1 {a:12.7f}   long {m:12.7f}    image at {44100-q:8.1f} Hz: C1 "
          f"{20*np.log10(max(abs(H[int(round((44100-q)/FS*(1<<22)))]),1e-300)):8.1f}")
print("# 3. depth: same edges, other depths")
for A in (100, 120, 140, 160, 180, 200, 220, 240, 260):
    n, bb = size(float(A), fst - fp)
    report(n, bb, fp, fst, f"A = {A} dB")
print("# 4. width: 260 dB, passband 21,017 Hz, stopband moved in towards the long filter")
for w in (1033, 700, 500, 300, 200, 100, 50, 25, 12.03):
    n, bb = size(260.0, w)
    if n < 1100000:
        report(n, bb, fp, fp + w, f"width {w} Hz")
print("# 5. removing what the long filter removes: passband 20,000, stopband 21,032 Hz")
n, bb = size(260.0, 1032.0)
report(n, bb, 20000.0, 21032.0, "20.0/21.032 kHz")
