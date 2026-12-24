# SPDX-License-Identifier: MIT
"""Length and depth of every stage. The one kernel is  sinc(t) * sinh(beta*sqrt(1-x^2))/sinh(beta),  x = t/(T/2).
Run:  python3 parameters.py sharp;  python3 parameters.py short   (seconds each; needs numpy)
"""
import sys
import numpy as np

PART = sys.argv[1]
NODE, WEIGHT = np.polynomial.legendre.leggauss(400)     # exact to rounding for kernels up to 40 samples long


def win(x, beta):
    r = np.sqrt(np.maximum(1 - x * x, 0))
    return np.exp(beta * (r - 1)) * -np.expm1(-2 * beta * r) / -np.expm1(-2 * beta)


def dB(v):
    return 20 * np.log10(np.maximum(np.abs(v), 1e-20))


def half(T, beta):
    """In-between taps of the x2 stage, right half, scaled to exact DC."""
    k = np.arange(T // 2) + 0.5
    h = np.where(np.arange(T // 2) % 2 == 0, 1.0, -1.0) / (np.pi * k) * win(k / (T / 2), beta)
    return k, h / (2 * h.sum())


def C(k, h, f):
    return np.array([2 * np.dot(h, np.cos(2 * np.pi * (k * fi % 1.0))) for f_ in [f] for fi in f_])


def sharp(name, T, beta, fs):
    k, h = half(T, beta)
    d = beta * 2 / np.pi / T                              # full transition width, cycles per source sample
    f = 0.5 - np.linspace(0, 1.3 * d, 500)
    G = (1 + C(k, h, f)) / 2                              # passband below fs/2
    I = (1 - C(k, h, f)) / 2                              # its image, mirrored to 1-f
    p01, p3 = (f[np.argmax(dB(G) > -a)] * fs / 1e3 for a in (0.1, 3.0103))
    d100 = (1 - f[np.argmax(dB(I) < -100)]) * fs / 1e3
    fa = np.linspace(0, 20000 / fs, 150)
    img = dB((1 - C(k, h, fa)) / 2).max()
    edge = dB((1 - C(k, h, 0.5 - np.linspace(d / 2, min(3 * d, 0.5), 200))) / 2).max()
    kk = np.arange(1, T // 2 * 64) / 64                   # envelope of the ringing: sinc envelope times window
    env = dB(win(kk / (T / 2), beta) / (np.pi * kk))
    ln = [2 * kk[env > -a].max() / fs * 1e3 for a in (60, 100, 140)]
    print(f"{name:16s} T={T:7d} beta={beta:5.1f} | -0.1 dB {p01:8.4f}  -3 dB {p3:8.4f}  -100 dB from {d100:8.4f} kHz"
          f" | beyond transition {edge:7.1f}  images of 0-20k {img:7.1f} dB | above -60/-100/-140: "
          + " / ".join(f"{v:.1f}" for v in ln) + " ms")


def spectrum(T, beta, pas):
    """Worst image of |f| <= pas (cycles per stage input sample) for the continuous kernel, and passband error."""
    t = (NODE + 1) / 2 * (T / 2)
    g = np.sinc(t) * win(t / (T / 2), beta) * WEIGHT * (T / 2) / 2 * 2
    F = lambda f: np.array([np.dot(g, np.cos(2 * np.pi * fi * t)) for fi in f])
    p = np.linspace(0, pas, 60)
    img = max(np.abs(F(m + s * p)).max() for m in (1, 2, 3) for s in (-1, 1))
    return dB(img), dB(np.abs(F(p) - 1).max())


if PART == "sharp":
    print("Sharp x2 stage")
    for b in (21.3, 22.5, 24):
        sharp("normal", 16384, b, 44100)
    for T in (8192, 12288):
        for b in (15.5, 17.0):
            sharp("fast", T, b, 44100)
    sharp("M, 16x", 65536, 22.5, 44100)
    sharp("M, 8x of 88.2k", 131072, 22.5, 88200)
    for T in (128, 144, 160, 192, 256):
        for b in (17.0, 20.0, 22.5):
            sharp("asrc", T, b, 44100)

if PART == "short":
    print("Short stages: content up to 0.27 of the 2x stream's rate, 0.135 of the 4x, 0.0675 of the 8x")
    for pas, Ts in ((0.27, (20, 24, 28, 32, 36, 40)), (0.135, (12, 16, 20, 24, 28)), (0.0675, (12, 16, 20, 24))):
        for T in Ts:
            best = min((spectrum(T, b, pas)[0], b) for b in np.arange(0.80, 1.06, 0.02) * np.pi / 2 * T * (1 - 2 * pas))
            a, b = best
            rule = np.pi / 2 * T * (1 - 2 * pas)
            s = spectrum(T, rule, pas)
            print(f"pass {pas:6.4f}  T={T:3d}: rule beta=pi/2*T*(1-2*pass)={rule:5.2f} -> images {s[0]:7.1f}, passband {s[1]:7.1f} dB;"
                  f"  best beta {b:5.2f} -> {a:7.1f} dB")

    print("\nPolynomial pieces for the asynchronous kernel (T=36 on the 2x stream): worst error of a tap, and summed over taps")
    T, pas = 36, 0.271
    beta = np.pi / 2 * T * (1 - 2 * pas)
    ker = lambda t: np.sinc(t) * win(t / (T / 2), beta) * (np.abs(t) < T / 2)
    for P, deg in ((32, 5), (64, 4), (64, 5), (128, 3), (128, 4), (256, 3), (256, 4)):
        node = np.cos(np.pi * (np.arange(deg + 1) + 0.5) / (deg + 1))
        V = np.linalg.inv(np.vander(node, increasing=True))
        u = np.linspace(-1, 1, 41)
        tot = worst = 0
        for p in range(0, P, max(1, P // 16)):
            mu = lambda v: (p + (v + 1) / 2) / P
            j = np.arange(-T // 2 + 1, T // 2 + 1)[:, None]
            c = ker(mu(node)[None, :] - j) @ V.T
            e = np.abs(c @ np.vander(u, deg + 1, increasing=True).T - ker(mu(u)[None, :] - j))
            tot, worst = max(tot, e.sum(0).max()), max(worst, e.max())
        print(f"  {P:4d} pieces, degree {deg}: tap {dB(worst):7.1f} dB, sum {dB(tot):7.1f} dB, table {P*(deg+1)*T*8/1024:6.0f} kB")
