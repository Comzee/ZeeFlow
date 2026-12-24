# SPDX-License-Identifier: MIT
"""Is the closed-form half-band filter of Zahradnik et al. the minimax filter?  Evaluates the coefficients they print
(Tables of zahradnik2011, 8 decimals) and the same taps after rescaling the odd ones (computed here).
Usage: python3 -I zahradnik_check.py zahradnik2011-halfband-journal.txt     (text of the PDF; standard library only)"""
import math
import re
import sys
from collections import defaultdict

g = defaultdict(dict)
for a, b, v in re.findall(r"(?<![\d.])(\d{1,3})\s*,\s*(\d{1,3})\s+(-?0\.\d{6,10})", open(sys.argv[1]).read()):
    g[int(a) + int(b)][int(a)] = float(v)
db = lambda x: -20 * math.log10(abs(x))
for S, wp in ((158, 0.4502), (206, 0.4752)):
    d = g[S]
    assert len(d) == (S + 2) // 4
    n = 40000
    e = [2 * sum(v * math.cos((S / 2 - a) * math.pi * wp * i / n) for a, v in d.items()) - 0.5 for i in range(n + 1)]
    hi, lo = max(e), min(e)
    k = 0.5 / (0.5 + (hi + lo) / 2)                 # scale of the odd taps that centres the ripple on 1
    e2 = [k * (x + 0.5) - 0.5 for x in e]
    print(f"N = {S+1}, passband to {wp} pi: error between {lo:.3e} and {hi:.3e}; as published {db(max(abs(hi), abs(lo))):.2f} dB; "
          f"odd taps times {k:.8f}: {db(max(abs(x) for x in e2)):.2f} dB")
