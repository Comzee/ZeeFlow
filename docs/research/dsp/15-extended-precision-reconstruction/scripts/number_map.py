# SPDX-License-Identifier: MIT
"""What -990 dB is as a number, and which arithmetics land near it (dsp-15, computed here).
Usage: python3 number_map.py   (mpmath only)"""
from mpmath import mp, mpf, log10, log, sqrt, findroot, pi, exp
mp.dps = 60
dB = lambda x: 20 * log10(x)
f = lambda x, n=2: mp.nstr(x, 8) if n is None else "%.*f" % (n, float(x))
T = mpf(-990)
x = mpf(10) ** (T / 20)
print("10^(-990/20) =", mp.nstr(x, 6), " = 2^-%s" % f(-log(x, 2)), " decimal digits", f(-log10(x)))
print("one bit = %s dB, one decimal digit = 20 dB" % f(dB(2), 4))
print("read as a POWER ratio (10 log10): 10^-99 = 2^-%s" % f(99 * log(10, 2)))

print("\nA. roundoff of one operation, by format")
print("%-34s %5s %10s %12s %14s" % ("format", "p", "u (dB)", "rms (dB)*", "smallest (dB)"))
rows = [("binary16", 11, -24), ("binary32", 24, -149), ("binary64", 53, -1074), ("x87 80-bit", 64, -16445),
        ("double-double (2x53)", 106, -1074), ("double-double, sign counted", 107, -1074), ("binary128", 113, -16494),
        ("triple-double (3x53)", 159, -1074), ("mpmath/Boost bin, 50 digits", 0, None),
        ("quad-double (4x53)", 212, -1074), ("binary256", 237, -262378), ("MPFR 256", 256, None),
        ("decimal, 50 digits", None, None)]
for n, p, emin in rows:
    if n.startswith("mpmath"):
        for lab, q in (("mpmath dps=50", 169), ("Boost cpp_bin_float_50", 168)):
            u = mpf(2) ** -q
            print("%-34s %5d %10s %12s" % (lab, q, f(dB(u), 1), f(dB(u / sqrt(3) * sqrt(mpf(1) / 2) / 1), 1)))
        continue
    if p is None:
        u = mpf(10) ** -49 / 2
        print("%-34s %5s %10s" % (n, "-", f(dB(u), 1)), "  (u = 10^(1-50)/2)")
        continue
    u = mpf(2) ** -p
    small = "" if emin is None else f(dB(mpf(2) ** emin), 0)
    print("%-34s %5d %10s %12s %14s" % (n, p, f(dB(u), 1), f(dB(u / sqrt(3) * sqrt(mpf(1) / 2)), 1), small))
print("* rms rounding error of one value spread like a full-scale sine: (u/sqrt3) rms(y), rms(y)=0.707 (upper model)")

print("\nB. fixed point: LSB 2^-F, rounding error rms LSB/sqrt(12), re amplitude 1")
for F in (31, 63, 127, 160, 162, 163, 164, 191, 255):
    print("  F=%3d  LSB %9s dB   rms %9s dB" % (F, f(dB(mpf(2) ** -F), 1), f(dB(mpf(2) ** -F / sqrt(12)), 1)))

print("\nC. working precision p that makes each kind of measurement read -990 dB")
rmsy = mpf("0.58")
def need(gain_db): return (gain_db - T) / dB(2)
print("  u itself:                                         p = %s" % f(need(0)))
print("  rounding of one full-scale sine value, rms:       p = %s" % f(need(dB(sqrt(mpf(1) / 6)))))
for lg in (12, 16, 20, 22, 24):
    print("  FFT convolution, K=2^%d, u sqrt(log2K) rms(y):    p = %s" % (lg, f(need(dB(sqrt(mpf(lg)) * rmsy)))))
for lgN in (6, 10, 16, 20):
    print("  naive direct sum, N=2^%d, (u/sqrt3)sqrt(N/2)rms y: p = %s" % (lgN, f(need(dB(sqrt(mpf(2) ** lgN / 2 / 3) * rmsy)))))
for lgM in (12, 16, 20, 24):
    print("  per-bin floor of a 2^%d-point spectrum of the FFT-convolution error (K=2^22): p = %s" %
          (lgM, f(need(dB(sqrt(mpf(22)) * rmsy) + dB(2 / sqrt(mpf(2) ** lgM))))))

print("\nD. what each format reads in the same tests (dB)")
print("%-22s %8s %10s %12s %14s %16s" % ("format", "u", "round, rms", "FFTconv 2^22", "naive N=2^16", "spectrum bin 2^20"))
for n, p in (("binary64", 53), ("x87", 64), ("double-double", 106), ("binary128", 113), ("triple-double", 159),
             ("165-bit", 165), ("168/169-bit (50 dig)", 169), ("192-bit", 192), ("quad-double", 212), ("256-bit", 256)):
    u = dB(mpf(2) ** -p)
    c = u + dB(sqrt(mpf(22)) * rmsy)
    print("%-22s %8s %10s %12s %14s %16s" % (n, f(u, 1), f(u + dB(sqrt(mpf(1) / 6)), 1), f(c, 1),
          f(u + dB(sqrt(mpf(2) ** 15 / 3) * rmsy), 1), f(c + dB(2 / sqrt(mpf(2) ** 20)), 1)))

print("\nE. arithmetic coincidences worth knowing")
print("  -330 dB (rms rounding floor of binary64 at full scale) x 3 = -990: three responses multiplied, or three words")
print("  10 log10(1e-99) =", f(10 * log10(mpf(10) ** -99), 1), "; 20 log10(1e-50) =", f(dB(mpf(10) ** -50), 1),
      "; 20 log10(FLT smallest subnormal 2^-149) =", f(dB(mpf(2) ** -149), 1))
print("  a signal that nulls at -990 dBFS in binary64 has a level of about", f(T - dB(mpf(2) ** -53 / sqrt(3)), 0), "dBFS")

print("\nF. size of a filter whose own error is -990 dB (theorem of dsp-02: Kaiser 2 e^(-pi D/2)/(pi sqrt D); minimax half)")
for A in (98, 146, 200, 310, 640, 990):
    d = mpf(10) ** (-mpf(A) / 20)
    Dk = findroot(lambda D: log(2 / (pi * sqrt(D))) - pi * D / 2 - log(d), A / 14.0 + 1)
    Dm = findroot(lambda D: log(1 / (pi * sqrt(D))) - pi * D / 2 - log(d), A / 14.0 + 1)
    out = []
    for lab, df in (("20-24.1k", 4100), ("20-22.05k", 2050), ("21-22.05k", 1050), ("10 Hz", 10)):
        out.append("%s: %d" % (lab, int(mp.ceil(Dk * 705600 / df))))
    print("  A=%4d  D_Kaiser=%7s D_minimax=%7s beta=%7s  taps at 705.6k for a transition of  %s" %
          (A, f(Dk, 3), f(Dm, 3), f(pi * Dk / 2, 1), "  ".join(out)))
N = 1048560
Dk = findroot(lambda D: log(2 / (pi * sqrt(D))) - pi * D / 2 - log(x), 71)
print("  a 1,048,560-tap Kaiser at 705.6k reaches -990 dB with a transition of %s Hz" % f(Dk * 705600 / N, 1))
