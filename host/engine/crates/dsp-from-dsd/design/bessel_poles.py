# SPDX-License-Identifier: MIT
"""Poles of the 4th-order Bessel low-pass with the -3.01 dB point at 1 rad/s, as used in src/design.rs.
Method: roots of the reverse Bessel polynomial in 60-digit arithmetic, then scaling. Cross-check: scipy.signal.bessel."""
import mpmath as mp
import numpy as np
from scipy import signal
mp.mp.dps = 60
n = 4
c = [mp.factorial(2 * n - k) / (mp.mpf(2) ** (n - k) * mp.factorial(k) * mp.factorial(n - k)) for k in range(n + 1)]  # s^k
roots = mp.polyroots(c[::-1], maxsteps=400, extraprec=400)
H = lambda w: abs(c[0] / mp.polyval(c[::-1], mp.mpc(0, w)))
w3 = mp.findroot(lambda w: H(w) - 1 / mp.sqrt(2), 2.1)
print("3 dB point of the delay-normalised filter:", mp.nstr(w3, 16))
own = sorted(((r / w3).real, (r / w3).imag) for r in roots if r.imag > 0)
sp = sorted((p.real, p.imag) for p in signal.bessel(n, 1, analog=True, output="zpk", norm="mag")[1] if p.imag > 0)
for (a, b), (x, y) in zip(own, sp):
    print(f"{mp.nstr(a, 15)}  {mp.nstr(b, 15)}   scipy differs by {float(abs(a - x) + abs(b - y)):.1e}")
