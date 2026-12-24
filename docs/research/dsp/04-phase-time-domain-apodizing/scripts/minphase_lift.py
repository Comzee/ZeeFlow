# SPDX-License-Identifier: MIT
"""An exact way round the cepstrum's 1/n aliasing: factor |H|^2 + e^2 instead of |H|^2.
|H|^2 + e^2 is still the autocorrelation of a length-N sequence (e^2 only changes lag 0), so its minimum-phase factor has
exactly N taps; and it has no zero on the unit circle, so its cepstrum decays geometrically and the needed FFT is small.
Price: the stopband becomes sqrt(|H|^2+e^2), at most 3 dB worse at the ripple peaks when e = stopband level, less for
smaller e.
Run: python3 minphase_lift.py
"""
import numpy as np
from scipy.signal import remez, firwin
OUT = []
def P(s):
    print(s, flush=True); OUT.append(s)
db = lambda x: 20 * np.log10(np.maximum(x, 1e-300))


def mp(h, M, mode, e):
    H = np.abs(np.fft.rfft(h, M))
    if mode == "lift": lg = 0.5 * np.log(H ** 2 + e ** 2)
    else: lg = np.log(np.maximum(H, 1e-15))
    c = np.fft.irfft(lg, M); c[1:M // 2] *= 2; c[M // 2 + 1:] = 0
    return np.fft.irfft(np.exp(np.fft.rfft(c)), M)


def main():
    P("# minphase_lift.py output (computed here)")
    P("tail = energy beyond N taps; err = max | |Hm| - target | over all f, target = |H| (direct) or sqrt(|H|^2+e^2) (lift)")
    for nm, h, fst, ds in (("Remez 255 taps, 119 dB", remez(255, [0, .2268, .25, .5], [1, 0], weight=[1, 100], fs=1.0, maxiter=200), .25, 1.15e-6),
                           ("Kaiser 4095 taps, 150 dB", firwin(4095, .2384, window=("kaiser", 15.6), fs=1.0), .2430, 3e-8)):
        N = h.size
        P(f"\n{nm}")
        G = 1 << 19
        A = np.abs(np.fft.rfft(h, G)); f = np.arange(A.size) / G; sb = f >= fst
        P(f"  linear original: stopband {db(A[sb].max()):.1f} dB")
        for mode, e in (("direct", 0), ("lift", ds), ("lift", ds / 3), ("lift", ds / 10)):
            tgt = A if mode == "direct" else np.sqrt(A ** 2 + e ** 2)
            for k in (4, 16, 64, 256):
                M = 1 << int(np.ceil(np.log2(k * N)))
                g = mp(h, M, mode, e)
                tail = np.sum(g[N:] ** 2) / np.sum(g ** 2)
                Hm = np.abs(np.fft.rfft(g[:N], G))
                P(f"  {mode:6s} e={e:8.1e} FFT {k:4d}xN: tail {10*np.log10(tail+1e-300):7.1f} dB, err {db(np.abs(Hm-tgt).max()):7.1f} dB, stopband {db(Hm[sb].max()):7.1f} dB")
    open(__file__.replace(".py", ".out"), "w").write("\n".join(OUT) + "\n")


if __name__ == "__main__":
    main()
