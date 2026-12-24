# SPDX-License-Identifier: MIT
"""Four checks behind the corrections of the second reading (computed here):
1. the tail of a Parks-McClellan filter against a Kaiser one: algebraic or not, one frequency or two;
2. the ring-length law: ring above -100 dB x transition width, for linear, half-way and minimum phase;
3. transients that ring more than a single-sample impulse;
4. near-Gaussian shapes against dCS Filter 5's three measured points; NOS through a static nonlinearity = aliasing;
5. DPSS / Kaiser / Gaussian concentration without the 1 - x cancellation; Gaussian- vs Kaiser-sinc width by two definitions.
Run: python3 tail_and_shape.py
"""
import numpy as np
from scipy.signal import remez, firwin, kaiserord, bessel, freqs
from scipy.signal.windows import dpss, kaiser, gaussian
OUT = []
def P(s):
    print(s, flush=True); OUT.append(s)
db = lambda x: 20 * np.log10(np.maximum(np.abs(x), 1e-300))


def klp(fs, fp, fst, A):
    N, b = kaiserord(A, (fst - fp) / (fs / 2)); N |= 1
    return firwin(N, (fp + fst) / 2, window=("kaiser", b), fs=fs)


def blend(h, p, nfft):
    H = np.abs(np.fft.rfft(h, nfft)); H /= H[0]
    c = np.fft.irfft(.5 * np.log(H ** 2 + 1e-26), nfft); c[1:nfft // 2] *= 2; c[nfft // 2 + 1:] = 0
    C = np.fft.rfft(c)
    return np.roll(np.fft.irfft(np.exp(C.real + 1j * (1 - p) * C.imag), nfft), nfft // 2)


def ext(g, fs, th=-100):
    a = np.abs(g); k = int(a.argmax()); w = int(.03 * fs)      # +-30 ms: beyond it only the cepstrum's wrap-around
    i = np.nonzero(a[max(k - w, 0):k + w] > a[k] * 10 ** (th / 20))[0] + max(k - w, 0)
    return (k - i[0]) / fs * 1e3, (i[-1] - k) / fs * 1e3


def main():
    P("# tail_and_shape.py output (computed here)")
    fs = 88200.0
    P("\n## 1. Tail envelopes, 20-22.05 kHz at 88.2k (dB re peak, maximum over a 0.15 ms window), and the tail's strongest frequency")
    filters = {"Kaiser 120 dB, 337 taps": klp(fs, 20000, 22050, 120),
               "PM equal ripple, 311 taps": remez(311, [0, 20000, 22050, 44100], [1, 0], weight=[1, 1], fs=fs, maxiter=300),
               "PM 225, .01 dB/120 dB": remez(225, [0, 20000, 22050, 44100], [1, 0], weight=[1, 1151], fs=fs, maxiter=300)}
    for nm, h in filters.items():
        c = h.size // 2; a = np.abs(h) / np.abs(h[c]); r = []
        for t in (.25, .5, .75, 1.0, 1.2, 1.5, 1.7):
            i = c - int(t * 1e-3 * fs); s = a[max(i - 13, 0): i + 1] if i >= 0 else []
            r.append(f"{t:g}ms {db(max(s)):.0f}" if len(s) else f"{t:g}ms -")
        seg = h[: c - 44]; S = np.abs(np.fft.rfft(seg * np.hanning(seg.size), 1 << 18)); f = np.fft.rfftfreq(1 << 18, 1 / fs)
        H = np.abs(np.fft.rfft(h, 1 << 18)); sb = db(H[f >= 22050].max())
        P(f"  {nm:28s} stop {sb:6.1f} dB: " + ", ".join(r) + f"; end tap {db(a[0]):.0f} dB; tail peak {f[S.argmax()]:.0f} Hz")
    P("\n## 2. Ring above -100 dB (ms, one side; for minimum phase the post side) x transition width (kHz)")
    fs = 176400.0
    for fp, fst in ((20000, 22050), (21000, 22050), (21500, 22050), (18400, 22050), (20000, 24100), (16000, 28000)):
        h = klp(fs, fp, fst, 120); D = (fst - fp) / 1e3; r = []
        for p in (1, .5, 0):
            e = ext(blend(h, p, 1 << 19), fs); r.append(f"p={p}: pre {e[0]:.2f} post {e[1]:.2f} (post x D = {e[1]*D:.2f}, sum x D = {(e[0]+e[1])*D:.2f})")
        P(f"  {fp/1e3:g}-{fst/1e3:g}k: " + "; ".join(r))
    P("\n## 3. Pre-ring extent (ms before the peak above -60/-80 dB) of a 21.0-22.05 kHz linear filter for 44.1k inputs with different spectra")
    h = klp(705600.0, 21000, 22050, 120)
    n = np.arange(-32, 33)
    sigs = {"single sample (flat)": (n == 0) * 1.0,
            "two-sample average (falls to 0 at 22.05k)": (n == 0) * .5 + (n == 1) * .5,
            "first difference (rises to +6 dB at 22.05k)": (n == 0) * 1.0 - (n == 1) * 1.0,
            "8-cycle 20 kHz burst, Hann": np.where(np.abs(n) < 9, np.cos(2 * np.pi * 20000 / 44100 * n) * np.cos(np.pi * n / 18) ** 2, 0),
            "8-cycle 21.5 kHz burst, Hann": np.where(np.abs(n) < 9, np.cos(2 * np.pi * 21500 / 44100 * n) * np.cos(np.pi * n / 18) ** 2, 0),
            "5 kHz-wide pulse": np.exp(-(n / 5.0) ** 2)}
    for nm, x in sigs.items():
        z = np.zeros(65 * 16); z[::16] = x; M = 1 << 17
        y = np.fft.irfft(np.fft.rfft(z, M) * np.fft.rfft(h, M), M)
        P(f"  {nm:46s} " + " / ".join(f"{ext(y, 705600.0, th)[0]:.2f}" for th in (-60, -80)))
    P("\n## 4a. dCS F5 at 192k in, measured -0.4/-1.6/-6.5 dB at 10/20/40 kHz: shapes scaled to -1.6 dB at 20 kHz")
    f = np.array([10e3, 20e3, 40e3, 60e3, 80e3, 96e3])
    from scipy.optimize import brentq
    shapes = {"Gaussian": lambda s: -((f / 1e4) ** 2) * s,
              "cubic B-spline (sinc^4)": lambda s: 4 * db(np.sinc(f * s / 1e5)),
              "triangle (sinc^2)": lambda s: 2 * db(np.sinc(f * s / 1e5)),
              "Bessel, 6th order": lambda s: db(freqs(*bessel(6, 2 * np.pi * 1e5 / s, analog=True, norm="mag"), worN=2 * np.pi * f)[1])}
    for nm, g in shapes.items():
        s = brentq(lambda s: g(s)[1] + 1.6, .05, 3 if 'Bessel' not in nm else 30)
        P(f"  {nm:26s} " + " ".join(f"{x:7.2f}" for x in g(s)) + "   dB at 10/20/40/60/80/96 kHz")
    P("\n## 4b. y = x + 1e-3 x^2 + 1e-3 x^3 applied to a zero-order hold of 19+20 kHz at 44.1k equals the hold of the same function of the samples")
    N = 44100; t = np.arange(N) / 44100; x = .5 * np.sin(2 * np.pi * 19000 * t) + .5 * np.sin(2 * np.pi * 20000 * t)
    g = lambda v: v + 1e-3 * v ** 2 + 1e-3 * v ** 3
    X = np.abs(np.fft.rfft(g(x))) * 2 / N
    P("  44.1k samples of g(x), times sinc(f/fs): " + ", ".join(f"{k/1e3:g}k {db(X[k]*np.sinc(k/44100)):.1f}" for k in (1000, 4100, 5100, 6100, 13900, 14900)) +
      " dBFS;  max |g(hold(x)) - hold(g(x))| = %.1e" % np.abs(g(np.repeat(x, 8)) - np.repeat(g(x), 8)).max())
    P("\n## 5a. Energy outside |f| <= W, summed directly outside the band (N = 1001)")
    N = 1001; M = 1 << 18; ff = np.abs(np.fft.fftfreq(M))
    def out_e(w, W):
        S = np.abs(np.fft.fft(w, M)) ** 2; return 10 * np.log10(S[ff > W].sum() / S.sum())
    for NW in (4, 6, 8, 10):
        W = NW / N; w = dpss(N, NW); k = out_e(kaiser(N, np.pi * NW), W)
        gs = min(out_e(gaussian(N, s * N / 2), W) for s in np.linspace(.08, .5, 85))
        c = np.pi * NW; asym = 10 * np.log10(4 * np.sqrt(np.pi) * 2 * np.sqrt(c) * np.exp(-2 * c))
        P(f"  NW={NW}: DPSS {out_e(w, W):7.1f} dB (Slepian's asymptote {asym:7.1f}), Kaiser {k:7.1f}, best Gaussian {gs:7.1f}")
    P("\n## 5b. Gaussian- against Kaiser-windowed sinc, same length and stopband: transition measured from -0.01 dB, or symmetric (ripple = stopband)")
    fs = 88200.0
    for N, A in ((255, 100), (1023, 140), (2047, 180)):
        n = np.arange(N) - N // 2; res = {}
        for kind in ("kaiser", "gauss"):
            best = [1e9, 1e9]
            for p in (np.linspace(6, 26, 161) if kind == "kaiser" else np.linspace(.09, .4, 156)):
                w = kaiser(N, p) if kind == "kaiser" else gaussian(N, p * N / 2)
                h = np.sinc(2 * 21000 / fs * n) * w; H = np.abs(np.fft.rfft(h, 1 << 16)); H /= H[0]
                fr = np.arange(H.size) * fs / (1 << 16); ds = 10 ** (-A / 20)
                hi = np.nonzero(H > ds)[0].max() + 1
                if hi >= H.size - 2: continue
                e1 = np.argmax(H < 10 ** (-.01 / 20)); e2 = np.argmax(np.abs(H - 1) > ds)
                best[0] = min(best[0], fr[hi] - fr[e1]); best[1] = min(best[1], fr[hi] - fr[e2])
            res[kind] = best
        k, g = res["kaiser"], res["gauss"]
        P(f"  N={N}, {A} dB: from -0.01 dB: {k[0]:.0f} / {g[0]:.0f} Hz (x{g[0]/k[0]:.2f}); symmetric: {k[1]:.0f} / {g[1]:.0f} Hz (x{g[1]/k[1]:.2f})")
    open(__file__.replace(".py", ".out"), "w").write("\n".join(OUT) + "\n")


if __name__ == "__main__":
    main()
