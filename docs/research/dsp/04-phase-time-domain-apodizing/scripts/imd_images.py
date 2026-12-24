# SPDX-License-Identifier: MIT
"""Images left by NOS (zero-order hold) and slow/short reconstruction filters at 44.1k, and what a weakly nonlinear
downstream stage folds back into the audio band from them.  Model: twin tone 19 + 20 kHz, each at -6 dBFS,
44.1k samples; reconstruction to a 'continuous' grid at 64 x 44.1k = 2.8224 MHz; then y = x + a2 x^2 + a3 x^3 with
a2 = a3 = 1e-3 (about -66 dB / -72 dB harmonics at full scale), optionally after a 2nd-order analogue low-pass.
Run: python3 imd_images.py   (writes imd_images.out)
"""
import numpy as np
from scipy.signal import firwin, kaiserord, butter, sosfilt

FS0, OS = 44100.0, 64
FS = FS0 * OS
T = 0.5


def kaiser_lp(fs, fp, fst, A):
    N, beta = kaiserord(A, (fst - fp) / (fs / 2))
    N |= 1
    return firwin(N, (fp + fst) / 2, window=("kaiser", beta), fs=fs)


def spectrum_db(y):
    n = y.size
    from scipy.signal.windows import blackmanharris
    w = blackmanharris(n)
    Y = np.abs(np.fft.rfft(y * w)) / (np.sum(w) / 2)
    f = np.fft.rfftfreq(n, 1 / FS)
    return f, 20 * np.log10(Y + 1e-30)


def main():
    L = []
    P = L.append
    P("# imd_images.py output (computed here)")
    n0 = int(T * FS0)
    t0 = np.arange(n0) / FS0
    x0 = 0.5 * np.sin(2 * np.pi * 19000 * t0) + 0.5 * np.sin(2 * np.pi * 20000 * t0)
    z = np.zeros(n0 * OS); z[::OS] = x0 * OS
    recons = {
        "NOS (zero-order hold)": np.ones(OS) / OS * OS / OS,  # ZOH kernel: OS ones, gain 1 after the x OS stuffing
        "slow linear 15.7-28.2k (ESS-like), 82 dB": kaiser_lp(FS, 15750, 28180, 82),
        "half-band 20-24.1k, 100 dB": kaiser_lp(FS, 20000, 24100, 100),
        "sharp 20-22.05k, 120 dB": kaiser_lp(FS, 20000, 22050, 120),
    }
    recons["NOS (zero-order hold)"] = np.ones(OS) / OS
    for post in (None, 50000.0):
        P(f"\n## analogue post-filter: {'none' if post is None else '2nd-order Butterworth at %.0f kHz' % (post/1e3)}")
        for nm, h in recons.items():
            n = 1 << int(np.ceil(np.log2(z.size + h.size)))
            x = np.fft.irfft(np.fft.rfft(z, n) * np.fft.rfft(h, n), n)[: z.size]
            if post:
                sos = butter(2, post, fs=FS, output="sos")
                x = sosfilt(sos, x)
            x = x[int(0.05 * FS): int(0.45 * FS)]
            f, X = spectrum_db(x)
            def lev(fr):
                i = np.argmin(np.abs(f - fr)); return X[i - 3:i + 4].max()
            img = [lev(fr) for fr in (24100, 25100, 63100, 64100, 69100)]
            y = x + 1e-3 * x ** 2 + 1e-3 * x ** 3
            f, Y = spectrum_db(y)
            band = (f > 200) & (f < 20000)
            # exclude the tones and the products the ideal signal itself makes (1k, 18k)
            mask = band.copy()
            for fr in (19000, 20000, 1000, 18000):
                mask &= np.abs(f - fr) > 40
            # list the strongest in-band spurs
            Yb = np.where(mask, Y, -400)
            idx = []
            for i in np.argsort(Yb)[::-1]:
                if Yb[i] < -200:
                    break
                if all(abs(f[i] - f[j]) > 80 for j in idx):
                    idx.append(i)
                if len(idx) == 6:
                    break
            p_lin = np.sum(10 ** (Yb[mask] / 10))
            P(f"  {nm:42s} droop@19k {lev(19000)+6.02:6.2f} dB | images 24.1/25.1/63.1/64.1/69.1k: " + " ".join(f"{v:6.1f}" for v in img) + " dBFS")
            P(f"      in-band spurs (excluding 1k, 18k): " + ", ".join(f"{f[i]/1e3:.1f}k {Y[i]:.1f}" for i in idx) + " dBFS")
            ref = [lev2 for lev2 in (Y[np.argmin(np.abs(f - 1000))], Y[np.argmin(np.abs(f - 18000))])]
            P(f"      reference products of the tones themselves: 1k {ref[0]:.1f} dBFS, 18k {ref[1]:.1f} dBFS")
    out = "\n".join(L)
    print(out)
    open(__file__.replace(".py", ".out"), "w").write(out + "\n")


if __name__ == "__main__":
    main()
