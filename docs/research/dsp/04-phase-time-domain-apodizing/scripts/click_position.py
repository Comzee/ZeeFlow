# SPDX-License-Identifier: MIT
"""Does the 'half-band ADC leaves nothing in the samples' result survive a click that falls BETWEEN two samples?
(a check of apodizing_examples.py, whose click always sits exactly on a sampling instant)
A decimator that aliases is not time-invariant: the response to a click at tau (fraction of 1/44.1k) is
  Y(f) = R(f) * sum_k A(f + k fs) exp(-j 2 pi (f + k fs) tau),
so in the alias band the two terms add (tau = 0) or cancel (tau = 1/2).  All ring figures are re the output peak.
Filters: the same Kaiser models as apodizing_examples.py, on a 64x grid (2.8224 MHz) so tau can take 1/64 steps.
Run: python3 click_position.py
"""
import numpy as np
from scipy.signal import firwin, kaiserord
OUT = []
def P(s):
    print(s, flush=True); OUT.append(s)
L = 64; FS = 44100.0 * L; NF = 1 << 21


def klp(fp, fst, A):
    N, b = kaiserord(A, (fst - fp) / (FS / 2)); N |= 1
    return firwin(N, (fp + fst) / 2, window=("kaiser", b), fs=FS)


def minph(h):
    H = np.abs(np.fft.rfft(h, NF)); c = np.fft.irfft(0.5 * np.log(H ** 2 + 1e-16), NF)
    c[1:NF // 2] *= 2; c[NF // 2 + 1:] = 0
    return np.fft.irfft(np.exp(np.fft.rfft(c)), NF)[: h.size]


def ext(y, th):
    a = np.abs(y); k = int(a.argmax()); i = np.nonzero(a > a[k] * 10 ** (th / 20))[0]
    return (k - i[0]) / FS * 1e3, (i[-1] - k) / FS * 1e3


def main():
    P("# click_position.py output (computed here)")
    adcs = {"half-band 20-24.1k, 100 dB": klp(20000, 24100, 100), "sharp 20-22.05k, 120 dB": klp(20000, 22050, 120),
            "Audition-like 21.5-22.05k, 120 dB": klp(21500, 22050, 120)}
    r3 = klp(20000, 22050, 120)
    recs = {"R1 half-band 20-24.1k": klp(20000, 24100, 100), "R3 apodizer 20-22.05k": r3,
            "R4 apodizer 18.4-22.05k": klp(18400, 22050, 110), "R5 min-phase apodizer 20-22.05k": minph(r3)}
    RF = {k: np.fft.rfft(h, NF) for k, h in recs.items()}
    taus = (0, 4, 8, 16, 24, 32)
    for an, h in adcs.items():
        P(f"\n## ADC {an}; click at tau = " + ", ".join(f"{t/L:.3g}" for t in taus) + " sample; ms before the output peak > -60 / > -100 dB (after, > -100)")
        c = h.size // 2
        # what the 44.1k samples themselves hold: largest sample away from the main one(s)
        s = []
        for t in taus:
            x = h[(c + t) % L::L]; a = np.abs(x) / np.abs(x).max(); k = int(a.argmax())
            far = np.abs(np.arange(x.size) - k) > 8
            i = np.nonzero(a > 1e-5)[0]
            s.append(f"{20*np.log10(a[far].max()):6.1f} dB, > -100 dB for {(i[-1]-i[0]+1):3d} samples")
        P("  samples: largest beyond +-8 samples; extent: " + " | ".join(s))
        for rn in recs:
            row = []
            for t in taus:
                x = np.zeros(h.size); o = (c + t) % L; x[o::L] = h[o::L]
                y = np.fft.irfft(np.fft.rfft(x, NF) * RF[rn], NF)
                y = np.roll(y, NF // 4)
                a, b = ext(y, -60), ext(y, -100); row.append(f"{a[0]:4.2f}/{b[0]:4.2f} ({b[1]:4.2f})")
            P(f"  {rn:32s} " + "  ".join(row))
    open(__file__.replace(".py", ".out"), "w").write("\n".join(OUT) + "\n")


if __name__ == "__main__":
    main()
