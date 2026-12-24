# SPDX-License-Identifier: MIT
"""Large-N law of a window used as a sinc window (topic 02, computed here).

For h[n] = h_ideal[n] * w[n] with the window normalised to 1 at its centre, the response a distance
b bins (bin = fs/N) from the cutoff is, for N large and the cutoff far from 0 and Nyquist,
    H(fc + b) = T(b),  1 - H(fc - b) = T(b),   T(b) = (1/N) * integral_b^inf W(nu) d nu
(W = DTFT of w in bin units).  So the design error at distance b from the cutoff on either side is
E(b) = |T(b)|, and the transition (passband edge to stopband edge, both at error delta) is
D = N*df/fs = 2*b(delta), b(delta) = smallest b such that |T(b')| <= delta for all b' >= b.
That D(A) does not depend on N (the large-N limit).  This script computes T(b) for each window by a
zero-padded FFT and the cumulative integral, and prints D at A = 60..260 dB.  Parametric windows are
scanned over their parameter and the best (smallest D) is reported for each A.

Usage: python3 winlaw.py [M] [P]   (M window length, P zero-pad factor; defaults 1024, 512)
"""
import sys
import numpy as np
from scipy.signal import windows as sw

M = int(sys.argv[1]) if len(sys.argv) > 1 else 1024
P = int(sys.argv[2]) if len(sys.argv) > 2 else 512
AS = [60, 80, 100, 120, 140, 160, 180, 200, 220, 240, 260]


def cosum(c, M):
    """Periodic-symmetric cosine sum about the centre, length M+1 points so it is symmetric and odd-length."""
    n = np.arange(M + 1)  # 0..M, symmetric about M/2 (the textbook alternating-sign form)
    w = np.zeros(M + 1)
    for k, ck in enumerate(c):
        w += ck * np.cos(2 * np.pi * k * n / M) * 1.0
    return w


def gegen(n, mu, x):
    """Gegenbauer C_n^mu(x) by the three-term recurrence (mu=0 -> Chebyshev T_n scaled as 2/n*... use T)."""
    if mu == 0:
        x = np.asarray(x, float)
        ax = np.abs(x)
        out = np.where(ax <= 1, np.cos(n * np.arccos(np.clip(x, -1, 1))),
                       np.cosh(n * np.arccosh(np.maximum(ax, 1))) * np.sign(x) ** n)
        return out
    c0 = np.ones_like(x)
    c1 = 2 * mu * x
    for k in range(2, n + 1):
        c0, c1 = c1, (2 * x * (k + mu - 1) * c1 - (k + 2 * mu - 2) * c0) / k
    return c1


def ultra(N, mu, at):
    """Ultraspherical window (Bergen & Antoniou 2004): the window's DFT samples are C_{N-1}^mu(x0 cos(pi k/N)),
    the Dolph-Chebyshev construction (scipy chebwin) with T_n replaced by the Gegenbauer C_n^mu; mu=0 is
    Dolph-Chebyshev.  x0 is set so the main lobe over the largest sidelobe is 10^(at/20) (found numerically)."""
    from scipy.optimize import brentq
    n = N - 1
    xs = np.cos(np.linspace(0, np.pi, 40001))
    side = np.max(np.abs(gegen(n, mu, xs)))
    f = lambda x0: np.log(abs(gegen(n, mu, np.array([x0]))[0]) / side) - at / 20 * np.log(10)
    hi = np.cosh((at / 20 * np.log(10) + 8) / n * 2)
    x0 = brentq(f, 1.0 + 1e-15, hi)
    k = np.arange(N)
    p = gegen(n, mu, x0 * np.cos(np.pi * k / N))
    if N % 2:
        w = np.real(np.fft.fft(p))
        h = (N + 1) // 2
        w = w[:h]
        w = np.concatenate((w[h - 1:0:-1], w))
    else:
        p = p * np.exp(1j * np.pi / N * np.arange(N))
        w = np.real(np.fft.fft(p))
        h = N // 2 + 1
        w = np.concatenate((w[h - 1:0:-1], w[1:h]))
    return w / np.max(np.abs(w))


def acg(N, st):
    """Approximate confined Gaussian window (Starosielec & Haegele 2014)."""
    n = np.arange(N)
    L = N
    G = lambda x: np.exp(-(((x - (N - 1) / 2) / (2 * L * st)) ** 2))
    return G(n) - G(-0.5) * (G(n + L) + G(n - L)) / (G(-0.5 + L) + G(-0.5 - L))


def tail(w):
    """Return b grid (bins, >=0) and T(b) = (1/N) int_b^inf W."""
    w = np.asarray(w, float)
    w = w / w[len(w) // 2]
    N = len(w)
    L = N * P
    L = 1 << int(np.ceil(np.log2(L)))
    # centre the window at index 0 (zero-phase) so W is real
    buf = np.zeros(L)
    c = N // 2
    buf[: N - c] = w[c:]
    buf[L - c:] = w[:c]
    W = np.fft.rfft(buf).real  # W(nu) at nu = k/L cycles/sample; in bins b = k*N/L
    db = N / L
    # T(b) = (1/N) int_b^{N/2} W db  (integral in bin units); trapezoid from the top
    seg = 0.5 * (W[1:] + W[:-1]) * db
    cum = np.concatenate([np.cumsum(seg[::-1])[::-1], [0.0]]) / N
    b = np.arange(len(W)) * db
    return b, cum


def Dof(b, T, A):
    d = 10 ** (-A / 20)
    bad = np.nonzero(np.abs(T) > d)[0]
    if len(bad) == 0:
        return 0.0
    i = bad[-1]
    if i + 1 >= len(b) or b[i] > 0.45 * b[-1]:
        return np.inf
    return 2 * b[i + 1]


def table(name, w):
    b, T = tail(w)
    return [Dof(b, T, A) for A in AS]


def best(name, gen, params):
    rows = [table(name, gen(p)) for p in params]
    rows = np.array(rows)
    out = []
    for j in range(len(AS)):
        k = np.argmin(rows[:, j])
        out.append((rows[k, j], params[k]))
    return out


def fmt(v):
    return " inf " if not np.isfinite(v) else f"{v:6.2f}"


fixed = {
    "rectangular": np.ones(M + 1),
    "bartlett": sw.bartlett(M + 1),
    "hann": cosum([0.5, -0.5], M),
    "hamming": cosum([0.54, -0.46], M),
    "blackman": cosum([0.42, -0.5, 0.08], M),
    "exact-blackman": cosum([7938 / 18608, -9240 / 18608, 1430 / 18608], M),
    "BH92 (4-term min)": cosum([0.35875, -0.48829, 0.14128, -0.01168], M),
    "Nuttall4b": cosum([0.355768, -0.487396, 0.144232, -0.012604], M),
    "Nuttall4c/Blackman-Nuttall": cosum([0.3635819, -0.4891775, 0.1365995, -0.0106411], M),
    "BH7 (Albrecht-attrib.)": cosum([0.27105140069342, -0.43329793923448, 0.21812299954311,
                                     -0.06592544638803, 0.01081174209837, -0.00077658482522,
                                     0.00001388721735], M),
    "NI flat-top": cosum([0.2810639, -0.5208972, 0.1980399], M),
    "HFT90D": cosum([1, -1.942604, 1.340318, -0.440811, 0.043097], M),
    "HFT116D": cosum([1, -1.9575375, 1.4780705, -0.6367431, 0.1228389, -0.0066288], M),
    "HFT144D": cosum([1, -1.96760033, 1.57983607, -0.81123644, 0.22583558, -0.02773848, 0.00090360], M),
    "HFT169D": cosum([1, -1.97441842, 1.65409888, -0.95788186, 0.33673420, -0.06364621, 0.00521942,
                      -0.00010599], M),
    "HFT196D": cosum([1, -1.979280420, 1.710288951, -1.081629853, 0.448734314, -0.112376628, 0.015122992,
                      -0.000871252, 0.000011896], M),
    "HFT223D": cosum([1, -1.98298997309, 1.75556083063, -1.19037717712, 0.56155440797, -0.17296769663,
                      0.03233247087, -0.00324954578, 0.00013801040, -0.00000132725], M),
    "HFT248D": cosum([1, -1.985844164102, 1.791176438506, -1.282075284005, 0.667777530266, -0.240160796576,
                      0.056656381764, -0.008134974479, 0.000624544650, -0.000019808998, 0.000000132974], M),
    "Nuttall3": cosum([0.375, -0.5, 0.125], M),
    "Nuttall3a": cosum([0.40897, -0.5, 0.09103], M),
    "Nuttall3b": cosum([0.4243801, -0.4973406, 0.0782793], M),
    "Nuttall4": cosum([0.3125, -0.46875, 0.1875, -0.03125], M),
    "Nuttall4a": cosum([0.338946, -0.481973, 0.161054, -0.018027], M),
    "KBD alpha=4 (MDCT window)": sw.kaiser_bessel_derived(M + 2, np.pi * 4)[:M + 1] if (M % 2 == 0) else None,
    "lanczos (sinc main lobe)": np.sinc(np.linspace(-1, 1, M + 1)),
    "parzen": sw.parzen(M + 1),
    "bohman": sw.bohman(M + 1),
}

if __name__ == "__main__":
    print(f"# M={M} P={P}; D = N*df/fs from error delta to error delta, large-N limit")
    print("# window".ljust(34) + "".join(f"{A:>7d}" for A in AS))
    for name, w in fixed.items():
        if w is None:
            continue
        print(name.ljust(34) + " " + " ".join(fmt(v) for v in table(name, w)))
    sys.stdout.flush()
    par = {
        "kaiser beta": (lambda p: sw.kaiser(M + 1, p), np.arange(2.0, 32.01, 0.05)),
        "dpss NW": (lambda p: sw.dpss(M + 1, p, sym=True), np.arange(0.5, 10.51, 0.02)),
        "dolph-chebyshev at(dB)": (lambda p: sw.chebwin(M + 1, p), np.arange(60, 330, 2.0)),
        "gaussian sigma/M": (lambda p: sw.gaussian(M + 1, p * M), np.arange(0.06, 0.30, 0.0025)),
        "tukey r": (lambda p: sw.tukey(M + 1, p), np.arange(0.02, 1.001, 0.02)),
        "exponential(Poisson) tau/M": (lambda p: sw.exponential(M + 1, tau=p * M), np.arange(0.005, 0.2, 0.0025)),
        "ultraspherical mu=0.5 at(dB)": (lambda p: ultra(M + 1, 0.5, p), np.arange(60, 330, 2.0)),
        "ultraspherical mu=1 at(dB)": (lambda p: ultra(M + 1, 1.0, p), np.arange(60, 330, 2.0)),
        "ultraspherical mu=-0.5 at(dB)": (lambda p: ultra(M + 1, -0.5, p), np.arange(60, 330, 2.0)),
        "ultraspherical mu=0 (=Dolph) at(dB)": (lambda p: ultra(M + 1, 0.0, p), np.arange(60, 330, 2.0)),
        "approx confined gaussian sigma_t/M": (lambda p: acg(M + 1, p), np.arange(0.06, 0.30, 0.0025)),
    }
    for name, (gen, params) in par.items():
        res = best(name, gen, params)
        print(name.ljust(34) + " " + " ".join(fmt(v) for v, _ in res))
        print(("   best param").ljust(34) + " " + " ".join(f"{p:6.3g}" for _, p in res))
        sys.stdout.flush()
