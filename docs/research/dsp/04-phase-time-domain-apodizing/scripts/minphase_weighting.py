# SPDX-License-Identifier: MIT
"""Exponential weighting (Oppenheim-Schafer; Pei & Lin 2005/2006) against the lift, as cures for slow cepstral decay (computed here).
Weighting: w[n] = a^n h[n] moves unit-circle zeros to radius a, so the cepstrum falls as a^n/n; take the minimum-phase part of w; multiply by a^-n.
A zero of h at radius r > 1 goes to a r, is reflected to 1/(a r) and comes back at 1/(a^2 r) instead of 1/r: an error that does not shrink with
the FFT, only with 1 - a.  Pei & Lin say the magnitude is 'exactly the same'; the table tests that.
Error = max | |Hm| - |H| | over all frequencies, H(0) = 1.      Run: python3 minphase_weighting.py
"""
import numpy as np
from scipy.signal import remez, firwin
OUT = []
def P(s):
    print(s, flush=True); OUT.append(s)
db = lambda x: 20 * np.log10(np.maximum(x, 1e-300))


def fold(lg, M):
    c = np.fft.irfft(lg, M); c[1:M // 2] *= 2; c[M // 2 + 1:] = 0
    return np.fft.irfft(np.exp(np.fft.rfft(c)), M)


def main():
    P("# minphase_weighting.py output (computed here)")
    G = 1 << 19
    for nm, h, fst, ds in (("Remez 255 taps, 119 dB", remez(255, [0, .2268, .25, .5], [1, 0], weight=[1, 100], fs=1.0, maxiter=200), .25, 1.15e-6),
                           ("Kaiser 4095 taps, 150 dB", firwin(4095, .2384, window=("kaiser", 15.6), fs=1.0), .2430, 3e-8)):
        N = h.size; A = np.abs(np.fft.rfft(h, G)); f = np.arange(A.size) / G; sb = f >= fst; pb = f < .22
        P(f"\n{nm}: original stopband {db(A[sb].max()):.1f} dB")
        for k in (16, 64, 256):
            M = 1 << int(np.ceil(np.log2(k * N)))
            for tot in (0, .01, .1, .3, 1.0, 3.0):                      # a^N = 10^-tot
                a = 10 ** (-tot / N); w = h * a ** np.arange(N)
                g = fold(np.log(np.maximum(np.abs(np.fft.rfft(w, M)), 1e-17)), M)[:N] * a ** -np.arange(N)
                Hm = np.abs(np.fft.rfft(g, G))
                P(f"  FFT {k:4d}xN, weighting a^N = {a**N:7.3f}: worst error {db(np.abs(Hm-A).max()):7.1f} dB, passband error {np.abs(db(Hm[pb]/A[pb])).max():.1e} dB ({np.ptp(db(Hm[pb]/A[pb]))/2:.1e} after a gain correction), stopband {db(Hm[sb].max()):7.1f} dB")
            g = fold(.5 * np.log(np.abs(np.fft.rfft(h, M)) ** 2 + ds ** 2 / 9), M)[:N]; Hm = np.abs(np.fft.rfft(g, G))
            P(f"  FFT {k:4d}xN, lift by stopband/3        : worst error {db(np.abs(Hm-A).max()):7.1f} dB, passband error {np.abs(db(Hm[pb]/A[pb])).max():.1e} dB, stopband {db(Hm[sb].max()):7.1f} dB")
    open(__file__.replace(".py", ".out"), "w").write("\n".join(OUT) + "\n")


if __name__ == "__main__":
    main()
