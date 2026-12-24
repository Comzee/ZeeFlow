# SPDX-License-Identifier: MIT
"""dsp-15: a 24-bit output at 705.6 kHz CAN carry an in-band floor of -990 dB, if the shaper runs in wide arithmetic (computed here).
1. Gerzon-Craven: the average over frequency of log|NTF| is >= 0, so d dB less in the band costs d*b/(1-b) dB on average outside it.
2. A real error-feedback shaper: NTF = product of zero pairs spread over 0-20 kHz with poles at radius r, run in P-bit arithmetic on one
   exact tone, TPDF dither, 24-bit output; in-band noise by a Kaiser-windowed DFT at a few in-band bins (wide arithmetic; main lobe +-1.6 kHz, so nothing above 20 kHz leaks in).
Usage: python3 shaped_floor.py"""
from mpmath import mp, mpf, cos, pi, sqrt, log10, besseli
import random
FS = 705600.0
print("1. flat 24-bit TPDF floor in 0-22.05 kHz: -144.5 - 10 log10(16) = -156.6 dB; to reach a given in-band floor (minimum, average over the rest)")
for t in (-202, -330, -740, -990):
    d = -156.6 - t; b = 1 / 16
    print("   in band %5d dB: lowered by %4.0f dB, average rise outside %5.1f dB -> total noise at least about %.0f dBFS" % (t, d, d * b / (1 - b), -144.5 + d * b / (1 - b)))
def poly(roots, r):
    p = [mpf(1)]
    for th in roots:
        q = [mpf(1), -2 * r * cos(th), r * r]
        p = [sum(p[i] * q[k - i] for i in range(len(p)) if 0 <= k - i < 3) for k in range(len(p) + 2)]
    return p
def run(order, r, P, bits=24, M=16384, skip=3000):
    mp.prec = P
    m = order // 2
    zz = [2 * pi * mpf(20000) / mpf(FS) * cos(pi * (2 * i + 1) / (4 * m)) for i in range(m)]
    b, a = poly(zz, mpf(1)), poly(zz, mpf(r))
    rng = random.Random(17); q = mpf(2) ** (1 - bits)
    e = [mpf(0)] * order; s = [mpf(0)] * order       # past errors, past shaped errors
    w = 2 * pi * mpf(1000) / mpf(FS); out = []; peak = mpf(0); c2 = 2 * cos(w); x1, x2 = cos(w) / 2, cos(2 * w) / 2
    for n in range(M + skip):
        x = c2 * x1 - x2; x2, x1 = x1, x
        # shaped error y - x = e*b/a :  s[n] = e[n] + sum b_k e[n-k] - sum a_k s[n-k]
        v = sum(b[k + 1] * e[k] - a[k + 1] * s[k] for k in range(order))
        u = x + v; d = mpf(rng.getrandbits(53)) / 2 ** 53 - mpf(rng.getrandbits(53)) / 2 ** 53
        y = q * mp.floor(u / q + d + mpf(1) / 2)
        en = y - u; e = [en] + e[:-1]; s = [en + v] + s[:-1]
        peak = max(peak, abs(en + v))
        if n >= skip: out.append(s[0] if P > 0 else y)
        if peak > 4: return None, peak
    mp.prec = 500                                       # measure y - x, exact at the loop's precision
    beta = mpf(120); I0 = besseli(0, beta); win = [besseli(0, beta * sqrt(1 - ((2 * mpf(i) + 1) / M - 1) ** 2)) / I0 for i in range(M)]
    S2 = sum(v * v for v in win); tot = mpf(0); fr = (3000, 9000, 14000, 18000)
    for f in fr:
        th = 2 * pi * mpf(f) / mpf(FS); c = 2 * cos(th); s1 = s2 = mpf(0)
        for i in range(M): s0 = win[i] * out[i] + c * s1 - s2; s2, s1 = s1, s0
        tot += s1 * s1 + s2 * s2 - c * s1 * s2
    psd = tot / len(fr) / S2                            # per-sample variance if white; share of 0-20 kHz:
    return float(10 * log10(psd * 2 * 20000 / FS)), float(20 * log10(peak))
if __name__ == "__main__":
    print("2. shaper actually run: 24-bit output, 705.6 kHz, one 1 kHz tone at -6 dBFS; in-band noise 0-20 kHz; largest shaped error")
    for order, r, P in ((16, 0.6, 53), (16, 0.6, 113), (44, 0.72, 113), (44, 0.72, 169), (44, 0.72, 256), (84, 0.72, 256), (84, 0.72, 512)):
        i, p = run(order, r, P)
        print("   order %2d, poles %.2f, %3d-bit loop: " % (order, r, P) + ("unstable (error above 4)" if i is None else "in band %7.1f dBFS, peak shaped error %6.1f dBFS" % (i, p)), flush=True)
