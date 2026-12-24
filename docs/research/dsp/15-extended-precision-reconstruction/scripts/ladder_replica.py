# SPDX-License-Identifier: MIT
"""dsp-15: does the salvaged precision ladder follow from theory, and what would its next rung (-990 dB) need?
Single-stage x16 Kaiser-windowed sinc centred on the input Nyquist frequency, h(n) = sinc(n/16) w(n), beta = pi D/2.
Part 1: predictions from the length law of dsp-02 and from fixed-point rounding theory, against the reported figures.
Part 2: the pipeline itself: tones up to the preserved edge, exact integer convolution of rounded taps and inputs,
        compared with the analytic waveform; and the same filter fed with 24- and 16-bit input.
Usage: python3 ladder_replica.py"""
import math, random, time
from mpmath import mp, mpf, mpc, besseli, sqrt, sin, cos, pi, floor, log10, ceil

L = 16
EDGE = 0.9809                      # preserved fraction of the input Nyquist frequency
dB = lambda v: float(20 * log10(v)) if v else float("-inf")


def D_of(N, edge): return N * (1 - edge) / L          # N * [2 (1-edge) fN] / (L fs_in),  fN = fs_in/2


def A_kaiser(D):                                       # 2 e^(-pi D/2) / (pi sqrt D)   (dsp-02 tap-count-laws s.2)
    return 13.6438 * D + 10 * math.log10(D) + 9.943 - 6.021


def D_for(A):
    d = A / 13.6
    for _ in range(60): d = (A - 10 * math.log10(d) - 9.943 + 6.021) / 13.6438
    return d


print("PART 1a. Reported designs against the length law (all Nyquist-centred, x16)")
print("%-34s %8s %8s %7s %8s %12s" % ("design", "taps", "edge", "D", "pi D/2", "law (dB)"))
for name, N, e in (("shortest at the -320 dB target", 3841, 20000 / 22050), ("Light", 4097, .90703),
                   ("Standard", 19777, .9809), ("Intense / reference", 65537, .994385),
                   ("million-tap", 1048577, 23991.58 / 24000), ("wide-integer, Q66 x Q88", 23841, .9809),
                   ("Q128 diagnostic (edge assumed)", 48417, .9809)):
    D = D_of(N, e)
    print("%-34s %8d %8.4f %7.2f %8.2f %12.1f" % (name, N, e, D, math.pi * D / 2, -A_kaiser(D)))

print("\nPART 1b. Rounding theory: rms error of an exact convolution of rounded data (dBFS)")
print("  coefficients at F bits: 2^-F/sqrt12 * sqrt(P) * rms(x);  inputs at F bits: 2^-F/sqrt12 * ||h_phase||=1")
def lsb(F): return -6.0206 * F - 10.79
def psum(*a): return 10 * math.log10(sum(10 ** (x / 10) for x in a))
xr = -7.0                                              # rms of the multitone below, dB
for name, N, fi, fc, fo, rep in (("Q66 x Q88 -> Q88", 23841, 66, 88, 88, -401.0), ("Q128", 48417, 128, 128, 128, -745.0)):
    P = N / L
    ci, cc, co = lsb(fi), lsb(fc) + 10 * math.log10(P) + xr, lsb(fo)
    print("  %-18s input %.1f  coefficients %.1f  output %.1f  filter (peak law) %.1f  -> arithmetic %.1f; reported %.1f"
          % (name, ci, cc, co, -A_kaiser(D_of(N, EDGE)), psum(ci, cc, co), rep))
print("  normalised crest timing: 6.1981e-40 s * 48 kHz = %.1f dB (reported -690.5); 14.4e-24 s = %.1f dB (-363.2); "
      "1.95e-18 s = %.1f dB (-260.6)" % tuple(20 * math.log10(t * 48000) for t in (6.1981e-40, 14.4e-24, 1.95e-18)))
print("  per bit from the Q128 rung: -990 needs 128 + (990-745)/6.0206 = %.1f bits" % (128 + 245 / 6.0206))
D990 = D_for(1000.0)
N990 = int(math.ceil(D990 * L / (1 - EDGE))); N990 += 1 - N990 % 2
print("  a filter 10 dB below -990 at the same edge: D = %.2f, %d taps at x16 (%d per phase)" % (D990, N990, N990 // L))
print("  and at 44.1k preserving 20 kHz: %d taps" % int(D990 * L / (1 - 20000 / 22050)))

# ---------------------------------------------------------------------------------------------------------------
mp.prec = 420
random.seed(17)
PH = (1, 5, 8, 13)
MOUT = 8
TONES = [(1000.0, .2), (7919.0, .2), (15013.0, .2), (20011.0, .2), (EDGE * 24000, .2)]
TONES = [(mpf(f) / 48000, mpf(a), mpf(random.random())) for f, a in TONES]


def x_at(t):                                           # analytic waveform, t in input samples
    return sum(a * cos(2 * pi * (f * t + p)) for f, a, p in TONES)


def inputs(k0, k1):                                    # x[k0..k1] by rotation at full working precision
    out = [mpf(0)] * (k1 - k0 + 1)
    for f, a, p in TONES:
        z = mp.expjpi(2 * (f * k0 + p)); r = mp.expjpi(2 * f)
        for i in range(len(out)):
            out[i] += a * z.real; z *= r
    return out


def kernel(N, beta):
    """taps of the wanted phases: {ph: [(k, h)]}, h(t) at t = k + ph/16 relative to the centre"""
    c = (N - 1) // 2; i0 = besseli(0, beta); res = {}
    for ph in PH:
        s = sin(pi * mpf(ph) / L); lst = []
        kmax = (c - ph) // L; kmin = -((c + ph) // L)
        for k in range(kmin, kmax + 1):
            n = k * L + ph; t = mpf(n) / L
            w = besseli(0, beta * sqrt(1 - (mpf(n) / (mpf(N) / 2)) ** 2)) / i0
            lst.append((k, (-1) ** k * s / (pi * t) * w))
        res[ph] = lst
    return res


def Q(v, F): return int(mp.nint(mp.ldexp(v, F)))


def rms_max(errs):
    return "%9.1f / %9.1f" % (dB(sqrt(sum(e * e for e in errs) / len(errs))), dB(max(abs(e) for e in errs)))


def run(N, label, fixed=(), floats=(), words=(), f64=False):
    t0 = time.time()
    D = D_of(N, EDGE); beta = mpf(math.pi * D / 2)
    H = kernel(N, beta)
    K = max(max(abs(l[0][0]), abs(l[-1][0])) for l in H.values()) + 1
    X = inputs(-K, MOUT + K)
    ref, ideal = [], []
    outs = [(m, ph) for ph in PH for m in range(MOUT)]
    for m, ph in outs:                                 # y(m + ph/16) = sum_k h(k + ph/16) x[m - k]
        ref.append(x_at(m + mpf(ph) / L))
        ideal.append(mp.fsum(h * X[m - k + K] for k, h in H[ph]))
    print("\n%s: N = %d, D = %.2f, beta = %.2f, law %.1f dB" % (label, N, D, float(beta), -A_kaiser(D)), flush=True)
    print("   %-52s %s" % ("error against the analytic waveform", "rms dBFS / max dBFS"))
    print("   %-52s %s" % ("filter alone (420-bit arithmetic)", rms_max([a - b for a, b in zip(ideal, ref)])))
    for fi, fc, fo in fixed:
        Hi = {ph: [(k, Q(h, fc)) for k, h in H[ph]] for ph in PH}; Xi = [Q(v, fi) for v in X]
        ys = []
        for m, ph in outs:
            acc = sum(h * Xi[m - k + K] for k, h in Hi[ph])          # exact integer
            sh = fi + fc - fo
            ys.append(mp.ldexp(mpf((acc + (1 << (sh - 1))) >> sh if sh else acc), -fo))
        print("   %-52s %s" % ("exact integers Q%d in x Q%d taps -> Q%d" % (fi, fc, fo), rms_max([a - b for a, b in zip(ys, ref)])))
    for p in floats:
        mp.prec = p
        Hf = {ph: [(k, +h) for k, h in H[ph]] for ph in PH}; Xf = [+v for v in X]; ys = []
        yo = []
        for m, ph in outs:
            s = mpf(0)
            for k, h in Hf[ph]: s += h * Xf[m - k + K]
            ys.append(s)
            s = mpf(0)
            for k, h in sorted(Hf[ph], key=lambda q: -abs(q[0])): s += h * Xf[m - k + K]
            yo.append(s)
        mp.prec = 420
        print("   %-52s %s" % ("%d-bit float, index order" % p, rms_max([a - b for a, b in zip(ys, ref)])))
        print("   %-52s %s" % ("%d-bit float, tails inwards" % p, rms_max([a - b for a, b in zip(yo, ref)])))
    if f64:
        ys = []
        Xf = [float(v) for v in X]
        for m, ph in outs:
            s = 0.0
            for k, h in sorted(H[ph], key=lambda q: -abs(q[0])): s += float(h) * Xf[m - k + K]
            ys.append(mpf(s))
        print("   %-52s %s" % ("binary64, tails inwards", rms_max([a - b for a, b in zip(ys, ref)])))
    for b in words:                                    # real-world input: the samples rounded to b bits first
        Xi = [mp.ldexp(mpf(Q(v, b - 1)), -(b - 1)) for v in X]
        ys = [mp.fsum(h * Xi[m - k + K] for k, h in H[ph]) for m, ph in outs]
        print("   %-52s %s" % ("same filter, exact arithmetic, %d-bit input" % b, rms_max([a - b2 for a, b2 in zip(ys, ref)])))
    print("   (%.0f s)" % (time.time() - t0), flush=True)


print("\nPART 2. The pipeline, 32 outputs (phases %s of 16), five tones to %.1f Hz at 48 kHz, peak <= 1" % (PH, EDGE * 24000))
run(19777, "FP64 class", f64=True, words=(24, 16))
run(23841, "wide-integer class", fixed=((66, 88, 88),))
run(48417, "Q128 class", fixed=((128, 128, 128),))
run(N990, "-990 class", fixed=((160, 160, 160), (168, 168, 168), (176, 176, 176)), floats=(159, 165, 169, 212), words=(24, 16))
