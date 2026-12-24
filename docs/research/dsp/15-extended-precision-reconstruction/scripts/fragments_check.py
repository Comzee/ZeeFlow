# SPDX-License-Identifier: MIT
"""topic 15: do the numbers in the salvaged fragments follow from theory and from each other? (computed here)
Every line: what the fragment says, what the arithmetic gives.   Usage: python3 fragments_check.py"""
from math import log2, log10, sqrt, pi, ceil, exp
dB = lambda v: 20 * log10(v)
A = lambda D: 13.6438 * D + 10 * log10(D) + 3.922            # Kaiser sinc length law (dsp-02)
def D_for(a):
    d = a / 13.6
    for _ in range(80): d = (a - 10 * log10(d) - 3.922) / 13.6438
    return d
FO, L = 768000., 16
print("1. LENGTHS. All reported lengths are 32 r + 1 (r input samples each side):")
for n in (3841, 4097, 16385, 19777, 23841, 48417, 65537, 1048577): print("   %8d = 32 x %d + %d;  delay at 768k %.3f ms" % (n, n // 32, n % 32, (n - 1) / 2 / 768))
D320 = D_for(320.); e = 20000 / 22050
print("   shortest for -320 dB keeping 20 kHz of 44.1k: D=%.2f -> %.0f taps; allowed lengths 3809: %.1f dB, 3841: %.1f dB" % (D320, D320 * L / (1 - e), -A(3809 * (1 - e) / L), -A(3841 * (1 - e) / L)))
print("   edges: 20/22.05 = %.3f %% (P42 90.703);  65,537 taps, 23,865.23 Hz: D=%.2f, pi D/2=%.3f (beta 36.03125);  1,048,577, 23,991.58 Hz: D=%.2f" %
      (100 * e, 65537 * 2 * (24000 - 23865.23) / FO, pi / 2 * 65537 * 2 * (24000 - 23865.23) / FO, 1048577 * 2 * (24000 - 23991.58) / FO))
print("   'half the taps' (P15): transition from the edge e to 2-e in place of e to 1: ratio of widths exactly 2 at equal D")
print("2. PI 4 LOAD (P43-P47) against taps at the depth of Standard (D=23.61):")
for f in (.9809, .9885, .99):
    n = 23.61 * L / (1 - f); print("   keep %.2f %%: %6.0f taps, %.3f x Standard -> %.1f %% of a core predicted from 51.75" % (100 * f, n, n / 19777, 51.75 * n / 19777))
print("   Light %.1f %% (reported 10.1), Intense %.0f %% (167); 98.85 %% reported 84.64, 99 %% missed deadlines" % (51.75 * 4097 / 19777, 51.75 * 65537 / 19777))
print("3. CREST TIMING BITS (P81-P86) = -log2(t x 48 kHz):")
for n, t, r in (("sharp linear", 344e-12, 15.89), ("slow minimum", 9.95e-6, 1.07), ("two-stage Kaiser", 5.11e-12, 21.96), ("precision", 35.8e-12, 19.15), ("Standard", .117e-18, 47.34)):
    print("   %-18s %.3g s -> %.2f (reported %.2f)" % (n, t, -log2(t * 48000), r))
print("   19.3 us / 344 ps = %.0f (reported about 56,000)" % (19.3e-6 / 344e-12))
print("4. OUTPUT CODES. If a fraction p of codes differs by one step, the rms difference is sqrt(p) LSB:")
for n, p, r in (("SoX, 24 bit", .00125, .0354), ("SoX, 32 bit", .3269, .573), ("precision, 24 bit", .4283, .769)):
    print("   %-18s p=%.5f sqrt(p)=%.4f reported %.4f%s" % (n, p, sqrt(p), r, "" if abs(sqrt(p) / r - 1) < .01 else "   (more than one step in some codes)"))
print("   rms code difference x LSB against the reported error relative to the signal -> implied signal level (must agree between rows):")
lsb = 2. ** -23
for n, r, rel in (("sharp linear, 20 kHz music", 195, -75.8), ("SoX, full band music", 7642, -43.9)):
    print("   %-28s %7.1f LSB = %7.1f dBFS;  minus %6.1f -> signal rms %.1f dBFS" % (n, r, dB(r * lsb), rel, dB(r * lsb) - rel))
s = -17.0; err = 10 ** ((-177.7 + s) / 20); print("   SoX, 20 kHz music: error %.1f dBFS = %.2e LSB rms; E|e| (Gaussian) = %.3f %% of codes (reported 0.125 %%)" % (-177.7 + s, err / lsb, 100 * err / lsb * sqrt(2 / pi)))
print("   times 256 for 32 bit: %.1f %% (reported 32.69 %%)" % (25600 * err / lsb * sqrt(2 / pi)))
d = 10 ** (-327.5 / 20); print("   FP64 against exact, 32-bit codes (P69, eight changed): flip probability about E|e|/LSB = %.1e -> eight flips need about %.0e codes, %.0f s of one 768 kHz channel" % (d * .8 / 2 ** -31, 8 / (d * .8 / 2 ** -31), 8 / (d * .8 / 2 ** -31) / FO))
print("5. EXACT DIGITS (P59-P61): 66 = 3 x 22, 88 = 4 x 22 -> 12 pairs. Bound (taps per phase) x 2^21 x 2^21 with balanced digits:")
for n, b in ((23841, 22), (48417, 22), (60033, 22), (60033, 21)): P = (n - 1) // 16 + 1; print("   %6d taps, %4d per phase, %d-bit digits: 2^%.2f %s 2^53;  unsigned digits 2^%.2f" % (n, P, b, 2 * (b - 1) + log2(P), "<" if 2 * (b - 1) + log2(P) < 53 else ">", 2 * b + log2(P)))
print("6. BITS FOR -330 dB (P57). rms of rounding with F fraction bits: " + ", ".join("F=%d %.1f" % (F, -6.0206 * F - 10.79) for F in (52, 53, 54, 55)))
print("   first F below -330 is 54, i.e. 55 bits with the sign. 72 - 55 = 17 bits = %.0f dB more for the worst steepest-slope shift" % (17 * 6.0206))
print("   his own FP64 figures: ideal waveform rounded once, crest .762 as = %.1f dB, steepest slope 39.4 as = %.1f dB: from there to -330 is %.1f bits; 53+sign+that = %.0f" % (dB(.762e-18 * 48000), dB(39.4e-18 * 48000), (330 + dB(39.4e-18 * 48000)) / 6.0206, 54 + (330 + dB(39.4e-18 * 48000)) / 6.0206))
print("7. WORD LENGTH OF THE LADDER. rms arithmetic error if '66' and '128' count the sign (one fraction bit fewer):")
for n, P, fi, fc, rep in (("Q66 x Q88", 1491, 66, 88, -401.0), ("Q128 x Q128", 3027, 128, 128, -745.0)):
    for sgn in (0, 1):
        i = -6.0206 * (fi - sgn) - 10.79; c = [-6.0206 * (fc - sgn) - 10.79 + 10 * log10(P) + r for r in (-7, -3)]
        print("   %-12s F=%3d/%3d: input %.1f, taps %.1f (five tones) to %.1f (full-scale sine), sum %.1f to %.1f; reported %.1f" % (n, fi - sgn, fc - sgn, i, c[0], c[1], *[10 * log10(10 ** (i / 10) + 10 ** (v / 10)) for v in c], rep))
print("8. TIMING. crest shift -e'/x'', slope shift -e''/x'''. White error of rms s at 768k, tone A sin(wt): rms shift / T48 relative to s:")
for f in (20000., 5000., 1000.):
    w = 2 * pi * f; wm = pi * FO; print("   %6.0f Hz, A=1: crest %+.1f dB, steepest slope %+.1f dB;  if the error is limited to 24 kHz: %+.1f, %+.1f" % (f, dB(48000 * wm / sqrt(3) / w ** 2), dB(48000 * wm ** 2 / sqrt(5) / w ** 3), dB(48000 * 2 * pi * 24000 / sqrt(3) / w ** 2), dB(48000 * (2 * pi * 24000) ** 2 / sqrt(5) / w ** 3)))
print("   reported crest minus waveform: FP64 %.1f, Q66 %.1f, Q128 %.1f dB" % (327.5 - 260.6, 401 - 363.2, 745 - 690.5))
print("9. LEVELS. two-stage Kaiser against sharp linear: %.1f dB (reported 66.6), amplitude ratio %.0f (over 2,000); 5.09e-14 -> 2.81e-16: %.1f dB, %.1f and %.1f dBFS peak; 1.28e-17 = %.1f dBFS" % (148.7 - 82.1, 10 ** (66.6 / 20), dB(5.09e-14 / 2.81e-16), dB(5.09e-14), dB(2.81e-16), dB(1.28e-17)))
