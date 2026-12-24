#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Check of the aliasing bound (A) of error-bounds.md section 3 (computed here, topic 01).
Signals: Gaussian pulse f(t) = exp(-t^2/(2 s^2)) (F > 0, smooth), and a modulated Gaussian
f(t) = exp(-t^2/(2 s^2)) cos(w0 t) with w0 near the band edge pi (T = 1). The cardinal series of the samples
is evaluated with many terms; max |f - Sf| over t in [-3, 3] is compared with (1/pi) * int_{|w|>pi} |F(w)| dw.
Run: python3 alias_bound.py"""
import numpy as np
from scipy.special import erfc
t = np.linspace(-3, 3, 1201)
n = np.arange(-400, 401)
K = np.sinc(t[:, None] - n[None, :])
def check(name, f, Fabs_out):
    e = np.max(np.abs(f(t) - K @ f(n.astype(float))))
    print(f"  {name}: max error {e:.3e}, bound {Fabs_out/np.pi:.3e}, ratio {e/(Fabs_out/np.pi):.3f}")
for s in (0.5, 0.8, 1.2):
    g = lambda x, s=s: np.exp(-x**2/(2*s*s))
    out = 2*np.pi*erfc(np.pi*s/np.sqrt(2))          # int_{|w|>pi} s sqrt(2pi) exp(-s^2 w^2/2) dw
    check(f"Gaussian s={s}", g, out)
w = np.linspace(-60, 60, 600001); dw = w[1]-w[0]
for s, w0 in ((1.0, 2.6), (1.0, 3.0), (2.0, 3.0)):
    fm = lambda x, s=s, w0=w0: np.exp(-x**2/(2*s*s))*np.cos(w0*x)
    F = 0.5*s*np.sqrt(2*np.pi)*(np.exp(-s*s*(w-w0)**2/2)+np.exp(-s*s*(w+w0)**2/2))
    out = np.sum(np.abs(F[np.abs(w) > np.pi]))*dw
    check(f"modulated Gaussian s={s}, w0={w0}", fm, out)
