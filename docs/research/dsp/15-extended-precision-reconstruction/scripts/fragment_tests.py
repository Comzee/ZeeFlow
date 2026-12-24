# SPDX-License-Identifier: MIT
"""dsp-15: small-scale tests of the salvaged fragments' claims (computed here).
 1 Kaiser design numbers, exact copies, "half the taps"          2 how a bank reaches -327 to -330 dB in binary64
 3 digit-split exact convolution and its bound                   4 displacement formulas, and the bits a timing target needs
 7 which step costs a binary64 Kaiser kernel its accuracy         8 sizes of the possible -990 dB runs
 5 why recorded music gives -65 dB and band-limited music -320   6 Kaiser against equiripple pre-echo on two probes
Usage: python3 fragment_tests.py [part ...]"""
import sys, math, random
import numpy as np
from mpmath import mp, mpf
LD = np.longdouble
L = 16
dB = lambda v: 20 * math.log10(float(v)) if v else float("-inf")
A_K = lambda D: 13.6438 * D + 10 * math.log10(D) + 3.922          # Kaiser, dsp-02
def D_A(A):
    d = A / 13.6
    for _ in range(60): d = (A - 10 * math.log10(d) - 3.922) / 13.6438
    return d
parts = set(sys.argv[1:]) or set("12345678")

def i0_ld(x):
    q = x * x / 4; t = np.ones_like(q); s = np.ones_like(q)
    for k in range(1, 130): t = t * q / LD(k * k); s = s + t
    return s
def i0_f(x):                                          # the same power series in binary64 (all terms positive)
    q = x * x / 4; t = np.ones_like(q); s = np.ones_like(q)
    for k in range(1, 130): t = t * q / (k * k); s = s + t
    return s
def kernel(N, beta, how):
    """Nyquist-centred Kaiser sinc, unit centre. how: ordinary (binary64) | reduced (binary64, sine argument mod 32) | wide (80 bit)"""
    c = (N - 1) // 2; k = np.arange(-c, c + 1)
    if how == "ordinary":
        return np.sinc(k / L) * np.i0(beta * np.sqrt(1 - (k / c) ** 2)) / np.i0(beta)
    T = LD if how == "wide" else np.float64
    mp.prec = 200
    tab = np.array([T(mp.nstr(mp.sinpi(mpf(j) / 16), 30)) for j in range(32)])
    PI = T(mp.nstr(mp.pi, 30))
    kk = k.astype(T); kk[c] = 1
    s = tab[k % 32] * T(16) / (PI * kk); s[c] = 1
    r = T(beta) * np.sqrt((T(c) - k.astype(T)) * (T(c) + k.astype(T))) / T(c)
    w = i0_ld(r) if T is LD else (np.i0(r) if how == "reduced" else i0_f(r))
    return s * (w / w[c])

if "1" in parts:
    print("1a. beta = 36.03125: D = 2 beta/pi = %.2f, law %.1f dB (reported: at least 327.43 after packing, -330 class)" % (2 * 36.03125 / math.pi, -A_K(2 * 36.03125 / math.pi)))
    mp.prec = 250
    def H(N, beta, cut, f):                           # response of a windowed sinc with cutoff cut (units of input Nyquist), f likewise
        c = (N - 1) // 2; I = mp.besseli(0, beta); s = mpf(0)
        C = 2 * mp.cospi(mpf(f) / L); a0, a1 = mpf(1), mp.cospi(mpf(f) / L)
        for k in range(c + 1):
            t = mpf(k) * cut / L
            h = mpf(1) if k == 0 else mp.sinpi(t) / (mp.pi * t)
            h *= WIN[k]; s += (h if k == 0 else 2 * h * a0) * cut
            a0, a1 = a1, C * a1 - a0
        return s / L
    print("1b. the 'half the taps' claim: preserved edge 0.9070 of Nyquist, same window; worst of 24 frequencies at and past the stop edge")
    for N, cut, stop, name in ((3841, mpf(1), 2 - mpf(20000) / 22050, "centred on Nyquist, stop edge mirrored above it"),
                               (7681, (1 + mpf(20000) / 22050) / 2, mpf(1), "stop edge AT Nyquist"),
                               (3841, (1 + mpf(20000) / 22050) / 2, mpf(1), "stop edge AT Nyquist, no extra taps")):
        D = N * float(stop - mpf(20000) / 22050) / (2 * L); beta = mp.pi * D / 2; c = (N - 1) // 2
        WIN = [mp.besseli(0, beta * mp.sqrt(1 - (mpf(k) / c) ** 2)) for k in range(c + 1)]; w0 = WIN[0]; WIN = [w / w0 for w in WIN]
        stp = max(abs(H(N, beta, cut, stop + mpf(j) * L / N / 6)) for j in range(24))
        edge = max(abs(H(N, beta, cut, mpf(20000) / 22050 - mpf(j) * L / N / 6) - 1) for j in range(12))
        z = max(abs(mp.sinpi(cut * j)) for j in range(1, 5))
        print("   %5d taps, D=%5.2f, %-48s stop %7.1f dB  pass %7.1f dB  law %7.1f  copies input samples: %s" % (N, D, name, dB(stp), dB(edge), -A_K(D), "yes" if z < 1e-30 else "no"))
    print("1c. taps for a Kaiser design by the law, x16 (centred on Nyquist)")
    for A in (260, 320, 330, 401, 745, 990, 1000):
        d = D_A(A); print("   %5d dB: D %6.2f beta %7.2f   " % (A, d, math.pi * d / 2) + "  ".join("%s %7d" % (n, round(d * L / (1 - e))) for n, e in (("20/22.05k", 20 / 22.05), ("21/22.05k", 21 / 22.05), ("98.09%", .9809), ("99.4385%", .994385))))

if "2" in parts:
    print("2. binary64 kernels built three ways: their error spectrum (built minus 80-bit kernel), dB re passband")
    TR = {4097: 1 - .90703, 19777: 1 - .9809, 65537: 1 - .994385, 1048577: 1 - 23991.58 / 24000}
    print("   (last figure: worst case with the design's own ripple added; reported leakage -330.26, -330.68, -325.36, not given)")
    print("   %9s %-34s %9s %9s   %9s   %s" % ("taps", "construction", "max", "rms", "+design", "taps at input samples exactly 0"))
    for N, beta in ((4097, 37.39), (19777, 37.08), (65537, 36.03125), (1048577, 36.12)):
        ref = kernel(N, beta, "wide"); c = (N - 1) // 2
        for how, name in (("ordinary", "ordinary: sin(pi k/16) in double"), ("reduced", "sine reduced mod 32, numpy I0"), ("series", "sine reduced mod 32, I0 by series"), ("wide", "80-bit, rounded once")):
            h = np.asarray(kernel(N, beta, how), dtype=np.float64); e = (h.astype(LD) - ref).astype(np.float64)
            K = 1 << int(math.ceil(math.log2(4 * N))); K = min(K, 1 << 22)
            E = np.abs(np.fft.rfft(e, K)) / L
            z = h[c % L::L]; zero = np.count_nonzero(z) == 1; m = dB(E.max()); a = -A_K(N * TR[N] / L); both = 20 * math.log10(10 ** (m / 20) + 10 ** (a / 20))
            print("   %9d %-34s %9.1f %9.1f   %9s   %s" % (N, name, m, dB(np.sqrt(np.mean(E ** 2))), "%.1f" % both, "yes" if zero else "no"), flush=True)

if "3" in parts:
    print("3a. products of a-bit by b-bit signed digits that always fit a sum below 2^53: 2^(55-a-b)")
    print("   " + "  ".join("%dx%d: %d" % (a, b, 2 ** (55 - a - b)) for a, b in ((20, 20), (21, 21), (22, 22), (24, 21), (23, 23), (24, 24), (26, 26))))
    print("3b. real taps, 22-bit digits: worst case by count, by coefficient column, and the convolution itself (binary64 dot products against Python integers)")
    mp.prec = 420; rng = random.Random(17)
    def digits(v, n, b=22):
        out = []
        for i in range(n - 1):
            d = v & ((1 << b) - 1)
            if d >= 1 << (b - 1): d -= 1 << b
            out.append(d); v = (v - d) >> b
        out.append(v); return out
    for N, fx, fh, nx, nh in ((23841, 65, 87, 3, 4), (48417, 127, 127, 6, 6), (60019, 168, 168, 8, 8), (65537, 168, 168, 8, 8), (131073, 168, 168, 8, 8)):
        c = (N - 1) // 2; Dn = N * (1 - .9809) / L; beta = mp.pi * min(Dn, 72) / 2; I = mp.besseli(0, beta); col = 0.; ok = True; P = 0
        for ph in (1, 8):
            ks = [k for k in range(-c, c + 1) if k % L == ph]; P = max(P, len(ks))
            H = []
            for k in ks:
                r = 1 - (mpf(k) / c) ** 2; t = mpf(k) / L
                H.append(int(mp.nint(mp.ldexp(mp.sinpi(t) / (mp.pi * t) * mp.besseli(0, beta * mp.sqrt(r)) / I, fh))))
            X = [rng.randrange(-(1 << fx), 1 << fx) for _ in ks]
            hd = np.array([digits(v, nh) for v in H], dtype=np.float64); xd = np.array([digits(v, nx) for v in X], dtype=np.float64)
            col = max(col, np.abs(hd).sum(0).max() * np.abs(xd).max())
            M = xd.T @ hd                                 # nx*nh binary64 dot products (BLAS, any order)
            y = sum(int(M[i, j]) << (22 * (i + j)) for i in range(nx) for j in range(nh))
            ok &= y == sum(a * b for a, b in zip(H, X))
        print("   %6d taps, %4d per phase, Q%d x Q%d, %2d digit pairs: by count 2^%.2f, by column 2^%.2f -> %s; recombined result %s" % (N, P, fx, fh, nx * nh, 42 + math.log2(P), math.log2(col), "proven exact" if col < 2 ** 53 else "NOT proven", "identical to the integer sum" if ok else "WRONG"), flush=True)

if "4" in parts:
    mp.prec = 500; M = 256; R = 16; rng = random.Random(5)          # M output samples = 16 input samples, periodic
    def deriv(co, t, m):                                            # trigonometric polynomial, t in input samples
        return sum(((2j * mp.pi * k * R / M) ** m * a * mp.expjpi(2 * mpf(k) * t * R / M)).real for k, a in co)
    def dft(e):
        w = [mp.expjpi(-2 * mpf(j) / M) for j in range(M)]
        return [(k, 2 * sum(e[n] * w[k * n % M] for n in range(M)) / M) for k in range(1, M // 2)]
    print("4a. displacement formulas against the root actually moved (in input samples, dB): output samples rounded to F bits; signal of 6 sines")
    sig = [(k, mpf(a) * mp.expjpi(2 * mpf(rng.random()))) for k, a in ((1, .15), (2, .15), (3, .1), (5, .1), (6, .1), (7, .05))]
    x = [deriv(sig, mpf(n) / R, 0) for n in range(M)]
    def root(co, m, t):
        for _ in range(12): t -= deriv(co, t, m) / deriv(co, t, m + 1)
        return t
    def first(m):
        p = deriv(sig, mpf(0), m)
        for i in range(1, 400):
            q = deriv(sig, mpf(i) / 25, m)
            if p * q < 0: return root(sig, m, mpf(i) / 25 - mpf(1) / 50)
            p = q
    t0 = [first(m) for m in range(3)]
    for F in (52, 65, 88, 127, 168):
        e = [mp.nint(mp.ldexp(v, F)) / mpf(2) ** F - v for v in x]; ec = dft(e); tot = dict(sig)
        for k, a in ec: tot[k] = tot.get(k, 0) + a
        tot = list(tot.items()); row = []
        for m, nm in ((0, "crossing"), (1, "crest"), (2, "max slope")):
            real = root(tot, m, t0[m]) - t0[m]; form = -deriv(ec, t0[m], m) / deriv(sig, t0[m], m + 1)
            row.append("%s %7.1f (formula off by %.0e)" % (nm, dB(abs(real)), abs(real / form - 1)))
        print("   F=%3d: waveform rms %7.1f dBFS;  " % (F, dB(mp.sqrt(sum(v * v for v in e) / M))) + "; ".join(row))
    print("4b. fraction bits for a -330 dB target, one rounding of the output samples at 768 kHz (white error to 384 kHz), sine of amplitude 0.5 at f; +1 for the sign")
    s = lambda F: 2 ** -F / math.sqrt(12); fo = 768000.; T = 10 ** (-330 / 20)
    print("   waveform rms: %.1f + 1" % (math.log2(1 / math.sqrt(12) / T)))
    for f in (20000, 10000, 5000, 2000, 1000, 500):
        g = [math.pi * fo / math.sqrt(3) / (.5 * (2 * math.pi * f) ** 2) * 48000, (math.pi * fo) ** 2 / math.sqrt(5) / (.5 * (2 * math.pi * f) ** 3) * 48000, 48000 / (.5 * 2 * math.pi * f)]
        b = [math.log2(q / math.sqrt(12) / T) for q in g]
        print("   f = %5d Hz: crossing %.1f, crest %.1f, max slope %.1f" % (f, b[2], b[0], b[1]))

if "5" in parts:
    print("5. error of a finite Nyquist-centred filter against the ideal interpolation, as a share of the signal's energy inside the transition band")
    for N, beta, name in ((19777, 37.08, "19,777 taps, 98.09 %"), (65537, 36.03, "65,537 taps, 99.44 %"), (1048577, 36.12, "1,048,577 taps"), (60019, 112.54, "60,019 taps, -990 dB class")):
        h = np.asarray(kernel(N, beta, "wide"), dtype=np.float64); K = 1 << 22
        H = np.abs(np.fft.rfft(np.r_[h, np.zeros(K - N)])) / L; f = np.arange(len(H)) * 2 * L / K      # in units of input Nyquist
        D = N / L; tr = 2 * beta / math.pi / D; b = (f > 1 - tr) & (f < 1); n = np.count_nonzero(b)
        i = np.nonzero(b)[0]; mir = np.clip(int(round(K / L)) - i, 0, len(H) - 1)
        g = np.mean((1 - H[i]) ** 2 + H[mir] ** 2)
        print("   %-28s transition %.4f of Nyquist (%.0f Hz at 44.1k); error = energy in it %+.1f dB -> an error of -65.3 dB means %.1f dB of the energy lies there" % (name, tr, tr * 22050, 10 * math.log10(g), -65.3 - 10 * math.log10(g)))
    rng = np.random.default_rng(17); n = 1 << 16; X = np.fft.rfft(rng.standard_normal(n)); f = np.arange(len(X)) / (n / 2)
    fk = f * 22.05; shape = 1 / np.maximum(fk, .05) ** 1.0 * 10 ** (-np.maximum(fk - 2, 0) * 2.2 / 20); X = X * shape; X[-1] = 0; X /= np.sqrt(np.sum(np.abs(X) ** 2))
    print("   music-like spectrum (falling 6 dB/octave, and 2.2 dB/kHz above 2 kHz), relative error:")
    for lab, cutk in (("full band", 99), ("limited to 20 kHz", 20.)):
        Y = X * (fk <= cutk); r = []
        for N, beta in ((4097, 37.39), (19777, 37.08), (65537, 36.03), (1048577, 36.12), (60019, 112.54)):
            K = 1 << 22; H = np.abs(np.fft.rfft(np.r_[np.asarray(kernel(N, beta, "wide"), dtype=np.float64), np.zeros(K - N)])) / L
            j = np.round(f * K / 2 / L).astype(int); mir = K // L - j
            r.append("%d taps %.1f" % (N, 10 * math.log10(np.sum(np.abs(Y) ** 2 * ((1 - H[j]) ** 2 + H[mir] ** 2)) / np.sum(np.abs(Y) ** 2))))
        print("     %-18s %s" % (lab, "; ".join(r)))
    print("     (binary64 evaluation of the responses: figures near -310 are its floor)")

if "6" in parts:
    from scipy import signal
    print("6. Kaiser against equiripple at the same edges and about the same peak ripple, x4 from 48 kHz: largest error before the pulse, dB re its peak")
    fs = 192000.; fp = 21768.; fst = 48000. - fp; K = 1 << 17
    for A in (70, 85, 100):
        d = D_A(A); Nk = int(round(d * fs / (fst - fp))) | 1; k = np.arange(Nk) - (Nk - 1) // 2
        hk = np.sinc(k / 4) * np.kaiser(Nk, math.pi * d / 2) / 4
        ripk = max(abs(np.abs(np.fft.rfft(hk, K))[np.fft.rfftfreq(K, 1 / fs) <= fp] - 1))
        best = None
        for Ne in range(Nk - 40, Nk + 3, 2):
            he = signal.remez(Ne, [0, fp, fst, fs / 2], [1, 0], fs=fs, maxiter=200, grid_density=32)
            rip = max(abs(np.abs(np.fft.rfft(he, K))[np.fft.rfftfreq(K, 1 / fs) <= fp] - 1))
            if best is None or abs(math.log(rip / ripk)) < abs(math.log(best[2] / ripk)): best = (Ne, he, rip)
        F = np.fft.rfftfreq(K, 1 / fs)
        for lab, S in (("smooth pulse, little energy near the edge", np.exp(-.5 * (F / 4000.) ** 2)), ("burst near the edge (20.6 kHz +- 0.5)", np.exp(-.5 * ((F - 20600.) / 500.) ** 2))):
            r = []
            for h in (hk, best[1]):
                c = (len(h) - 1) // 2; HH = np.fft.rfft(np.r_[h, np.zeros(K - len(h))]) * np.exp(2j * np.pi * F * c / fs)
                e = np.fft.irfft(S * (HH.real - 1) * (F <= 24000) , K); p = np.fft.irfft(S, K)
                r.append(dB(np.abs(e[K // 2:]).max() / np.abs(p).max()))
            print("   %3d dB: Kaiser %d taps ripple %.1f, equiripple %d taps ripple %.1f; %-42s %.1f against %.1f: %.1f dB" % (A, Nk, dB(ripk), best[0], dB(best[2]), lab, r[0], r[1], r[1] - r[0]))

if "7" in parts:
    print("7. which binary64 step costs a Kaiser kernel its accuracy: everything in 80 bits except one step; error spectrum max / rms, dB")
    mp.prec = 200; PI = LD(mp.nstr(mp.pi, 30)); tab = np.array([LD(mp.nstr(mp.sinpi(mpf(j) / 16), 30)) for j in range(32)])
    for N, beta in ((65537, 36.03125), (1048577, 36.12), (1048577, 20.0)):
        c = (N - 1) // 2; k = np.arange(-c, c + 1); kl = k.astype(LD); kl[c] = 1
        s = tab[k % 32] * LD(16) / (PI * kl); s[c] = 1
        r = LD(beta) * np.sqrt((LD(c) - k.astype(LD)) * (LD(c) + k.astype(LD))) / LD(c)
        w = i0_ld(r); w0 = w[c]; ref = s * (w / w0)
        kd = np.where(k == 0, 1, k) / 16.; sd = np.where(k == 0, 1., np.sin(np.pi * kd) / (np.pi * kd))
        for name, h in (("sine and its argument in double", sd.astype(LD) * (w / w0)),
                        ("window argument r rounded to double", s * (i0_ld(r.astype(np.float64).astype(LD)) / w0)),
                        ("I0 value rounded to double", s * (w.astype(np.float64).astype(LD) / w0)),
                        ("finished tap rounded once", ref.astype(np.float64).astype(LD))):
            E = np.abs(np.fft.rfft((h - ref).astype(np.float64), 1 << 22 if N > 1e6 else 1 << 18)) / L
            print("   %8d taps, beta %.1f, %-38s %8.1f / %8.1f" % (N, beta, name, dB(E.max()), dB(np.sqrt(np.mean(E ** 2)))), flush=True)
if "8" in parts:
    print("8. what would make each kind of figure read -990 dB at x16, 98.09 % edge (from the ladder's own offsets; inference)")
    for name, wave in (("waveform rms", -990.), ("crest timing (54.5 dB worse than the waveform in his Q128 row)", -990 - 54.5), ("kernel design bound only", None)):
        A = 990. if wave is None else -wave + 10; d = D_A(A); N = int(math.ceil(d * L / (1 - .9809))) | 1; P = N / L
        F = None if wave is None else 128 + (-wave - 745) / 6.0206
        s = "" if F is None else "  %.1f-bit words -> %d digits of 22 bits (%d pairs), column bound about 2^%.2f" % (F, math.ceil((F + 1) / 22), math.ceil((F + 1) / 22) ** 2, 41 + math.log2(P))
        print("   %-64s D %.1f, beta %.1f, %d taps;%s" % (name, d, math.pi * d / 2, N, s))
