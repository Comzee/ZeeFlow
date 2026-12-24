#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""theory_calc.py: numbers behind multirate-theory.md and arbitrary-ratio-and-asrc.md (computed here).
Sections:
 A  elliptic polyphase-IIR half-band (Valenzuela-Constantinides / HIIR closed form) for 44.1k->88.2k: coefficients vs
    attenuation, passband group-delay variation, multiplies per output; against a Kaiser FIR half-band of equal spec
 B  coefficient-table interpolation (Smith-Gossett / soxr / r8brain): phases per zero crossing needed for a given error
    floor, interpolation order 0..3, for a Kaiser-windowed sinc of 64 zero crossings
 C  Lagrange interpolators after K-fold oversampling: worst image gain for audio 0-20k content (order 1,3,5,7)
 D  CIC and sharpened CIC as a final x8 stage 88.2k->705.6k: droop at 20k and worst image of 0-20k content
 E  ASRC: timing (phase) accuracy needed for a given error at 20 kHz, and the ratio-estimate precision it implies
Run: python3 theory_calc.py > theory_calc.out
"""
import numpy as np
from math import pi, tan, sin, cos, log, log10, sqrt, ceil

# ---------------------------------------------------------------- A  polyphase IIR half-band (HIIR formulas)
def trans_param(tr):
    k = tan((1 - 2 * tr) * pi / 4) ** 2
    kk = (1 - k * k) ** 0.25
    e = 0.5 * (1 - kk) / (1 + kk); e2 = e * e; e4 = e2 * e2
    return k, e * (1 + e4 * (2 + e4 * (15 + 150 * e4)))

def order_for(att, q):
    a2 = 10 ** (-att / 10); a = a2 / (1 - a2)
    o = int(ceil(log(a * a / 16) / log(q)))
    o += (o % 2 == 0)
    return max(o, 3)

def atten_for(q, order):
    a = 4 * np.exp(order * 0.5 * np.log(q)); return -10 * log10(a / (1 + a))

def coef(i, k, q, order):
    c = i + 1
    num = 0.0; j = 1; ii = 0
    while True:
        t = q ** (ii * (ii + 1)) * sin((2 * ii + 1) * c * pi / order) * j; num += t; j = -j; ii += 1
        if abs(t) < 1e-100: break
    den = 0.0; j = -1; ii = 1
    while True:
        t = q ** (ii * ii) * cos(2 * ii * c * pi / order) * j; den += t; j = -j; ii += 1
        if abs(t) < 1e-100: break
    ww = num * q ** 0.25 / (den + 0.5); w2 = ww * ww
    x = sqrt((1 - w2 * k) * (1 - w2 / k)) / (1 + w2)
    return (1 - x) / (1 + x)

def iir_hb_response(coefs, w):
    # H(z) = 1/2 [A0(z^2) + z^-1 A1(z^2)], A_m = prod (a + z^-2)/(1 + a z^-2); HIIR alternates coefficients between paths
    z2 = np.exp(-2j * w)
    A0 = np.ones_like(z2); A1 = np.ones_like(z2)
    for n, a in enumerate(coefs):
        sec = (a + z2) / (1 + a * z2)
        if n % 2 == 0: A0 = A0 * sec
        else: A1 = A1 * sec
    return 0.5 * (A0 + np.exp(-1j * w) * A1)

def kaiser_fir_hb_len(att, tr):
    # smallest N = 4m+3 (non-zero end taps) Kaiser-windowed half-band whose measured stopband reaches att
    beta = 0.1102 * (att - 8.7)
    for m in range(2, 400):
        N = 4 * m + 3; n = np.arange(N) - (N - 1) / 2
        h = 0.5 * np.sinc(n / 2) * np.kaiser(N, beta)
        f = np.linspace(0.25 + tr / 2, 0.5, 4000); H = np.abs(np.exp(-2j * pi * np.outer(f, np.arange(N))) @ h)
        if 20 * log10(H.max()) <= -att: return N
    return None

def section_A():
    fs2 = 88200.0; fp = 20000.0
    tr = (fs2 / 2 - 2 * fp) / fs2 / 1.0      # (24.1k - 20k)/88.2k: half-band transition symmetric about 22.05k
    tr = (24100 - 20000) / fs2
    k, q = trans_param(tr)
    print(f"A. polyphase-IIR half-band 44.1k->88.2k, passband 20 kHz, image stopband from 24.1 kHz (transition {tr:.5f} of fs)")
    print("   att(dB)  order  coefs(mults per 2 outputs)  achieved  passband group delay min..max (us)  max GD variation 0-20k (us)  | Kaiser FIR half-band taps, MAC/output (symmetric)")
    w = 2 * pi * np.linspace(1, fp, 2000) / fs2
    for att in (96, 120, 150, 180):
        order = order_for(att, q); nc = (order - 1) // 2
        cs = [coef(i, k, q, order) for i in range(nc)]
        H = iir_hb_response(cs, w); ph = np.unwrap(np.angle(H)); gd = -np.gradient(ph, w) / fs2 * 1e6
        sel = w <= 2 * pi * 10000 / fs2; v10 = gd[sel].max() - gd[sel].min()
        N = kaiser_fir_hb_len(att, tr)
        nz = (N + 1) // 2 + 1                       # non-zero taps: (N+1)/2 odd-index ones + centre
        print(f"   {att:6.0f}  {order:5d}  {nc:5d}                       {atten_for(q, order):7.1f}   {gd.min():7.2f} .. {gd.max():7.2f}"
              f"                     {gd.max()-gd.min():7.2f} (0-10k: {v10:6.2f})| N={N}, ~{(N+1)//4 + 1} MAC/out (odd phase {(N+1)//4} after symmetry folding)")

# ---------------------------------------------------------------- B  coefficient-table interpolation error
def kaiser_sinc(t, Z, beta, fc):
    # continuous prototype: h(t) = fc sinc(fc t) * Kaiser over |t| < Z (t in input sample periods)
    x = np.clip(t / Z, -1, 1)
    return fc * np.sinc(fc * t) * np.i0(beta * np.sqrt(1 - x * x)) / np.i0(beta) * (np.abs(t) < Z)

def table_error(P, order, Z=64, beta=17.0, fc=0.95, nfrac=257):
    # worst (over output fraction) L1-norm of the coefficient error, relative to the DC gain: bound on |error|/full scale
    grid = np.arange(-(Z + 2) * P, (Z + 2) * P + 1) / P
    tab = kaiser_sinc(grid, Z, beta, fc)
    worst = 0.0
    # all taps share frac(mu*P); sample that sub-grid offset s densely and the coarse position j at a few places
    mus = [(np.floor(r * P) + s_) / P for r in (0.0, 0.137, 0.31, 0.5, 0.77) for s_ in np.linspace(0, 1, 33)[:-1]]
    for mu in mus:
        t = np.arange(-Z, Z + 1) + mu                  # tap positions relative to the output instant
        exact = kaiser_sinc(t, Z, beta, fc)
        u = (t + Z + 2) * P                        # table coordinate
        i0 = np.floor(u).astype(int); fr = u - i0
        if order == 0: approx = tab[np.rint(u).astype(int)]
        elif order == 1: approx = tab[i0] + fr * (tab[i0 + 1] - tab[i0])
        elif order == 2:                                 # 3-point parabola through i0-1..i0+1 at nearest centre
            c = np.rint(u).astype(int); x = u - c; ym, y0, yp = tab[c - 1], tab[c], tab[c + 1]
            approx = y0 + x * (yp - ym) / 2 + x * x * (yp - 2 * y0 + ym) / 2
        else:                                            # 4-point cubic Lagrange (i0-1..i0+2)
            ym, y0, y1, y2 = tab[i0 - 1], tab[i0], tab[i0 + 1], tab[i0 + 2]; x = fr
            approx = (-x*(x-1)*(x-2)/6*ym + (x+1)*(x-1)*(x-2)/2*y0 - (x+1)*x*(x-2)/2*y1 + (x+1)*x*(x-1)/6*y2)
        err = np.abs(approx - exact).sum() / fc
        worst = max(worst, err)
    return 20 * log10(worst + 1e-300)

def section_B():
    print("\nB. coefficient-table interpolation: worst-case error (L1 of the kernel error / DC gain, dB) vs table phases per zero crossing")
    print("   Kaiser-sinc prototype, 64 zero crossings per side, beta 17, cutoff 0.95. Rows: interpolation order; columns: phases P")
    Ps = [16, 32, 64, 128, 256, 512, 1024, 2048, 4096]
    print("   order " + " ".join(f"{P:>7d}" for P in Ps))
    for order in (0, 1, 2, 3):
        print(f"   {order:5d} " + " ".join(f"{table_error(P, order):7.1f}" for P in Ps))

# ---------------------------------------------------------------- C  Lagrange after oversampling
def lagrange_kernel_response(order, f):
    # spectrum of the Lagrange interpolator's continuous kernel, integrated piece by piece with Gauss-Legendre quadrature
    # (replaces a rectangle sum over 20001 points, whose own error was about -164 dB)
    N = order + 1; x, wt = np.polynomial.legendre.leggauss(40); mu = (x + 1) / 2; wt = wt / 2; out = np.zeros(len(f), complex)
    for k in range(-N // 2, N // 2):            # piece [k, k+1): the impulse at 0 is node number -k-1+N/2 of the N nodes k+1-N/2 .. k+N/2
        t = k + mu; h = np.ones_like(t)
        for m in range(k + 1 - N // 2, k + N // 2 + 1):
            if m != 0: h = h * (t - m) / (0 - m)
        out += np.exp(-2j * pi * np.outer(np.asarray(f), t)) @ (h * wt)
    return np.abs(out)

def section_C():
    print("\nC. Lagrange (odd order) as the last stage after K-fold oversampling from 44.1k (no pre-emphasis):")
    print("   gain at 20 kHz, and worst image of 0-20 kHz content (images at m*K*44.1k +- f)")
    for order in (1, 3, 5, 7):
        for K in (2, 4, 8, 16, 32):
            fs = 44100.0 * K
            f_pass = np.array([20000.0]) / fs
            g20 = 20 * log10(lagrange_kernel_response(order, f_pass)[0])
            img = []
            for m in (1, 2, 3):
                fr = (m * fs + np.array([-20000.0, -10000, -1000, 1000, 10000, 20000])) / fs
                img.append(lagrange_kernel_response(order, fr).max())
            print(f"   order {order} K={K:3d}: 20 kHz {g20:8.3f} dB, worst image {20*log10(max(img)):7.1f} dB")

# ---------------------------------------------------------------- D  CIC as final x8 stage
def section_D():
    print("\nD. CIC (M=1) as the final x8 interpolator 88.2k -> 705.6k after a sharp x2 stage (band 0-20 kHz):")
    fs = 705600.0; R = 8
    f = np.linspace(1, 20000, 400)
    for N in (2, 3, 4, 5, 6):
        def H(fr):
            x = pi * fr / fs
            return np.abs(np.sin(R * x) / (R * np.sin(x))) ** N
        droop = 20 * log10(H(np.array([20000.0]))[0])
        worst = max(H(m * 88200.0 + s * f).max() for m in range(1, 5) for s in (-1, 1))
        # Kaiser-Hamming sharpening: Hs = 3H^2 - 2H^3 (on the zero-phase amplitude)
        def Hs(fr):
            x = pi * fr / fs; a = (np.sin(R * x) / (R * np.sin(x))) ** N
            return np.abs(3 * a * a - 2 * a ** 3)
        droop_s = 20 * log10(Hs(np.array([20000.0]))[0])
        worst_s = max(Hs(m * 88200.0 + s * f).max() for m in range(1, 5) for s in (-1, 1))
        print(f"   N={N}: droop at 20k {droop:7.3f} dB, worst image {20*log10(worst):7.1f} dB | sharpened 3H^2-2H^3: droop {droop_s:8.4f} dB, worst image {20*log10(worst_s):7.1f} dB")

    print("   Same integrator-comb seen from other input rates Fi (continuous limit, sinc^N): droop at 20k and worst image of 0-20k, dB PER ORDER")
    for k in (2, 4, 8, 16, 32, 64):
        Fi = 44100.0 * k; S = lambda fr: abs(np.sinc(fr / Fi)); print(f"     Fi = {Fi/1e3:7.1f}k: droop {20*log10(S(20000.0)):8.4f}, image {20*log10(S(Fi-20000.0)):7.1f}"
              f" | order for 150 dB: {ceil(150/-(20*log10(S(Fi-20000.0))))}, its droop {ceil(150/-(20*log10(S(Fi-20000.0))))*20*log10(S(20000.0)):.3f} dB")

# ---------------------------------------------------------------- E  ASRC timing accuracy
def section_E():
    print("\nE. ASRC: rms timing error dt of the computed output instants that gives an error of E dB re a full-scale 20 kHz sine")
    print("   (error amplitude = 2*pi*f*dt for small dt)")
    for E in (-100, -120, -144, -150, -180):
        dt = 10 ** (E / 20) / (2 * pi * 20000)
        print(f"   {E:5d} dB: dt = {dt*1e12:10.4f} ps;  as a fraction of a 44.1k period {dt*44100:.3e};"
              f" uniform step {dt*sqrt(12)*1e12:9.4f} ps = {-log(dt*sqrt(12)*44100,2):.1f} fractional bits (rms of a step is step/sqrt(12))")
    print("   Ratio estimate: a constant ratio error r gives a timing ramp r*t; over a 1 s averaging window the phase must be")
    print("   corrected continuously, so the estimator's phase noise (not its mean ratio) is what maps into dt above.")

if __name__ == "__main__":
    import sys
    only = sys.argv[1:] or ["A", "B", "C", "D", "E"]
    for k in only: globals()["section_" + k]()
