# SPDX-License-Identifier: MIT
"""Craven 2004 (JAES 52(3):216-242): his filters rebuilt from the formulas in the text, checked against his tables, then used in our chains.
Wilkinson type: cos^2n(pi f/2) (f = 1 at the filter's Nyquist) times a corrector that is maximally flat at dc; in c = cos^2, x = 1 - c the corrector
is the series of c^-n cut after x^m.  Minimum-phase type: corrector for c^-2n, factorised, zeros outside the circle dropped.
Between taps the response is the sinc-interpolated one (zero above Nyquist), as in the paper.
Run: python3 craven2004.py
"""
import numpy as np
from math import comb
from echo_levels import probe
OUT = []
def P(s=""):
    print(s, flush=True); OUT.append(s)
db = lambda v: 20 * np.log10(np.abs(v) + 1e-300)
FS = 6144000; N = 1 << 20; f = np.fft.rfftfreq(N, 1 / FS); t = (np.arange(N) - N // 2) / FS * 1e6     # 6.144 MHz grid, microseconds


def binom(n2): return np.array([comb(n2, k) for k in range(n2 + 1)], float) / 2 ** n2
def corr(n, m):                                       # series of c^-n, order m, as a linear-phase z polynomial (2m+1 taps)
    x = np.array([-1, 2, -1]) / 4.0; s = np.zeros(2 * m + 1); p = np.array([1.0])
    for k in range(m + 1):
        o = m - (p.size - 1) // 2; s[o:o + p.size] += comb(n + k - 1, k) * p; p = np.convolve(p, x)
    return s
def minph(c):
    r = np.roots(c); r = r[np.abs(r) < 1]; g = np.real(np.poly(r)); return g / g.sum()
def asym(n2, order, D):                               # maximally flat approximation to a pure delay D: (1-u)^D (1-u/2)^-n2, u = 1 - z^-1
    a = np.array([(-1) ** k * comb(D, k) for k in range(order + 1)], float); b = np.array([comb(n2 + k - 1, k) / 2 ** k for k in range(order + 1)])
    s = np.convolve(a, b)[:order + 1]; g = np.zeros(order + 1); p = np.array([1.0])
    for k in range(order + 1): g[:p.size] += s[k] * p; p = np.convolve(p, [1, -1])
    return g
CF = {"A 192k sym": (192000, np.convolve(binom(10), corr(5, 3))), "B 96k sym": (96000, np.convolve(binom(6), corr(3, 6))), "C 192k asym": (192000, np.convolve(binom(10), asym(10, 6, 5))),
      "D 192k minph": (192000, np.convolve(binom(10), minph(corr(10, 4)))), "E 192k minph": (192000, np.convolve(binom(14), minph(corr(14, 5)))), "F 96k minph": (96000, np.convolve(binom(14), minph(corr(14, 16))))}


def H(h, fs):                                         # complex response, zero above fs/2
    n = np.arange(h.size); idx = f <= fs / 2; out = np.zeros(f.size, complex); q = f[idx]; acc = np.zeros(q.size, complex)
    for k in n: acc += h[k] * np.exp(-2j * np.pi * q * k / fs)
    out[idx] = acc; return out
def ht(X): return np.roll(np.fft.irfft(X, N), N // 2)
def ext(h, lv):
    a = np.abs(h); i = np.nonzero(a > a.max() * 10 ** (-lv / 20))[0]; p = a.argmax(); return (p - i[0]) / FS * 1e6, (i[-1] - p) / FS * 1e6
def pre(h):                                           # largest local extremum before the main peak that is separated from it by a sign change
    p = np.abs(h).argmax(); z = p
    while h[z] * h[p] > 0: z -= 1
    return db(np.abs(h[:z]).max() / np.abs(h[p]))
def spline(n, a, b):
    x = np.clip((f - a) / (b - a), 0, 1); S = sum(comb(n - 1 + k, k) * x ** k for k in range(n)); return S * (1 - x) ** n
def kais(a, b): return probe(f, a, b)                 # smooth 160 dB transition, exactly zero from b


def main():
    P("# craven2004.py output (computed here from the paper's formulas; the paper's own figures are in its Tables 1, 5 and text)")
    P("\n## 1. Table 5 rebuilt: gain at 20 kHz, -3 dB, gain at 0.8 / 0.9 Nyquist, delay at 20 kHz re dc, largest pre-swing, total width at -80 dB")
    for nm, (fs, h) in CF.items():
        X = H(h, fs); g = db(X); ph = np.unwrap(np.angle(X[f <= 30000])); gd = -np.gradient(ph, f[1]) / 2 / np.pi * 1e6
        y = ht(X * np.exp(2j * np.pi * f * 0)); e = ext(y, 80); q = lambda v: np.interp(v, f, g)
        P(f"  {nm:13s} {h.size:2d} taps {q(20000):7.3f} dB | {f[np.argmax(g < -3.0103)]/1e3:5.1f} kHz | {q(.4*fs):7.1f} / {q(.45*fs):7.1f} | {np.interp(20000, f[:gd.size], gd) - gd[2]:7.3f} us | pre {pre(y):6.1f} dB | {sum(e):6.1f} us (before {e[0]:.0f}, after {e[1]:.0f})")
        if nm[0] in "AC": P("      x 65536: " + " ".join(f"{v*65536:.0f}" for v in h))
        if nm[0] in "DF": P("      " + " ".join(f"{v:.8f}" for v in h[:8]) + " ...")
    P("\n## 2. Table 1 in closed form: minimum-phase brickwall, A dB above fc: delay(f) = (A ln10/20) / (pi^2 fc) / (1 - (f/fc)^2)")
    for A in (90, 120):
        for fc in (22050, 24000, 48000, 96000):
            d0 = A * np.log(10) / 20 / np.pi ** 2 / fc * 1e6; P(f"  A = {A:3d} dB, fc = {fc/1e3:5.2f} kHz: {d0:6.1f} us at dc, {d0/(1-(20000/fc)**2):6.1f} at 20 kHz, variation {d0/(1-(20000/fc)**2)-d0:7.3f} us")
    P(f"  Gaussian -0.5 dB at 20 kHz reaches -90 dB at {20*np.sqrt(90/.5):.0f} kHz")
    P("\n## 3. Spline filters, 20-44 kHz: total width at -30 / -80 / -100 dB, us; level at 781 us")
    for n in (1, 2, 3, 6):
        y = ht(spline(n, 20000, 44000)); a = np.abs(y) / np.abs(y).max(); i = N // 2 + int(781e-6 * FS)
        k = np.arange(-75, 76); ta = ((np.abs(k) / 96000 * FS).round()).astype(int); hh = y[N // 2 + ta]; hh = hh / hh.sum()
        T = np.abs(np.exp(-2j * np.pi * np.outer(np.r_[np.arange(0, 20001, 50), np.arange(44000, 48001, 50)] / 96000, k)) @ hh)
        P(f"  n = {n}: " + " / ".join(f"{sum(ext(y, v)):7.1f}" for v in (30, 80, 100)) + f" ; {db(a[i:].max()):7.1f} dB; cut to 151 taps at 96k: worst passband error {db(np.abs(T[:401] - 1).max()):6.1f} dB, stopband from 44k {db(T[401:].max()):6.1f} dB")
    P("\n## 4. Cascades at 192k: total width at -80 dB, us")
    XA, XD = H(CF["A 192k sym"][1], 192000), H(CF["D 192k minph"][1], 192000)
    for nm, X in (("A", XA), ("A x2", XA ** 2), ("A x4", XA ** 4), ("D", XD), ("D x2", XD ** 2), ("A x D", XA * XD)): P(f"  {nm:6s} {sum(ext(ht(X), 80)):6.1f}")
    sh = lambda a, b: kais(a, b)
    def table(title, others, aps, fr):
        P(title)
        for on, O in others:
            for an, A in aps:
                y = ht(O * A); e = [ext(y, v) for v in (60, 80, 100)]
                P(f"  {on:26s} {an:30s} gain " + " ".join(f"{np.interp(v, f, db(A)):6.2f}" for v in fr) + " dB | before/after > -60, -80, -100 dB: " + "  ".join(f"{a/1e3:.3f}/{b/1e3:.3f}" for a, b in e) + " ms")
    one = np.ones(f.size, complex)
    F96, B96 = H(CF["F 96k minph"][1], 96000), H(CF["B 96k sym"][1], 96000)
    table("\n## 5. 96k chain (all other filters linear phase, aliases not modelled); gain at 15 / 20 / 30 kHz",
          (("ADC + DAC half-band 44-52", kais(44000, 52000) ** 2), ("ADC sharp 44-48, DAC h-band", kais(44000, 48000) * kais(44000, 52000))),
          (("none", one), ("F, minimum phase, 31 taps", F96), ("B, symmetric, 19 taps", B96), ("spline n = 3, 20-44k", spline(3, 20000, 44000)), ("our 20-40k linear", kais(20000, 40000))), (15000, 20000, 30000))
    s = 44100 / 96000
    F44, B44 = H(CF["F 96k minph"][1], 44100), H(CF["B 96k sym"][1], 44100)
    table("\n## 6. 44.1k: the same rule needs zero from the start of the other filters' transition, 20 kHz; gain at 10 / 15 / 18 / 20 kHz",
          (("ADC + DAC half-band 20-24.1", kais(20000, 24100) ** 2), ("ADC 20-22.05, DAC h-band", kais(20000, 22050) * kais(20000, 24100)), ("ADC 21.5-22.05, DAC h-band", kais(21500, 22050) * kais(20000, 24100))),
          (("none", one), ("F at 44.1k rate", F44), ("B at 44.1k rate", B44), ("linear 15-20k", kais(15000, 20000)), ("linear 18-20k", kais(18000, 20000)), ("R4-like 18.4-22.05k", kais(18400, 22050)), ("R3-like 20-22.05k", kais(20000, 22050))), (10000, 15000, 18000, 20000))
    open(__file__.replace(".py", ".out"), "w").write("\n".join(OUT) + "\n")


if __name__ == "__main__":
    main()
