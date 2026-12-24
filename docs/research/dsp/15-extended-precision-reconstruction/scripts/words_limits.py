# SPDX-License-Identifier: MIT
"""topic 15: what limits a filter on RECORDED words (computed here, binary64).
1. Error of the finite filter against the ideal interpolation of the words as given: only the words' noise inside the transition band counts.
   E = s^2 * 2 * integral_0^fN (1-H)^2 df / fN  (Nyquist-centred: images above fN mirror the droop below it).  Expected value, no random run.
2. Word types.  3. How long one would have to average.   Usage: python3 words_limits.py"""
import numpy as np
L = 16
def share(N, D):
    beta = np.pi * D / 2; t = np.arange(N) - (N - 1) // 2
    h = np.sinc(t / L) * np.i0(beta * np.sqrt(np.clip(1 - (2 * t / (N - 1)) ** 2, 0, 1))) / np.i0(beta) / L
    K = 1 << (int(np.ceil(np.log2(N))) + 3 if N < 5e5 else 23); x = np.zeros(K); x[:(N + 1) // 2] = h[(N - 1) // 2:]; x[-((N - 1) // 2):] = h[:(N - 1) // 2]
    H = np.fft.rfft(x).real; m = K // (2 * L)
    e = 1 - H[:m + 1]; return 10 * np.log10(2 * (np.sum(e[:-1] ** 2) + .5 * e[-1] ** 2) / m)
lsb = lambda b: 20 * np.log10(2. ** (1 - b))
W = (("16-bit TPDF", lsb(16) - 6.02), ("24-bit TPDF", lsb(24) - 6.02), ("32-bit TPDF", lsb(32) - 6.02))
print("1. rms error against the ideal interpolation of the words, dBFS (noise share of the transition, then by word)")
for n, N, D in (("Light", 4097, 23.81), ("Standard", 19777, 23.61), ("60,033 taps, -990 class", 60033, 71.66), ("Intense", 65537, 23.0), ("2^20 taps, same depth as Intense", 1048577, 23.0)):
    s = share(N, D); print("   %-34s edge %.3f %%  share %6.1f dB | " % (n, 100 * (1 - D * L / N), s) + "  ".join("%s %7.1f" % (w, v + s) for w, v in W), flush=True)
print("2. rounding error of the word itself, rms")
rng = np.random.default_rng(17); n = 1 << 20; t = 2 * np.pi * (.0831 * np.arange(n) + .1)
for lev in (0, -20, -60):
    a = 10 ** (lev / 20); x = a * np.sin(t); r = 20 * np.log10(a / np.sqrt(2)); out = []
    for nm, y in (("24-bit plain", np.round(x * 2 ** 23) / 2 ** 23), ("24-bit TPDF", np.round(x * 2 ** 23 + rng.random(n) - rng.random(n)) / 2 ** 23), ("32-bit float", x.astype(np.float32).astype(float)), ("32-bit TPDF", np.round(x * 2. ** 31 + rng.random(n) - rng.random(n)) / 2. ** 31)):
        e = 20 * np.log10(np.std(y - x)); out.append("%s %7.1f (%7.1f re signal)" % (nm, e, e - r))
    print("   sine at %4d dBFS: " % lev + " | ".join(out))
print("   24-bit TPDF file, volume -40 dB in wide arithmetic before the filter: noise %.1f dBFS, still %.1f dB under the signal" % (-144.5 - 40, 141.5))
print("3. averaging: a tone at -330 dBFS stands level with the per-bin noise of 24-bit TPDF words after M samples, M/4 = 10^((330-144.5)/10):")
M = 4 * 10 ** ((330 - 144.5) / 10); print("   M = %.1e samples = %.1e years at 48 kHz; for -990 dBFS 10^%.0f samples" % (M, M / 48000 / 3.156e7, np.log10(4) + (990 - 144.5) / 10))
