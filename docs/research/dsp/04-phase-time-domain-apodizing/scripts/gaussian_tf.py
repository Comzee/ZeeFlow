# SPDX-License-Identifier: MIT
"""Time-frequency limits: uncertainty products, Gaussian vs brickwall, prolate (DPSS) concentration, Gaussian- vs
Kaiser-windowed sinc at equal stopband, dCS Filter 5 against a Gaussian law, Bessel/Butterworth step responses.
Run: python3 gaussian_tf.py   (writes gaussian_tf.out)
"""
import numpy as np
from scipy.signal import firwin, freqz, bessel, butter, lti, step
from scipy.signal.windows import dpss, kaiser, gaussian


def rms_widths(h, fs, nfft=1 << 18):
    t = (np.arange(h.size) - (h.size - 1) / 2) / fs
    e = h ** 2
    t0 = np.sum(t * e) / e.sum()
    dt = np.sqrt(np.sum((t - t0) ** 2 * e) / e.sum())
    H = np.abs(np.fft.rfft(h, nfft)) ** 2
    f = np.fft.rfftfreq(nfft, 1 / fs)
    df = np.sqrt(np.sum(f ** 2 * H) / H.sum())  # one-sided about 0 (low-pass: centred at DC)
    return dt, df


def lp_metrics(h, fs, A):
    w, H = freqz(h, worN=1 << 17, fs=fs)
    d = 20 * np.log10(np.abs(H) / np.abs(H[0]) + 1e-300)
    f_pass = w[np.argmax(d < -0.01)]
    # first frequency after which the response stays below -A
    above = np.nonzero(d > -A)[0]
    f_stop = w[above.max() + 1] if above.size and above.max() + 1 < w.size else np.nan
    return f_pass, f_stop


def main():
    L = []
    P = L.append
    P("# gaussian_tf.py output (computed here)")
    P(f"\n## Uncertainty: RMS duration x RMS bandwidth >= 1/(4 pi) = {1/(4*np.pi):.5f}, equality only for the Gaussian")
    fs = 705600.0
    n = 20001
    t = (np.arange(n) - n // 2) / fs
    sig = 1 / (2 * np.pi * 24064.0)  # time sigma of the Gaussian whose magnitude is -3 dB at 20 kHz
    g = np.exp(-t ** 2 / (2 * sig ** 2))
    cases = {"Gaussian (-3 dB at 20 kHz)": g}
    for N in (101, 1001, 10001):
        cases[f"sinc fc=21025, rectangular, N={N}"] = np.sinc(2 * 21025 / fs * (np.arange(N) - N // 2))
    cases["Kaiser 120 dB 20-22.05k"] = firwin(int(7.8 * fs / 2050) | 1, 21025, window=("kaiser", 0.1102 * (120 - 8.7)), fs=fs)
    tt = (np.arange(4 * 16 + 1) - 32) / 16.0
    bs3 = np.maximum(0, np.where(np.abs(tt) < 1, 2 / 3 - tt ** 2 + np.abs(tt) ** 3 / 2, (2 - np.abs(tt)) ** 3 / 6))
    cases["cubic B-spline at 44.1k (x16)"] = bs3
    for nm, h in cases.items():
        dt, df = rms_widths(h, fs)
        P(f"  {nm:40s} dt {dt*1e6:9.2f} us  df {df/1e3:8.2f} kHz  product {dt*df:.5f}")
    P("  (a brickwall's RMS duration diverges: |sinc|^2 t^2 ~ const, so dt grows like sqrt(N); see the N column)")

    P("\n## Why a Gaussian cannot be a brick wall: |H| = exp(-f^2/(2 s^2)); attenuation in dB grows as f^2")
    for f3 in (20000, 10000, 4200):
        s = f3 / np.sqrt(2 * 0.3 * np.log(10) / 2 * 1)  # placeholder, recomputed below
        s = f3 / np.sqrt(0.3 * np.log(10))  # -3 dB: f^2/(2 s^2) = 0.15 ln 10 -> s = f/sqrt(0.3 ln10)
        def att(f):
            return (f / s) ** 2 / 2 * 20 / np.log(10)
        P(f"  -3 dB at {f3/1e3:g} kHz: -{att(20000):.2f} dB at 20k, -{att(22050):.2f} at 22.05k, -{att(24100):.2f} at 24.1k; "
          f"-100 dB at {s*np.sqrt(2*100/20*np.log(10))/1e3:.1f} kHz")
    P("  dCS Vivaldi One Filter 5 (192k input), measured -0.4 dB/10k, -1.6 dB/20k, -6.5 dB/40k: a Gaussian with")
    s = 20000 / np.sqrt(2 * 1.6 / 20 * np.log(10))
    P(f"   -1.6 dB at 20k predicts {-(10000/s)**2/2*20/np.log(10):.2f} dB at 10k and {-(40000/s)**2/2*20/np.log(10):.2f} dB at 40k")

    P("\n## Prolate spheroidal (DPSS) concentration vs Kaiser and Gaussian windows, same length and main-lobe width")
    N = 1001
    for NW in (4, 6, 8, 10):
        W = NW / N
        w_d, lam = dpss(N, NW, Kmax=1, return_ratios=True)
        w_d = w_d[0] if w_d.ndim > 1 else w_d
        beta = np.pi * NW  # Kaiser approximation of DPSS with alpha = NW (Kaiser & Schafer)
        w_k = kaiser(N, beta)
        # Gaussian window with the same concentration band: choose std so that its spectrum's energy in |f|<W is maximal
        best = None
        for stdf in np.linspace(0.05, 0.5, 91):
            w_g = gaussian(N, std=stdf * N / 2)
            c = conc(w_g, W)
            if best is None or c > best[0]:
                best = (c, stdf)
        P(f"  NW={NW}: out-of-band energy 1-lambda: DPSS {1-lam[0]:.3e} (= {10*np.log10(max(1-lam[0],1e-300)):.1f} dB), "
          f"Kaiser beta=pi*NW {1-conc(w_k, W):.3e} ({10*np.log10(max(1-conc(w_k,W),1e-300)):.1f} dB), "
          f"best Gaussian {1-best[0]:.3e} ({10*np.log10(max(1-best[0],1e-300)):.1f} dB)")

    P("\n## Gaussian- vs Kaiser-windowed sinc at the same length: transition width needed for a given stopband")
    fs = 88200.0
    for N, A in ((255, 100), (1023, 140), (4095, 180)):
        res = []
        for kind in ("kaiser", "gauss"):
            bestw = None
            for p in np.linspace(2.0, 40.0, 381):
                if kind == "kaiser":
                    win = kaiser(N, p)
                else:
                    win = gaussian(N, std=N / (2 * p / 4))  # p sets sigma = N/(p/2)
                h = np.sinc(2 * 21000 / fs * (np.arange(N) - N // 2)) * win
                fp_, fst_ = lp_metrics(h, fs, A)
                if np.isnan(fst_):
                    continue
                width = fst_ - fp_
                if bestw is None or width < bestw[0]:
                    bestw = (width, p)
            res.append(bestw)
        P(f"  N={N}, stopband {A} dB: Kaiser best transition (-0.01 dB to -{A} dB) {res[0][0]:.0f} Hz; Gaussian window best {res[1][0]:.0f} Hz "
          f"(ratio {res[1][0]/res[0][0]:.3f})")

    P("\n## Analogue: step overshoot of Bessel (Thomson) and Butterworth low-passes (-3 dB at 30 kHz)")
    for nm, fn in (("Bessel", lambda n: bessel(n, 2 * np.pi * 30000, analog=True, norm="mag")),
                   ("Butterworth", lambda n: butter(n, 2 * np.pi * 30000, analog=True))):
        for order in (2, 4, 8):
            b, a = fn(order)
            tt, y = step(lti(b, a), T=np.linspace(0, 300e-6, 30001))
            P(f"  {nm} order {order}: overshoot {100*(y.max()-1):.3f} %")
    out = "\n".join(L)
    print(out)
    open(__file__.replace(".py", ".out"), "w").write(out + "\n")


def conc(w, W, nfft=1 << 18):
    S = np.abs(np.fft.fft(w, nfft)) ** 2
    f = np.fft.fftfreq(nfft)
    return S[np.abs(f) <= W].sum() / S.sum()


if __name__ == "__main__":
    main()
