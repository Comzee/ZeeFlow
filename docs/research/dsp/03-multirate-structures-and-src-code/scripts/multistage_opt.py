#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""multistage_opt.py: exhaustive search over the ordered factorisations of a power-of-two up-ratio.
Per stage i (input rate F_{i-1}, output rate F_i = L_i F_{i-1}):
  transition df_1 = fstop - fp ; df_i = F_{i-1} - 2 fp (images of 0..fp sit at m F_{i-1} -+ f)   [Crochiere-Rabiner]
  attenuation A_i = A + 20 log10 K (stage errors add in amplitude)
  length N_i = (A_i - 7.95)/14.36 * F_i/df_i + 1 (Kaiser), rounded up
  multiply rate, polyphase: N_i * F_{i-1} per second; a x2 stage whose edges may be symmetric (half-band) costs half
Printed per source sample (divide MAC/s by 44.1k).
Section 2 designs the best x16 plan at 180 dB for real and measures the composite response.
Run: python3 multistage_opt.py > multistage_opt.out
"""
import numpy as np
from math import log10, ceil
FS = 44100.0
def factorisations(L):
    if L == 1: yield (); return
    d = 2
    while d <= L:
        if L % d == 0:
            for r in factorisations(L // d): yield (d,) + r
        d *= 2
def klen(att, fs, df): return ceil((att - 7.95) / 14.36 * fs / df) + 1
def plan(fac, A, fp, fstop):
    K = len(fac); F = FS; c = ch = mem = 0; N = []
    for i, L in enumerate(fac):
        Fo = F * L; df = (fstop - fp) if i == 0 else F - 2 * fp
        n = klen(A + 20 * log10(K), Fo, df); N.append(n); mem += n
        m = n * F / FS; c += m
        hb = L == 2 and (i > 0 or abs(fstop - (FS - fp)) < 1)      # half-band possible: symmetric edges about F/2
        ch += m / 2 if hb else m; F = Fo
    return c, ch, mem, N
def search():
    for (fp, fstop, tag) in ((20000., 24100., "20 -> 24.1 kHz (images of 0-20k only; first x2 may be a half-band)"), (20000., 22050., "20 -> 22.05 kHz (nothing above Nyquist)"), (21600., 22050., "21.6 -> 22.05 kHz (steep)")):
        for A in (120, 180):
            print(f"\n== passband/stop {tag}, {A} dB. multiplies per 44.1k input sample (no symmetry folding)")
            for L in (8, 16, 64, 256):
                R = [(plan(f, A, fp, fstop), f) for f in factorisations(L)]
                one = [r for r in R if len(r[1]) == 1][0]
                R.sort(key=lambda r: r[0][1]); b = R[0]
                line = f"  x{L:<4d} single {one[0][0]:>10,.0f} | best " + " | ".join(f"{'.'.join(map(str,f))} {p[1]:,.0f} ({p[3]})" for p, f in R[:3])
                best = {}
                for p, f in R: best.setdefault(len(f), (p[1], f))
                line += "\n        best by number of stages: " + ", ".join(f"K={k}: {'.'.join(map(str,v[1]))} {v[0]:,.0f}" for k, v in sorted(best.items()))
                pw = min(R, key=lambda r: r[0][2]); line += f" | least memory {'.'.join(map(str,pw[1]))} {pw[0][2]:,} taps (single {one[0][2]:,})"
                print(line)
def kaiser_lp(N, fc, fs, att, gain):
    n = np.arange(N) - (N - 1) / 2; h = 2 * fc / fs * np.sinc(2 * fc / fs * n) * np.kaiser(N, 0.1102 * (att - 8.7))
    return h * gain / h.sum()
def verify(fac, A=180., fp=20000., fstop=24100.):
    K = len(fac); F = FS; tot = np.array([1.0]); Ns = []; Ltot = int(np.prod(fac))
    for i, L in enumerate(fac):
        Fo = F * L; a = A + 20 * log10(K); hi = fstop if i == 0 else F - fp
        N = klen(a, Fo, hi - fp); N += 1 - N % 2; Ns.append(N)
        h = kaiser_lp(N, (fp + hi) / 2, Fo, a, L)
        up = np.zeros((len(tot) - 1) * L + 1); up[::L] = tot; tot = np.convolve(up, h); F = Fo
    n = 1 << 20; H = np.abs(np.fft.rfft(tot, n)) / Ltot; f = np.arange(len(H)) * F / n
    im = np.zeros(len(f), bool)
    for m in range(1, Ltot // 2 + 1): im |= np.abs(f - m * FS) <= fp
    pb = 20 * np.log10(H[f <= fp])
    print(f"  {'.'.join(map(str,fac)):10s} taps {Ns}: passband ripple {pb.max()-pb.min():.2e} dB, worst image of 0-20k {20*np.log10(H[im].max()):.1f} dB, total span {len(tot)/F*1e3:.2f} ms")
if __name__ == "__main__":
    search()
    print("\n== real designs (Kaiser windowed sincs), x16, target 180 dB")
    for f in ((16,), (2, 8), (4, 4), (2, 2, 4), (2, 2, 2, 2)): verify(f)
