#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""nupols_cost.py: cheapest non-uniform partition of a 2^20-tap filter at x16 (705.6 kHz) for a given block latency,
by dynamic programming over (offset, block size) as in Garcia 2002, with the flop model of cost_calc.py:
  a level of P partitions of B taps costs per output sample  F(B) + 8 P (B+1)/B,  F(B) = 2 rfft(2B)/B = 10 log2(2B)
  (with spectral replication the forward FFT runs at 1/16 of the size: F = 5 log2(2B) + (5/16) log2(2B/16)).
Block sizes B = 2^j B0, never decreasing. A level of block B may start at offset d only if its result is ready in time:
  'min'   d >= B - B0      (the transform is done in zero time: lower bound on cost)
  'garcia' d >= B         (his own constraint)
  'clear' d >= 2B - B0     (the level has one whole period of its own to compute: realisable with threads, Gardner / Garcia)
Run: python3 nupols_cost.py > nupols_cost.out
"""
from math import log2
from functools import lru_cache
import sys
sys.setrecursionlimit(100000)
N = 1 << 20; FS = 705600.0
def F(B, rep): return 5 * log2(2 * B) + (5 / 16 * log2(max(2 * B / 16, 1)) if rep else 5 * log2(2 * B))
def mac(B): return 8 * (B + 1) / B
def upols(B, rep): return F(B, rep) + mac(B) * N / B
def solve(B0, rule, rep, maxB=1 << 20, N=N, F=F, mac=mac):
    J = int(log2(maxB / B0)); need = lambda B: 0 if B == B0 else {"min": B - B0, "clear": 2 * B - B0, "garcia": B}[rule]
    # shortest path over (offset in units of B0 where a new level starts, last block exponent); every start is a multiple of B0
    @lru_cache(None)
    def best(d, j):                 # filter covered up to d (taps), last level used 2^j B0; cost of the rest
        if d >= N: return 0.0, ()
        out = (1e99, ())
        for k in range(j + 1, J + 1):
            B = B0 << k
            if d < need(B): break
            # run this level until some later level k2 may start, or to the end: candidate stops are need(B2) for B2 > B
            stops = {N} | {max(need(B0 << k2), d + B) for k2 in range(k + 1, J + 1)}
            for s in stops:
                P = -(-(min(s, N) - d) // B); e = d + P * B
                c, t = best(min(e, N), k); c += F(B, rep) + mac(B) * P
                if c < out[0]: out = (c, ((B, P),) + t)
        return out
    return best(0, -1)
gc, gt = solve(256, "garcia", 0, maxB=1 << 17, N=131072, F=lambda B, rep: 6 * log2(2 * B), mac=lambda B: 4.0)
print(f"check against Garcia 2002 (131,072 taps, block 256, k = 1.5, his cost model): {gc:.1f} multiply-adds, " + " ".join(f"{p}x{b}" for b, p in gt) + "  (paper: 304, 8x256 7x2048 7x16384)")
print(f"2^20 taps, 705.6 kHz, flops per output sample (GFLOP/s per channel); uniform vs best non-uniform partition")
for B0 in (64, 256, 1024, 4096, 16384, 65536):
    for rep in (0, 1):
        u = upols(B0, rep); r = []
        for rule in ("min", "clear"):
            c, t = solve(B0, rule, rep); r.append(f"{rule}: {c:7.1f} ({c*FS/1e9:.3f}) " + " ".join(f"{p}x{b}" for b, p in t))
        print(f"  B0={B0:6d} ({B0/FS*1e3:6.2f} ms) {'repl' if rep else 'OLS '} uniform {u:9.1f} ({u*FS/1e9:7.3f}) | " + " | ".join(r))
