#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Do the 16 extracted MQA render kernels have the B-spline structure that Stuart & Craven (JAES 2019) describe?
A two-scale B-spline upsampler of order m contributes the factor (1+z^-1)^m, i.e. m zeros at z = -1; the paper's
"flattener" is what remains. For every x2 kernel (96 -> 192 kHz):
  - moments M_j = |sum h[k] (-1)^k k^j| / (sum|h| n^j), j = 0..3: m = number of leading moments below 1e-5. (The
    kernels' own grain is about 1e-7, as if they had been stored in 24-bit words, so an exact zero reads ~1e-7.)
  - R(z) = H(z)/((1+z^-1)/2)^2, by least squares: length, residual, largest zero modulus (< 1 = minimum phase),
    gain at 20 and 48 kHz (the "flattener" that corrects the triangle's droop; -0.95 dB at 20 kHz, -6.02 at 48)
Then the kernels that turn x2 into x4 and x2 into x8, one least-squares kernel for all 16 filters together.
Input: Rullgard's render-filters.txt (path as argument). Computed here."""
import sys
import numpy as np
from mqa_render_filters import parse, gdb

F = parse(sys.argv[1])
print(" f  n   M0      M1      M2      M3     m | R taps  resid   max|zero|  R gain at 20k / 48k dB | total 20k / 48k dB")
for i, d in F.items():
    h = d["x2"]
    n = len(h)
    k = np.arange(n)
    S = np.sum(np.abs(h))
    M = [abs(np.sum(h * (-1.0) ** k * (k / n) ** j)) / S for j in range(4)]
    m = next((j for j, v in enumerate(M) if v > 1e-5), 4)
    A = np.zeros((n, n - 2))
    for j in range(n - 2):
        A[j:j + 3, j] = [0.25, 0.5, 0.25]
    r, *_ = np.linalg.lstsq(A, h, rcond=None)
    z = np.max(np.abs(np.roots(r)))
    g, t = gdb(r, [20e3, 48e3], 192e3), gdb(h, [20e3, 48e3], 192e3)
    print(f"{i:2d} {n:2d} " + " ".join(f"{v:.1e}" for v in M) + f"  {m} |  {n-2:2d}    {np.max(np.abs(A@r-h)):.0e}   {z:6.3f}      "
          f"{g[0]:+6.2f} / {g[1]:+6.2f}         | {t[0]:+.2f} / {t[1]:+.2f}")
print("triangle alone: %.2f dB at 20 kHz, %.2f dB at 48 kHz" % tuple(gdb(np.array([.25, .5, .25]), [20e3, 48e3], 192e3)))


def common(a, b, L):
    rows, rhs = [], []
    for d in F.values():
        u = np.zeros(L * (len(d[a]) - 1) + 1)
        u[::L] = d[a]
        T = len(d[b]) - len(u) + 1
        A = np.zeros((len(d[b]), T))
        for j in range(T):
            A[j:j + len(u), j] = u
        rows.append(A)
        rhs.append(d[b])
    A, y = np.vstack(rows), np.concatenate(rhs)
    c, *_ = np.linalg.lstsq(A, y, rcond=None)
    print(f"{a} -> {b}: one {len(c)}-tap kernel for all 16 filters, worst residual {np.max(np.abs(A@c-y)):.1e}; kernel x{L}:")
    print("   ", np.array2string(L * c, precision=5, suppress_small=True, max_line_width=110))


print()
common("x2", "x4", 2)
common("x2", "x8", 4)

print("\nZeros of R(z) in +-z pairs: factors in z^-2 only, i.e. the patent's 'legacy unflattener' merged into the renderer")
print(" f  pairs found (z^2 values, pair mismatch)  | unflattener gain at 20k/48k dB | what is left: taps, gain 20k/48k dB")
for i, d in F.items():
    h = d["x2"]
    n = len(h)
    A = np.zeros((n, n - 2))
    for j in range(n - 2):
        A[j:j + 3, j] = [0.25, 0.5, 0.25]
    r, *_ = np.linalg.lstsq(A, h, rcond=None)
    z = list(np.roots(r))
    pairs = []
    while z:
        a = z.pop(0)
        if not z:
            break
        e = [abs(a + b) for b in z]
        j = int(np.argmin(e))
        if e[j] < 0.02 * max(abs(a), 1e-6):
            pairs.append((a, z.pop(j)))
    U = np.array([1.0])
    for a, b in pairs:
        U = np.convolve(U, [1.0, 0.0, a * b])       # (1 - a z^-1)(1 + a z^-1) = 1 - a^2 z^-2
    U = np.real(U)
    U = U / np.sum(U)
    q = np.array([complex(x) for x in np.roots(r) if not any(abs(x - p) < 1e-9 for pr in pairs for p in pr)])
    rest = np.real(np.poly(q)) if len(q) else np.array([1.0])
    rest = rest / np.sum(rest)
    gu, gr = gdb(U, [20e3, 48e3], 192e3), gdb(rest, [20e3, 48e3], 192e3)
    txt = ", ".join(f"{-a*b:.4f} ({abs(a+b):.0e})" for a, b in pairs) or "none"
    print(f"{i:2d}  {txt:58s} | {gu[0]:+.2f}/{gu[1]:+.2f} | {len(rest):2d}, {gr[0]:+.2f}/{gr[1]:+.2f}")

print("\nComparison with the legacy flattener printed in WO2015/189533: 1.660575124/(1 + 0.6108508622 z^-2 + 0.0497242615 z^-4)")
print("  its poles in z^2:", np.round(np.sort(np.roots([1, 0.6108508622, 0.0497242615])), 6),
      " (filters 0, 11, 12 above)")
leg = np.array([1, 0, 0.6108508622, 0, 0.0497242615]) / (1 + 0.6108508622 + 0.0497242615)
for i in (0, 11, 12):
    h = F[i]["x2"]
    A = np.zeros((len(h), len(h) - 4))
    for j in range(len(h) - 4):
        A[j:j + 5, j] = leg
    c, *_ = np.linalg.lstsq(A, h, rcond=None)
    print(f"  filter {i}: divided by the patent's unflattener, worst residual {np.max(np.abs(A@c-h)):.1e}; quotient",
          np.round(c, 5))
corr = np.convolve([0.25, 0.5, 0.25], [4.3132, -5.3770, 2.4788, -0.4151])
print("  patent's decoder for the 6-tap encoder without unflattener, (1,2,1)/4 * corrector:", np.round(corr, 5))

print("\nImplied droop of the encoder's downsampler at 20 kHz (192 kHz side), if the end-to-end response is flat there:")
print("  -(triangle + rest) + 0.31 dB (sinc^2 from 192k to continuous time) + 0.16 dB (patent's analogue allowance)")
d6 = np.array([0.0633, 0.2321, 0.3434, 0.2544, 0.0934, 0.0134])
print("  candidates: B-spline order 2..6 = " + ", ".join(f"{m*20*np.log10(np.cos(np.pi*20/192)):.2f}" for m in range(2, 7))
      + f"; patent 6-tap = {gdb(d6, 20e3, 192e3)[0]:.2f} dB")
post = -40 * np.log10(np.sinc(20 / 192)) + 0.162
U20 = {0: -2.31, 1: 0.74, 2: 0, 3: -0.89, 4: -1.41, 5: -1.45, 6: -1.92, 7: -1.92, 8: -1.92, 9: -2.77, 10: -5.17, 11: -2.31,
       12: -2.31, 13: 0, 14: 0, 15: -1.96}
for i, d in F.items():
    if U20[i] < 0:
        print(f"  filter {i:2d}: {-(gdb(d['x2'], 20e3, 192e3)[0] - U20[i]) + post:+.2f} dB")
