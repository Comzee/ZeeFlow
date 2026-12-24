# SPDX-License-Identifier: MIT
"""exp6_designs_ultrasonic.py - NTF design families and the ultrasonic noise each puts out, DSD64..DSD1024
(computed here).

For each design: max|NTF|, simulated SNR (1 kHz, A = 0.5 or 0.25 if 0.5 is unstable, 20 Hz-20 kHz), MSA (sine,
bisection on 2^17 samples), and the output noise power in ultrasonic bands, in dB relative to the 0 dB SACD sine
(power 0.125). The Scarlet Book (Part 2, Annex D.4) limits signal + noise in 40-100 kHz (5th-order Butterworth
band edges) to the RMS of a -20 dB SACD sine, i.e. -20 dB on this scale; here the 40-100 kHz band is a plain
FFT band sum (slightly pessimistic against the Butterworth weighting).
Also: the frequency where the shaped noise density first exceeds -160 dB re 0 dB SACD per Hz ("flat-floor
bandwidth", a measure of how far a -160 dB/Hz-clean band extends).
"""
import numpy as np
from sdmlib import *

B = 20000.0
REF = 0.125
bands = [(20e3, 50e3), (40e3, 100e3), (50e3, 100e3), (100e3, 200e3), (200e3, 500e3), (500e3, 1.5e6)]


def lip7zp():
    num = 0.67147148261434210554 * np.polymul(np.polymul([1, -1.8188518739882731732, 0.82800290523865701387],
                                                        [1, -1.8703147300286237302, 0.88232721441979615814]),
                                              [1, -1.9638172195444934487, 0.98421718272643295544])
    den = np.polymul(np.polymul(np.polymul([1, -1.9124580, 0.935593], [1, -1.804714, 0.8264]),
                                [1, -1.737374, 0.758104]), [1, -0.855219])
    return np.roots(den - np.concatenate([[0.0], num])), np.roots(den)


def evaluate(name, fs, z, p):
    sos = to_sos(z, p)
    N = max(1 << 19, 1 << int(np.ceil(np.log2(64 * fs / 1000.0))))
    res = None
    for A in (0.5, 0.25):
        u, f0 = sine(N, fs, 1000.0, A)
        y, bad, st = run_sdm(sos, u, vlim=100.0)
        if bad < 0:
            res = (A, measure(y, fs, f0)["snr"])
            break
    if res is None:
        print(f"{name}: unstable at 0.25"); return
    f, P = spectrum(y, fs, beta=20.0)
    df = fs / len(y)
    bp = []
    for a, b in bands:
        if b <= fs / 2:
            m = (f >= a) & (f < b)
            bp.append(f"{int(a/1e3)}-{int(b/1e3)}k:{10*np.log10(P[m].sum()/REF):.1f}")
    # flat-floor bandwidth: smoothed density
    dens = np.convolve(P / df / REF, np.ones(257) / 257, mode="same")
    over = np.nonzero((f > B) & (10 * np.log10(dens + 1e-300) > -160))[0]
    ffb = f[over[0]] / 1e3 if len(over) else float("nan")
    # MSA
    lo, hi = 0.0, 0.95
    for _ in range(8):
        mid = 0.5 * (lo + hi)
        uu, _ = sine(1 << 17, fs, 1000.0, mid)
        _, b2, _ = run_sdm(sos, uu, vlim=100.0)
        lo, hi = (mid, hi) if b2 < 0 else (lo, mid)
    print(f"{name}: Hinf {hinf(z, p, fs):.2f} MSA {lo:.2f} SNR(A={res[0]}) {res[1]:.1f} | "
          f"-160dB/Hz floor to {ffb:.0f} kHz | " + " ".join(bp), flush=True)


fs = DSD["DSD64"]
print("== DSD64")
for n, H in ((5, 1.5), (7, 1.5), (7, 1.3), (9, 1.5)):
    z, p, fc = butter_for_hinf(n, H, fs, opt_zero_freqs(n, B))
    evaluate(f"DSD64 {n}th Butterworth+opt zeros H{H} (corner {fc/1e3:.0f}k)", fs, z, p)
z, p, rs = cheby2_for_hinf(7, 1.5, B, fs)
evaluate(f"DSD64 7th inverse Chebyshev H1.5 (stopband {rs:.0f} dB)", fs, z, p)
z, p = ntf_butter(5, 100e3, fs, [0.0, 11.9e3, 20.1e3])
evaluate("DSD64 5th SDM2-like (Janssen) 100k", fs, z, p)
z, p = lip7zp()
evaluate("DSD64 Lip7ZP (LV01 psychoacoustic 7th)", fs, z, p)
for rate in ("DSD128", "DSD256", "DSD512", "DSD1024"):
    fs = DSD[rate]
    print("==", rate)
    for n in (5, 7):
        z, p, fc = butter_for_hinf(n, 1.5, fs, opt_zero_freqs(n, B))
        evaluate(f"{rate} {n}th H1.5 (corner {fc/1e3:.0f}k)", fs, z, p)
        for fc in (100e3, 200e3, 400e3):
            if fc < 0.2 * fs:
                z, p = ntf_butter(n, fc, fs, opt_zero_freqs(n, B))
                evaluate(f"{rate} {n}th corner {fc/1e3:.0f}k", fs, z, p)
