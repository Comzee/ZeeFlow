# SPDX-License-Identifier: MIT
"""Why the converter works on branches: the cost of one long transform against that of many short ones.

A filter of N taps at the higher rate, U times up. Both ways take B new input samples per block and give U B outputs.

  long      the usual way: transform the zero-stuffed input (its spectrum is the input's own, repeated, so a
            transform of length K does), multiply K U / 2 bins, one inverse transform of length K U.
  branches  the filter is U filters of N / U taps: the same transform of length K, the same K U / 2 products, and
            U inverse transforms of length K.

The products are the same; the difference is one inverse transform of length K U against U of length K. By the count
of operations that is log2(K U) against log2(K) levels. On a real machine the long one also leaves the cache.
Times are the measured ones of this crate's own transform:

    cargo run --release --example transforms 6 24 | python3 branches.py
"""
import re, sys
from math import log2

half = {}  # microseconds for one transform one way, by log2 of the length
for line in sys.stdin:
    row = re.match(r"\s*(\d+)\s+([\d.]+)\s+[\d.]+ \|", line)
    if row:
        half[int(row[1])] = float(row[2]) / 2

PRODUCT = 8  # operations of a complex multiply and add
print("Transforms and products for one block with B = K / 2, per output sample; one partition (N / U = K / 2 taps per branch)")
print(f"{'U':>3}{'K':>9}{'taps N':>10} | {'operations: long':>17}{'branches':>10}{'ratio':>7} | {'transforms, measured ns: long':>30}{'branches':>10}{'ratio':>7}")
for up in (2, 4, 8, 16, 32):
    for lg in (12, 14, 17, 19):
        k, u = 1 << lg, int(log2(up))
        if lg + u not in half:
            continue
        outputs = up * k / 2
        ops = lambda n: 2.5 * n * log2(n)
        products = PRODUCT * k * up / 2
        long, short = ops(k) + ops(k * up) + products, ops(k) + up * ops(k) + products
        t_long, t_short = half[lg] + half[lg + u], (1 + up) * half[lg]
        print(f"{up:3}{k:9}{up * k // 2:10} | {long / outputs:17.1f}{short / outputs:10.1f}{long / short:7.2f} | "
              f"{t_long / outputs * 1e3:30.2f}{t_short / outputs * 1e3:10.2f}{t_long / t_short:7.2f}")

print("""
What the table leaves out, all in favour of branches:
 - a ratio like 160 / 147 needs no transform length with factors 3, 5 and 7;
 - nothing is computed for the samples that a downsampler drops;
 - the rounding error grows with the levels: U-fold shorter transforms save log2(U) of them;
 - the U inverse transforms are independent and can go to several threads;
 - the long spectrum of the output is never in memory.
What it costs: U D filters must be padded to whole partitions, so for short branches part of the room is wasted, and
bins are multiplied for all U D pairs of phases: for 160 / 147 one output needs 147 short products per partition.""")
