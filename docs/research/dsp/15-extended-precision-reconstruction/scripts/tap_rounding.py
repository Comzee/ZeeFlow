# SPDX-License-Identifier: MIT
"""topic 15: the reported designs with their taps rounded to binary64 (computed here).
Kaiser taps in 200-bit arithmetic, responses by an FFT in 176-bit integers (so -330 dB is resolved), stop band from (2-e) fN up, pass band to e fN.
Usage: python3 tap_rounding.py"""
import numpy as np, math, time
from mpmath import mp, mpf, besseli, sqrt, sin, pi
mp.prec = 200; B = 176; ONE = 1 << B; L = 16
def fft(re, im, cs, sn):
    """radix-2 on object arrays of integers"""
    n = len(re)
    if n == 1: return re, im
    a, b = fft(re[::2], im[::2], cs[::2], sn[::2]); c, d = fft(re[1::2], im[1::2], cs[::2], sn[::2])
    x = (c * cs - d * sn) >> B; y = (c * sn + d * cs) >> B
    return np.concatenate([a + x, a - x]), np.concatenate([b + y, b - y])
def tw(n):
    c = np.empty(n // 2, object); s = np.empty(n // 2, object)
    z = mp.mpc(1); w = mp.expjpi(mpf(-2) / n)
    for k in range(n // 2):
        if k % 512 == 0: z = mp.expjpi(mpf(-2) * k / n)
        c[k] = int(mp.ldexp(z.real, B)); s[k] = int(mp.ldexp(z.imag, B)); z *= w
    return c, s
def taps(N, beta):
    c = (N - 1) // 2; i0 = besseli(0, beta); h = [mpf(1)]
    for n in range(1, c + 1):
        h.append(mpf(0) if n % L == 0 else sin(pi * (n % (2 * L)) / L) * L / (pi * n) * besseli(0, beta * sqrt(1 - (mpf(n) / c) ** 2)) / i0)
    return h
dB = lambda v: 20 * math.log10(v)
def resp(h, K, T):
    x = np.array([0] * K, object); x[0] = int(mp.ldexp(h[0], B)) // L
    for n in range(1, len(h)): x[n] = x[K - n] = int(mp.ldexp(h[n], B)) // L
    re, _ = fft(x, np.array([0] * K, object), *T); return np.array([float(mpf(int(v)) / ONE - (1 if i < K / (2 * L) else 0)) for i, v in enumerate(re[:K // 2 + 1])])
print("x16 Nyquist-centred Kaiser sincs; largest error in the stop band / pass band, dB re unity")
print("%-30s %8s | %-21s | %-21s | reported stop / pass" % ("design", "beta", "exact taps", "taps in binary64"))
for name, N, e, betas, rep in (("shortest", 3841, 20 / 22.05, (None,), "-320 target"), ("Light", 4097, 20 / 22.05, (None, 36.03125), "-330.26 / -330.26"),
                        ("Standard", 19777, .9809, (None, 36.03125), "-330.68 / -330.07"), ("Intense / dense master", 65537, 23865.23 / 24000, (None, 36.03125), "-325.36 / -325.36; master 327.43")):
    K = 1 << (N.bit_length() + 2 if N < 60000 else N.bit_length() + 1); T = tw(K); D = N * (1 - e) / L
    for b in betas:
        beta = mpf(b) if b else mpf(math.pi * D / 2); t0 = time.time(); h = taps(N, beta); q = [mpf(float(v)) for v in h]
        f = np.arange(K // 2 + 1) * 2 * L / K                       # in units of fN
        r = []
        for g in (h, q):
            E = resp(g, K, T); r.append((dB(np.abs(E[f >= 2 - e]).max()), dB(np.abs(E[f <= e]).max())))
        print("%-30s %8.3f | %9.1f / %9.1f | %9.1f / %9.1f | %s" % ("%s, %d" % (name, N), float(beta), *r[0], *r[1], rep), flush=True)
