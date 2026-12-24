# SPDX-License-Identifier: MIT
"""dsp-15: how many 30-bit NTT primes an exact convolution needs at each coefficient depth (computed here).
Usage: python3 ntt_primes.py"""
from math import log2, ceil
def isp(n):
    d, s = n - 1, 0
    while d % 2 == 0: d //= 2; s += 1
    for a in (2, 3, 5, 7, 11, 13, 17, 19, 23, 29, 31, 37):
        if n == a: return True
        x = pow(a, d, n)
        if x in (1, n - 1): continue
        for _ in range(s - 1):
            x = x * x % n
            if x == n - 1: break
        else: return False
    return True
for e, top, name in ((23, 30, "30-bit, length 2^23"), (24, 50, "50-bit, length 2^24")):
    P = []
    c = (1 << top) // (1 << e)
    while c > 0 and len(P) < 12:
        p = c * (1 << e) + 1
        if p < (1 << top) and isp(p): P.append(p)
        c -= 1
    acc = 0; print(name, "largest primes:", ", ".join(map(str, P[:9])))
    cum = []
    for p in P: acc += log2(p); cum.append(acc)
    for inb, B in ((24, 48), (24, 128), (24, 168), (24, 256), (128, 128), (168, 168)):
        need = (inb - 1) + B + log2(8.7) + 1
        k = next((i + 1 for i, v in enumerate(cum) if v > need), None)
        print("   %d-bit input x Q%d taps: %.1f bits needed (max |y| and sign), %s primes" % (inb, B, need, k))
