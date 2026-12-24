# SPDX-License-Identifier: MIT
"""How deep is a kernel built in double once the sine's argument is reduced exactly?  (computed here;
checks topic 15's the-salvaged-ladder.md s.7 and closes the inference of design-numerics.md s.2.)
The spectrum of the tap error against an 80-bit reference, re the passband gain, largest value over all frequencies.
Kernels (x16, fs = 705.6k): Kaiser with a rational cutoff p/q of fs/2 so that k*p mod 2q is exact in integers; HFT248D the
same way.  Windows in double three ways:
  I0(b sqrt(1-t^2))/I0(b);  the same from an 80-bit argument rounded once (isolates the argument);
  exp(-b t^2/(1+q)) I0e(b q)/I0e(b), q = sqrt(1-t^2): the exponent is formed without cancellation (own remedy).
Usage: python3 kernel_floor.py"""
import numpy as np
from scipy.special import i0, i0e
L = np.longdouble
PI = L("3.14159265358979323846264338327950288")
HFT = [1, -1.985844164102, 1.791176438506, -1.282075284005, 0.667777530266, -0.240160796576,
       0.056656381764, -0.008134974479, 0.000624544650, -0.000019808998, 0.000000132974]


def i0l(x):
    t = (x / 2) ** 2; s = np.ones_like(x); a = np.ones_like(x)
    for m in range(1, 170):
        a = a * t / (L(m) * m); s = s + a
    return s


def spec(half, g):
    """half = error of taps 0..M (symmetric): largest and median |spectrum| re gain g, dB"""
    M = len(half) - 1
    nf = max(1 << 16, 1 << int(np.ceil(np.log2(8 * M))))
    x = np.zeros(nf); x[:M + 1] = half; x[-M:] = half[:0:-1]
    a = np.abs(np.fft.rfft(x).real) / g
    return 20 * np.log10(a.max()), 20 * np.log10(np.median(a))


def run(tag, M, p, q, beta):
    k = np.arange(M + 1)
    red = (k.astype(object) * p) % (2 * q)                    # exact: argument of sin is pi * red / q
    rl = np.array([int(v) for v in red], dtype=L) / L(q); rd = np.array([int(v) / q for v in red])
    rl = np.where(rl > 1, rl - 2, rl); rd = np.where(rd > 1, rd - 2, rd)
    rl = np.where(np.abs(rl) > L(0.5), np.sign(rl) * (1 - np.abs(rl)), rl)
    rd = np.where(np.abs(rd) > 0.5, np.sign(rd) * (1 - np.abs(rd)), rd)
    f = p / q
    sl = np.empty(M + 1, L); sl[0] = L(p) / L(q); sl[1:] = np.sin(PI * rl[1:]) / (PI * k[1:].astype(L))
    sx = np.empty(M + 1); sx[0] = f; sx[1:] = np.sin(np.pi * rd[1:]) / (np.pi * k[1:])
    sn = np.empty(M + 1); sn[0] = f; sn[1:] = np.sin(np.pi * f * k[1:]) / (np.pi * k[1:])
    if beta:
        tl = k.astype(L) / M; ql = np.sqrt((1 - tl) * (1 + tl)); al = L(beta) * ql
        wl = i0l(al) / i0l(np.array([L(beta)]))
        t = k / M; qd = np.sqrt((1 - t) * (1 + t))
        w = {"I0 of a double argument": i0(beta * qd) / i0(beta),
             "I0 of the exact argument": (i0l(al) / i0l(np.array([L(beta)]))).astype(float),
             "scipy i0, argument exact to 80 bits then rounded": i0(al.astype(float)) / i0(beta),
             "exp(-b t^2/(1+q)) I0e": np.exp(-beta * t * t / (1 + qd)) * i0e(beta * qd) / i0e(beta)}
    else:
        n = 2 * (M + 0)
        wl = sum(L(c) * np.cos(2 * PI * j * (k + M).astype(L) / n) for j, c in enumerate(HFT)); wl0 = wl[0]
        w = {"cosine sum in double": sum(c * np.cos(j * (2 * np.pi * (k + M) / n)) for j, c in enumerate(HFT))}
        wl = wl / wl0; w = {a: v / float(wl0) for a, v in w.items()}
    ref = sl * wl
    g = float(ref[0] + 2 * ref[1:].sum())
    print(f"## {tag}: {2*M+1} taps, cutoff {f*352800:.1f} Hz, beta {beta}")
    first = next(iter(w.values()))
    rows = [("all double, ordinary argument", sn * first), ("sine argument exact, rest double: " + next(iter(w)), sx * first)]
    rows += [("sine argument exact, window: " + a, sx * v) for a, v in list(w.items())[1:]]
    rows += [("only the window in double: " + a, (sl * v.astype(L))) for a, v in w.items()]
    rows += [("only the sine in double, argument exact", sx.astype(L) * wl), ("80 bits, rounded once", ref.astype(float))]
    for name, h in rows:
        a, b = spec((h.astype(L) - ref).astype(float), g)
        print(f"   {name:86s} largest {a:7.1f} dB, median {b:7.1f}", flush=True)


run("C1", 6103, 43067, 705600, 28.0316)
run("Nyquist-centred", 2048, 1, 16, 36.03125)
run("Nyquist-centred", 32768, 1, 16, 36.65)
run("Nyquist-centred", 524288, 1, 16, 36.65)
run("Nyquist-centred", 524288, 1, 16, 21.257)
run("Nyquist-centred, HFT248D window", 524288, 1, 16, 0)
