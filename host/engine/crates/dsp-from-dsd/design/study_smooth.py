# SPDX-License-Identifier: MIT
"""How to thin DSD out to 1/16 with weights that are never negative? Run: python3 design/study_smooth.py
A sliding average of 8 bits, several times in a row, brings DSD64 to 352.8 kHz; two-point sums there, with zeros near 176.4 kHz, guard the last halving.
What lies within 20 kHz of a multiple of 176.4 kHz folds onto the music."""
import numpy as np
f = np.arange(0, 1411.201, .01)                                   # kHz
box = np.sinc(f / 352.8) / np.sinc(f / 2822.4)
folds = (f >= 156.4) & (abs((f + 88.2) % 176.4 - 88.2) <= 20)
even = (f >= 332.8) & (abs((f + 176.4) % 352.8 - 176.4) <= 20)
dB = lambda x: 20 * np.log10(np.max(np.abs(x)))
print("six averages alone, 20 kHz around the multiples of 352.8 kHz: %.1f dB" % dB((box ** 6)[even]))
for boxes in (4, 5, 6, 7, 8):
    for sums in (6, 7):
        A = box ** boxes * np.cos(np.pi * f / 352.8) ** sums
        print(f"{boxes} averages, {sums} equal two-point sums          at 20 kHz {dB(A[2000]):6.2f}  folding {dB(A[folds]):7.1f}")
for boxes, zeros in ((4, 6), (6, 4), (6, 6)):
    for span in (20, 22, 24):
        A = box ** boxes
        for d in span * np.cos(np.pi * (np.arange(zeros // 2) + .5) / zeros):   # roots of a Chebyshev polynomial
            c = np.cos(2 * np.pi * d / 352.8)
            A = A * (c + np.cos(2 * np.pi * f / 352.8)) / (1 + c)
        print(f"{boxes} averages, {zeros} zeros spread over +-{span} kHz        at 20 kHz {dB(A[2000]):6.2f}  folding {dB(A[folds]):7.1f}")
