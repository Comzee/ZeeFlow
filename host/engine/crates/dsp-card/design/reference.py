# SPDX-License-Identifier: MIT
"""High-precision values the Rust tests compare with. Writes tests/data/roots.txt."""
import os, random
from mpmath import mp, mpf, cospi, sinpi, nstr
mp.dps = 40
random.seed(1)
with open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "../tests/data/roots.txt"), "w") as f:
    for i in range(600):
        n = 2 ** random.randint(3, 22)
        k = random.randrange(n) if i % 4 else (random.choice([1, 2, 3]) * n // 8 + random.choice([-1, 0, 1])) % n
        f.write(f"{k} {n} {nstr(cospi(mpf(2 * k) / n), 25)} {nstr(sinpi(mpf(2 * k) / n), 25)}\n")
print("roots.txt written")
