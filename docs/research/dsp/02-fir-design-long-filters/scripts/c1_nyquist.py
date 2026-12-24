# SPDX-License-Identifier: MIT
"""Candidate C1N: C1's depth and 21-kHz edge with the transition centred on Nyquist (computed here).
h[c+k] = 16 * sinc(k/16)/16 * w: the sine comes from sin(pi k/16), k mod 32, so h[c+16j] = 0 exactly and h[c] = 1 exactly
(no division by the sum: that would spoil the copying).  Also: images left for a flat source and for the density
percentiles of topic 04's library census (library_census.out), and the independent experimenter's lengths.
Usage: python3 c1_nyquist.py"""
import numpy as np
import c1_spec_lib as C

FS, FN = C.FS, 22050.0
L = np.longdouble
PI = L("3.14159265358979323846264338327950288")
SIN = [np.sin(PI * j / 16) if j <= 8 else np.sin(PI * (16 - j) / 16) for j in range(17)]
SIN = np.array([L(0) if j in (0, 16) else SIN[j] for j in range(17)] + [-SIN[j] for j in range(1, 16)], L)


def kernel(M, beta):
    k = np.arange(M + 1); r = k.astype(L) / M
    w = C.i0l(L(beta) * np.sqrt((1 - r) * (1 + r))) / C.i0l(L(beta))
    h = np.empty(M + 1, L); h[0] = 1; h[1:] = SIN[k[1:] % 32] * 16 / (PI * k[1:].astype(L))
    h = (h * w).astype(float)
    return np.concatenate([h[:0:-1], h])


def report(M, beta, fp, tag):
    h = kernel(M, beta); c = M
    f, H = C.resp(h); H = H / 16
    fst = 2 * FN - fp
    pe = 20 * np.log10(np.abs(H[f <= fp] - 1).max()); se = 20 * np.log10(np.abs(H[f >= fst]).max())
    z = np.abs(h[c % 16::16]); z = np.delete(z, c // 16)
    print(f"{tag}: N = {2*M+1} ({(2*M+1)/16:.1f}/phase), beta {beta:.4f}, edges {fp:.0f}/{fst:.0f} Hz: pass {pe:.1f} dB, stop {se:.1f} dB, "
          f"latency {M/FS*1e3:.3f} ms, step peak {np.cumsum(h).max()/16:.4f}, h[c] = {h[c]!r}, largest other tap of the copy branch {z.max():.1e}")
    print("      pre-ringing ms above -40/-60/-80/-100/-120/-144/-200 dB: " + " ".join(f"{v:.2f}" for v in C.ring(h)), flush=True)
    return f, H


D, b = C.kai.D(260.0)
print("# 1. sizes: D(260 dB) = %.4f, N = D fs / 2066 = %.0f" % (D, D * FS / 2066))
for M in (3047, 3055, 3071):
    f, H = report(M, b, 21017.0, "C1N")
f, H = report(3055, b, 21017.0, "C1N, the one specified")
print("# 2. response, and the image of a component at f, dB")
q = np.array([20000, 21000, 21017, 21100, 21200, 21300, 21400, 21500, 21600, 21700, 21800, 21900, 22000, 22050])
g = np.interp(q, f, H); im = np.interp(44100 - q, f, H)
for a, u, v in zip(q, g, im):
    print(f"   {a:6d} Hz: gain {20*np.log10(abs(u)):9.4f}   image at {44100-a:6d} Hz {20*np.log10(abs(v)):8.1f}")
print("# 3. image power: equivalent bandwidth at Nyquist's density, and dBFS rms from the census percentiles")
x = np.linspace(21000.0, 22050.0, 4201); dx = x[1] - x[0]
G2 = np.interp(44100 - x, f, H) ** 2; P2 = np.interp(x, f, H) ** 2
print("   flat source: image power %.1f Hz of input density = %.1f dB re the whole signal; attenuation missing below Nyquist %.1f dB"
      % (G2.sum() * dx, 10 * np.log10(G2.sum() * dx / 22050), 10 * np.log10(((1 - np.sqrt(P2)) ** 2).sum() * dx / 22050)))
for pc, a, n in ((5, -137.4, -141.3), (25, -119.6, -127.7), (50, -110.0, -116.2), (75, -100.9, -106.9), (95, -87.6, -93.9)):
    d = 10 ** (np.interp(x, [21030, 22000], [a, n]) / 10)
    print(f"   {pc:2d}th percentile densities ({a}, {n} dBFS/Hz): content 21.0-22.05 kHz {10*np.log10(d.sum()*dx):6.1f} dBFS, its images above 22.05 kHz "
          f"{10*np.log10((d*G2).sum()*dx):6.1f} dBFS")
print("# 4. the independent experimenter's cases: Nyquist-centred Kaiser, 20 kHz passband")
for A in (320.0, 330.0):
    d, bb = C.kai.D(A)
    print(f"   {A:.0f} dB: law N = {d*FS/4100:.0f}, beta {bb:.3f}")
report(1920, C.kai.D(320.0)[1], 20000.0, "3,841 taps")
report(2048, 36.03125, 20000.0, "4,097 taps")
