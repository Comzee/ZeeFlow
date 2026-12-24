#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""The constants of src/exact.rs: Taylor coefficients of sin(pi t)/t and cos(pi t), and ln 2 in two parts.   python3 constants.py   (needs mpmath)"""
from mpmath import factorial, floor, log, mp, pi

mp.dps = 40
# repr(float(v)): the shortest decimals that give back the nearest double
print('SIN:', ', '.join(repr(float((-1) ** k * pi ** (2 * k + 1) / factorial(2 * k + 1))) for k in range(10)))
print('COS:', ', '.join(repr(float((-1) ** k * pi ** (2 * k) / factorial(2 * k))) for k in range(10)))
hi = floor(log(2) * 2 ** 32) / 2 ** 32                  # 32 bits, so k * hi is exact for k < 2^21
print('LN2_HI, LN2_LO:', repr(float(hi)), repr(float(log(2) - hi)))
