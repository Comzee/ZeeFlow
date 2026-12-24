# SPDX-License-Identifier: MIT
"""dsp-15: small computations showing how a figure like "-990 dB" can arise in a reconstruction experiment
(how-the-figure-arises.md; cases b to f, case a is ladder_replica.py).   Usage: python3 floor_demos.py"""
import math, random, struct
from decimal import Decimal, getcontext
from fractions import Fraction
from mpmath import mp, mpf, mpc, besseli, sqrt, sin, cos, pi, log10, exp

random.seed(17)
def dB(v): return float(20 * log10(v)) if v else float("-inf")
def rms(e): return sqrt(sum(abs(x) ** 2 for x in e) / len(e))
mp.prec = 400
L = 16


def sinc_kaiser(P, beta, fc=mpf(1)):
    """x16 kernel, P taps per phase, cutoff fc * input Nyquist, as {ph: [(k,h)]}, not normalised"""
    c = P * L // 2; i0 = besseli(0, beta); H = {}
    for ph in range(L):
        H[ph] = []
        for k in range(-(P // 2), P // 2 + 1):
            n = k * L + ph
            if abs(n) >= c: continue
            t = mpf(n) / L * fc
            s = fc if n == 0 else fc * sin(pi * t) / (pi * t)
            if fc == 1 and n and n % L == 0: s = mpf(0)
            H[ph].append((k, s * besseli(0, beta * sqrt(1 - (mpf(n) / c) ** 2)) / i0))
    return H


print("CASE b. NULL TEST between two computations of the same FIR sum in binary64 (index order against tails inwards)")
P = 256
H = sinc_kaiser(P, mpf(20))
h = [float(v) for _, v in H[8]]; order = sorted(range(len(h)), key=lambda i: abs(h[i]))
for lev in (0, -120, -330, -670, -6100):
    g = 10.0 ** (lev / 20)
    d, s = [], []
    for trial in range(200):
        x = [g * random.uniform(-1, 1) for _ in h]
        a = 0.0
        for i in range(len(h)): a += h[i] * x[i]
        b = 0.0
        for i in order: b += h[i] * x[i]
        d.append(mpf(a) - mpf(b)); s.append(mpf(b))
    print("  signal at %6d dBFS: difference %8.1f dBFS absolute, %7.1f dB relative to the signal" % (lev, dB(rms(d)), dB(rms(d) / rms(s))))
print("  identical order in both paths: difference exactly 0 (-inf dB), whatever the error of either")

print("\nCASE c. ROUND TRIP: x16 up, keep every 16th sample, compare with the input (binary64); and the true error between samples")
def lin(ph): return [(0, 1 - ph / 16), (-1, ph / 16)]
def hold(ph): return [(0, 1.0)]
def test(name, taps, f):
    """taps(ph) -> [(k,h)], y(m+ph/16) = sum h x[m-k]; tone f (cycles/sample)"""
    M = 24; e0, e1 = [], []
    for m in range(M):
        for ph in range(16):
            s = 0.0
            for k, c in taps(ph): s += float(c) * math.cos(2 * math.pi * f * (m - k) + .3)
            true = cos(2 * pi * mpf(f) * (m + mpf(ph) / 16) + mpf(.3))
            if ph == 0: e0.append(mpf(s) - mpf(math.cos(2 * math.pi * f * m + .3)))
            else: e1.append(mpf(s) - true)
    print("  %-42s round trip %8.1f dB    between the samples %8.1f dB" % (name, dB(rms(e0)), dB(rms(e1))))
f = 0.2087                                                   # about 9.2 kHz at 44.1 kHz
test("sample and hold", hold, f)
test("linear interpolation", lin, f)
H1 = sinc_kaiser(16, mpf(6)); test("16 taps per phase, Nyquist-centred sinc", lambda ph: H1[ph], f)
H2 = sinc_kaiser(256, mpf(20)); test("256 taps per phase, Nyquist-centred sinc", lambda ph: H2[ph], f)
H3 = sinc_kaiser(256, mpf(20), mpf(21025) / 22050); test("256 taps per phase, cutoff 21,025 Hz", lambda ph: H3[ph], f)
print("  (a Nyquist-centred kernel is 1 at 0 and exactly 0 at every other input sample, so its round trip is exact for any window)")

print("\nCASE d. MATHEMATICALLY BAND-LIMITED PERIODIC SIGNAL: FFT zero-padding x16 of a sum of bin-centred sines, against the formula")
def fft(a, inv, w):
    n = len(a)
    if n == 1: return a
    e, o = fft(a[::2], inv, w[::2]), fft(a[1::2], inv, w[::2])
    r = [None] * n
    for k in range(n // 2):
        t = (w[k].conjugate() if inv else w[k]) * o[k]
        r[k] = e[k] + t; r[k + n // 2] = e[k] - t
    return r
def periodic(prec, n=256, native=False, word=None):
    K = n * L
    tones = [(7, .3, .1), (50, .3, .7), (101, .2, .4), (127, .15, .2)]
    mp.prec = 400
    def exact(i, N): return sum(mpf(a) * cos(2 * pi * (mpf(b) * i / N + mpf(p))) for b, a, p in tones)
    xs = [exact(i, n) for i in range(n)]; ref = [exact(i, K) for i in range(K)]
    if word: xs = [mp.ldexp(mp.nint(mp.ldexp(v, word - 1)), 1 - word) for v in xs]
    if native:
        w = lambda N: [complex(mp.expjpi(mpf(-2) * k / N)) for k in range(N // 2)]
        X = fft([complex(v) for v in xs], False, w(n)); Z = [0j] * K
    else:
        mp.prec = prec
        w = lambda N: [mp.expjpi(mpf(-2) * k / N) for k in range(N // 2)]
        X = fft([mpc(v) for v in xs], False, w(n)); Z = [mpc(0)] * K
    for k in range(n // 2): Z[k] = X[k]
    for k in range(n // 2 + 1, n): Z[K - n + k] = X[k]
    y = [v.real / n for v in fft(Z, True, w(K))]
    mp.prec = 400
    e = [mpf(a) - b for a, b in zip(y, ref)]
    we = [mp.expjpi(mpf(-2) * k / K) for k in range(K // 2)]
    S = fft([mpc(v) for v in e], False, we)
    binfloor = sqrt(sum(abs(v) ** 2 for v in S[1:K // 2]) / (K // 2 - 1)) * 2 / K
    print("  %-34s error rms %8.1f dBFS  max %8.1f   floor per bin of its %d-point spectrum %8.1f dB" %
          ("binary64" if native else "%d-bit float%s" % (prec, ", %d-bit input" % word if word else ""), dB(rms(e)), dB(max(abs(v) for v in e)), K, dB(binfloor)), flush=True)
periodic(53, native=True)
for p in (64, 106, 113, 159, 164, 169, 212, 256): periodic(p)
for w in (24, 16): periodic(169, word=w)
print("  (169 bits is mpmath with mp.dps = 50; 168 is Boost cpp_bin_float_50)")

print("\nCASE e. THE MEASUREMENT'S OWN FLOOR")
mp.prec = 400
for name, v in (("20 log10(1e-50): an epsilon added to an exact zero", 20 * log10(mpf(10) ** -50)),
                ("10 log10(1e-99): the same for a power", 10 * log10(mpf(10) ** -99)),
                ("20 log10(2^-1074): smallest binary64 number", dB(mpf(2) ** -1074)),
                ("20 log10(2^-1022): smallest normal binary64 number", dB(mpf(2) ** -1022)),
                ("20 log10(2^-149): smallest binary32 number", dB(mpf(2) ** -149)),
                ("20 log10(2^-126): smallest normal binary32 number", dB(mpf(2) ** -126)),
                ("sum of squares in binary64 underflows for amplitudes under", dB(mpf(2) ** -537))):
    print("  %-62s %10.1f dB" % (name, v))
print("  spectrum of ONE exact tone, 1024 points, 400-bit arithmetic: highest bin at least 64 bins from the tone")
n = 1024; w = [mp.expjpi(mpf(-2) * k / n) for k in range(n // 2)]
def win(name, i):
    t = mpf(2 * i + 1) / n - 1
    if name == "rectangular": return mpf(1)
    if name == "Hann": return (1 + cos(pi * t)) / 2
    if name == "Blackman-Harris 4": return mpf(".35875") + mpf(".48829") * cos(pi * t) + mpf(".14128") * cos(2 * pi * t) + mpf(".01168") * cos(3 * pi * t)
    return besseli(0, mpf(name[7:]) * sqrt(1 - t * t))
for wn in ("rectangular", "Hann", "Blackman-Harris 4", "Kaiser 38", "Kaiser 113"):
    wv = [win(wn, i) for i in range(n)]
    for lab, f0 in (("bin-centred", mpf(200)), ("between bins", mpf("200.37"))):
        S = fft([mpc(wv[i] * cos(2 * pi * f0 * i / n)) for i in range(n)], False, w)
        pk = max(abs(v) for v in S[:n // 2])
        far = max(abs(S[k]) for k in range(n // 2) if abs(k - 200) >= 64)
        print("    %-18s %-13s %9.1f dB" % (wn, lab, dB(far / pk)), flush=True)

print("\nCASE f. A DESIGN FIGURE: stop band of a kernel, computed in 400-bit arithmetic")
def kaiser_resp(N, fc, beta, freqs, quant=None):
    c = mpf(N - 1) / 2; i0 = besseli(0, beta); h = []
    for i in range((N + 1) // 2):
        n = i - c
        s = 2 * fc if n == 0 else sin(2 * pi * fc * n) / (pi * n)
        v = s * besseli(0, beta * sqrt(1 - (n / (c + mpf(1) / 2)) ** 2)) / i0
        h.append(mpf(float(v)) if quant == 64 else mp.ldexp(mp.nint(mp.ldexp(v, quant)), -quant) if quant else v)
    out = []
    for fr in freqs:
        s = h[-1]
        for i in range(len(h) - 1): s += 2 * h[i] * cos(2 * pi * fr * (i - c))
        out.append(s)
    return out
def peak(N, fc, beta, D, **kw):
    df = mpf(D) / N; f0 = fc + df / 2; span = mpf(6) / N
    r = kaiser_resp(N, fc, beta, [f0 + span * i / 60 for i in range(61)] + [f0 + (mpf(".5") - f0) * i / 40 for i in range(1, 41)] + [mpf(0)], **kw)
    return dB(max(abs(v) for v in r[:-1]) / abs(r[-1]))
for N, D in ((401, 23.6), (401, 45.7), (401, 71.6)):
    b = mpf(math.pi * D / 2)
    law = 13.6438 * D + 10 * math.log10(D) + 3.922
    print("  N=%d, D=%.1f, beta=%.2f: law %8.1f dB, computed %8.1f dB; taps rounded to binary64 %8.1f; to 168 fraction bits %8.1f" %
          (N, D, float(b), -law, peak(N, mpf(1) / 4, b, D), peak(N, mpf(1) / 4, b, D, quant=64), peak(N, mpf(1) / 4, b, D, quant=168)), flush=True)
r = kaiser_resp(401, mpf(1) / 4, mpf(math.pi * 23.6 / 2), [mpf(".31"), mpf(".37"), mpf(".43")])
print("  three such binary64-class stages in cascade, responses multiplied at three frequencies: " + ", ".join("%.0f dB" % (3 * dB(abs(v))) for v in r))
