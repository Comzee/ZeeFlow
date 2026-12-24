#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""The flat-top window as two polynomials with whole-number coefficients, for src/lib.rs.   python3 constants.py   (needs sympy)"""
from sympy import Integer, Poly, chebyshevt_poly, symbols

# Heinzel, Ruediger, Schilling 2002, eq. (194), times 10^12; signs turned positive by counting from the centre
A = [1000000000000, 1985844164102, 1791176438506, 1282075284005, 667777530266, 240160796576, 56656381764, 8134974479, 624544650, 19808998, 132974]
y = symbols('y')
# cos(k a) = T_k(cos a), and cos a = 2 y - 1 = 1 - 2 y' with y = cos^2(a/2), y' = sin^2(a/2)
expand = lambda x: [int(v) for v in Poly(sum(Integer(a) * chebyshevt_poly(k, x) for k, a in enumerate(A)), y).all_coeffs()[::-1]]
edge, centre = expand(2 * y - 1), expand(1 - 2 * y)
print('EDGE,   powers 0..10 of cos^2:', edge)
print('CENTRE, powers 0..10 of sin^2:', centre)
assert centre[0] == sum(A) and edge[0] == 0
print('\nHow much a relative rounding error of the variable is amplified, as a share of the peak:')
for name, c in (('EDGE', edge), ('CENTRE', centre)):
    print(f'{name:6s}', '  '.join(f'at {v}: {abs(sum(k * a * v ** k for k, a in enumerate(c))) / sum(A):.2g}' for v in (0.01, 0.146, 0.5, 0.854, 1.0)))
print('The code changes over at n/span = 1/8, where sin^2 = 0.146 and cos^2 = 0.854.')
