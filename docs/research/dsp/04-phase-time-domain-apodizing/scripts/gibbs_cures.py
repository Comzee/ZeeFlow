# SPDX-License-Identifier: MIT
"""The classical cures of the Gibbs phenomenon as audio filters.
1. Summation kernels cut at B = 22.05 kHz: Dirichlet (sharp), Lanczos sigma, Fejer (Cesaro), Jackson-type, raised cosine, de la Vallee Poussin with
   passbands of 10, 15, 18, 20 kHz: step overshoot, gain at 10/15/20 kHz, tail law, ring above -60/-100 dB.
Run: python3 gibbs_cures.py
"""
import numpy as np
OUT = []
def P(s):
    print(s, flush=True); OUT.append(s)
B, FS, N = 22050.0, 22050.0 * 64, 1 << 21
f = np.arange(N // 2 + 1) * FS / N; x = f / B; ins = x < 1


def kern(H):
    H = np.where(ins, H, 0.0); H = np.where(np.isclose(x, 1.0), H + 0.0, H)
    h = np.roll(np.fft.irfft(H, N), N // 2); s = np.cumsum(h); a = np.abs(h) / h.max(); c = N // 2; r = []
    for th in (1e-3, 1e-5):
        i = np.nonzero(a > th)[0]; r.append((c - i[0]) / FS * 1e3)
    m = lambda t0, t1: a[c + int(t0 * FS): c + int(t1 * FS)].max()
    sl = np.log2(m(.004, .008) / m(.008, .016))
    return 100 * (s.max() - 1), r, sl, h.min() / h.max()


def main():
    P("# gibbs_cures.py output (computed here)")
    P("\n## 1. Summation kernels, all zero above 22.05 kHz: step overshoot %, gain dB at 10/15/20 kHz, one-sided ring ms > -60 / > -100 dB, tail exponent (t^-n), most negative tap re peak")
    vp = lambda fp: np.clip((B - f) / (B - fp), 0, 1)
    jack = np.where(x < .5, 1 - 6 * x ** 2 + 6 * x ** 3, 2 * (1 - np.minimum(x, 1)) ** 3)
    for nm, H in (("Dirichlet (ideal low-pass)", np.ones_like(f)), ("Lanczos sigma, sinc(f/B)", np.sinc(x)), ("Lanczos sigma squared", np.sinc(x) ** 2),
                  ("raised cosine (Hann) over the band", .5 * (1 + np.cos(np.pi * np.minimum(x, 1)))), ("Fejer / Cesaro, 1 - f/B", 1 - x), ("Jackson-de la Vallee Poussin (cubic)", jack),
                  ("trapezoid, flat to 10 kHz", vp(10000.)), ("trapezoid, flat to 15 kHz", vp(15000.)), ("trapezoid, flat to 18 kHz", vp(18000.)), ("trapezoid, flat to 20 kHz", vp(20000.))):
        o, r, sl, mn = kern(H)
        g = [20 * np.log10(max(np.interp(v, f, H), 1e-9)) for v in (10000, 15000, 20000)]
        P(f"  {nm:38s} {o:6.2f} % | {g[0]:6.2f} {g[1]:6.2f} {g[2]:6.2f} dB | {r[0]:7.2f} {r[1]:8.2f} ms | t^-{sl:.2f} | {mn:+.4f}")
    open(__file__.replace(".py", ".out"), "w").write("\n".join(OUT) + "\n")


if __name__ == "__main__":
    main()
