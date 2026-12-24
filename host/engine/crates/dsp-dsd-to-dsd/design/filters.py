# SPDX-License-Identifier: MIT
"""The noise filters: what was tried and what was chosen, against four models of a recording's noise. About 10 s. Needs numpy and scipy."""
import numpy as np
from scipy import signal

DSD64 = 2_822_400
db = lambda x: 20 * np.log10(np.maximum(np.abs(x), 1e-20))

def response(h, f, rate=DSD64):
    """Complex response of an impulse response at the frequencies f."""
    return signal.freqz(h, worN=2 * np.pi * np.asarray(f, float) / rate)[1]

def noise_model(order, corner, rate=DSD64, band=20e3, f=None):
    """Power density of a one-bit stream at rest: the noise transfer function squared, scaled to the stream's power of 1."""
    grid = np.concatenate([np.linspace(1, 2e5, 20001), np.linspace(2.0001e5, rate / 2, 20000)]) if f is None else f
    z = np.exp(2j * np.pi * grid / rate)
    poles = signal.butter(order, corner / (rate / 2), "high", output="zpk")[1]
    zeros = np.exp(2j * np.pi * np.polynomial.legendre.leggauss(order)[0] * band / rate)
    n = np.abs(np.prod([z - a for a in zeros], 0) / np.prod([z - a for a in poles], 0)) ** 2
    return grid, n / np.trapezoid(n, grid)

SOURCES = {"5th order, 100 kHz": (5, 100e3), "5th order, 112 kHz": (5, 112e3), "7th order, 60 kHz": (7, 60e3), "7th order, 81 kHz": (7, 81e3)}

f = noise_model(5, 100e3)[0]
S = {k: noise_model(*v)[1] for k, v in SOURCES.items()}

def figures(h):
    H = response(h, f); a = np.abs(H); at = lambda q: float(db(np.interp(q, f, a)))
    step = np.cumsum(h)
    left = [10 * np.log10(np.trapezoid(s * a**2, f)) for s in S.values()]
    return at, f[np.argmax(a < 10**(-3.0103 / 20))], (step.max() - 1) * 100, left

def row(name, h):
    at, corner, over, left = figures(h)
    print(f"{name:34s} {len(h):6d} {at(2e4):8.3f} {at(3e4):8.2f} {at(5e4):8.2f} {at(1e5):8.1f} {at(2e5):8.1f} {corner/1e3:7.1f} {over:6.2f}   " + " ".join(f"{x:7.1f}" for x in left))

def head(title):
    print(f"\n{title}\n{'':34s} length   20 kHz   30 kHz   50 kHz  100 kHz  200 kHz  -3 dB k  over %   noise left, dB of the stream's own power, sources: " + "; ".join(S))

def impulse(sos, n=9000): return signal.sosfilt(sos, np.r_[1.0, np.zeros(n - 1)])
def inverse_chebyshev(order, depth, corner):
    lo, hi = corner, 1.3e6
    for _ in range(60):
        mid = (lo + hi) / 2
        a = abs(signal.sosfreqz(signal.cheby2(order, depth, mid, fs=DSD64, output="sos"), worN=[2 * np.pi * corner / DSD64])[1][0])
        lo, hi = (mid, hi) if a < 10**(-3.0103 / 20) else (lo, mid)
    return signal.cheby2(order, depth, mid, fs=DSD64, output="sos")
def kaiser_sinc(n, cutoff, beta):
    k = np.arange(n) - (n - 1) / 2; h = np.sinc(2 * cutoff / DSD64 * k) * np.kaiser(n, beta); return h / h.sum()
def corner_at_50k(n, beta):
    lo, hi = 1e3, 9e4
    for _ in range(50):
        mid = (lo + hi) / 2
        lo, hi = (mid, hi) if abs(response(kaiser_sinc(n, mid, beta), [5e4])[0]) < 10**(-3.0103 / 20) else (lo, mid)
    return mid

head("RECURSIVE, all that were tried")
for o in (4, 5, 6, 7): row(f"Butterworth {o}, 50 kHz" + ("  <- early-50k" if o == 5 else ""), impulse(signal.butter(o, 5e4, fs=DSD64, output="sos")))
for o in (5, 7, 10, 12): row(f"Butterworth {o}, 25 kHz" + ("  <- early-25k-deep" if o == 12 else ""), impulse(signal.butter(o, 25e3, fs=DSD64, output="sos")))
for o, a in ((5, 80), (6, 100), (7, 100), (7, 120), (8, 120)): row(f"inverse Chebyshev {o}, {a} dB, 25 kHz" + (" <- early-25k" if (o, a) == (7, 100) else ""), impulse(inverse_chebyshev(o, a, 25e3)))
for o in (9, 12, 16): row(f"Butterworth {o}, 30 kHz" + ("  <- early-30k-deep" if o == 16 else ""), impulse(signal.butter(o, 3e4, fs=DSD64, output="sos")))
for o, a in ((8, 100), (9, 120), (10, 120)): row(f"inverse Chebyshev {o}, {a} dB, 30 kHz" + (" <- early-30k" if o == 9 else ""), impulse(inverse_chebyshev(o, a, 30e3)))

head("WEIGHTED FIR, all that were tried")
for n, b in ((35, 4), (41, 6), (47, 8.5), (55, 12)): row(f"Kaiser window alone, beta {b}", np.kaiser(n, b) / np.kaiser(n, b).sum())
w = np.kaiser(51, 10.25)[1:-1]; row("Kaiser window alone, 10.25 <- average", w / w.sum())
for span in (40, 60, 80):
    w = np.cos(np.pi * np.arange(-span // 2, span // 2 + 1) / span) ** 4; row(f"cos^4 over {span}" + (" <- average-long" if span == 80 else ""), w / w.sum())
for depth in (60, 80, 100):
    for n in (97, 129, 161, 193):
        b = signal.kaiser_beta(depth); row(f"windowed sinc, {depth} dB" + (" <- gentle" if (depth, n) == (80, 161) else ""), kaiser_sinc(n, corner_at_50k(n, b), b))
for n in (241, 281, 321): row("windowed sinc, beta 14" + (" <- gentle-deep" if n == 321 else ""), kaiser_sinc(n, corner_at_50k(n, 14), 14))
# The least noise any symmetric FIR of this length can leave with 0 dB at DC and 20 kHz and -3 dB at 50 kHz.
worst = np.maximum.reduce(list(S.values()))
for n in (129, 161):
    k = np.arange((n + 1) // 2); q = np.linspace(0, DSD64 / 2, 6001); w = np.where(k == 0, 1, 2)
    B = np.cos(2 * np.pi * np.outer(q / DSD64, k)) * w
    R = B.T @ (B * (np.interp(q, f, worst) + 1e-15)[:, None])
    C = np.array([w * np.cos(2 * np.pi * x / DSD64 * k) for x in (0, 2e4, 5e4)]); g = np.array([1, 1, 10**(-3.0103 / 20)])
    X = np.linalg.solve(R, C.T); a = X @ np.linalg.solve(C @ X, g); row("least noise possible", np.r_[a[:0:-1], a])

head("COMB, all that were tried (span of 16 or 12, number of stages, with and without droop correction)")
for span, stages in ((12, 5), (16, 4), (16, 5), (16, 6), (20, 5)):
    h = np.ones(1)
    for _ in range(stages): h = np.convolve(h, np.ones(span) / span)
    row(f"{stages} x {span}" + (" <- comb-plain" if (span, stages) == (16, 5) else ""), h)
    d = stages / 24 * (1 - 1 / span**2); three = np.zeros(2 * span + 1); three[[0, span, -1]] = -d, 1 + 2 * d, -d
    row(f"{stages} x {span}, corrected" + (" <- comb" if (span, stages) == (16, 6) else ""), np.convolve(h, three))
