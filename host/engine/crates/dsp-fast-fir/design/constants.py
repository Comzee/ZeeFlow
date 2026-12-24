# SPDX-License-Identifier: MIT
"""The constants in the code, checked with mpmath, and the length of the Taylor series in roots.rs."""
from mpmath import mp, mpf, pi, factorial, floor, log

mp.prec = 300


def bits(x):
    return float(log(abs(x), 2))


print("TWO_PI in roots.rs")
hi = float(2 * pi)
lo = float(2 * pi - mpf(hi))
print(f"  hi {hi!r}   lo {lo!r}   left over 2^{bits(2 * pi - mpf(hi) - mpf(lo)):.1f}")
assert (hi, lo) == (6.283185307179586, 2.4492935982947064e-16)

print("\nSeries of sine and cosine up to an eighth of a turn, x = pi/4: first term left out against the terms kept")
for terms in (12, 13, 14, 15, 16):
    # The loop in roots.rs runs k = 1..=terms: the cosine keeps x^(2 terms), the sine x^(2 terms + 1).
    cos = (pi / 4) ** (2 * terms + 2) / factorial(2 * terms + 2)
    sin = (pi / 4) ** (2 * terms + 3) / factorial(2 * terms + 3)
    print(f"  k up to {terms}: cosine 2^{bits(cos):.0f}, sine 2^{bits(sin):.0f}{'   <- used; double-double ends at 2^-106' if terms == 15 else ''}")

print("\nInput range in engine.rs, in dB")
for name, x in (("LOUDEST 2^64", mpf(2) ** 64), ("FAINTEST 2^-400", mpf(2) ** -400)):
    print(f"  {name}: {float(20 * log(x, 10)):.0f} dB")
print("  Loudest: sample 2^64, taps below 1e100 = 2^332 (checked in stream.rs), 2^28 points, 2^24 taps: below 2^448, and")
print("  the largest double is 2^1024. Faintest: the last bit of a double-double sample of 2^-400 is 2^-506; a tap or a")
print("  root may still be as small as 2^-516 before a product falls below the smallest normal double, 2^-1022.")

print("\nRegister of exact.rs")
print(f"  lowest bit of a product of two doubles 2^{2 * -1074}, highest below 2^{2 * 1024}; words reach from 2^-2176 to 2^{-2176 + 140 * 32}")
