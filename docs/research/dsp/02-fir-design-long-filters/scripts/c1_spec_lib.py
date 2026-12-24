# SPDX-License-Identifier: MIT
"""Candidate C1, completely specified and compared with a million-tap Kaiser filter (computed here).
Kernel: h[n] = (2 fc/fs) sinc(2 fc n/fs) w(2n/(N-1)), w = Kaiser(beta), fs = 705,600, N odd, taps computed in 80 bits
and rounded once.  Response by a 2^22 FFT.
(Functions of c1_spec.py, shared with c1_nyquist.py.)"""
import numpy as np
from scipy.optimize import brentq
from ultra_limit import Fam

FS = 705600.0
L = np.longdouble
kai = Fam(1.0)


def i0l(x):
    x = np.asarray(x, L); t = (x / 2) ** 2; s = np.ones_like(x); a = np.ones_like(x)
    for m in range(1, 140):
        a = a * t / (L(m) * m); s = s + a
    return s


def kaiser_kernel(N, beta, fc):
    M = (N - 1) // 2
    n = np.arange(0, M + 1, dtype=L)
    pi = L("3.14159265358979323846264338327950288")
    q = 2 * L(fc) / L(FS)
    arg = q * n; arg = arg - 2 * np.round(arg / 2)
    s = np.empty(M + 1, L); s[0] = q; s[1:] = np.sin(pi * arg[1:]) / (pi * n[1:])
    r = n / M
    w = i0l(L(beta) * np.sqrt((1 - r) * (1 + r))) / i0l(L(beta))
    h = s * w
    g = h[0] + 2 * np.sum(h[1:][::-1])
    h = (h / g).astype(float)
    return np.concatenate([h[:0:-1], h])


def resp(h, nf=1 << 22):
    N = len(h)
    H = np.fft.rfft(h, nf)
    f = np.arange(len(H)) * FS / nf
    H *= np.exp(2j * np.pi * f / FS * ((N - 1) // 2 if N % 2 else N // 2))
    return f, H.real


def ring(h, levels=(-40, -60, -80, -100, -120, -144, -200)):
    c = int(np.argmax(np.abs(h))); a = np.abs(h[:c]) / abs(h[c])
    out = []
    for t in levels:
        j = np.nonzero(a > 10 ** (t / 20))[0]
        out.append((c - j[0]) / FS * 1e3 if len(j) else 0.0)
    return out


def size(A, df):
    D, b = kai.D(A)
    N = int(np.ceil(D * FS / df)) | 1
    return N, b
