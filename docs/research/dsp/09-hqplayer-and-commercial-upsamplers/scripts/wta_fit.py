# SPDX-License-Identifier: MIT
"""Which window does the published evidence on Chord's WTA support? (computed here)
Evidence: (A) GoldenSound's measured M Scaler edge, digitised by wta_digitise.py (wta_transition.csv);
(B) Watts 2020: corner to -100 dB = 'some 12 Hz' at 1M taps, rectangle 'some 6kHz', Kaiser 'only 3Hz';
(C) Watts 2020: a Kaiser has 'around 50 times less' coefficients that are 'almost the same as sinc';
(D) Watts 2018: 'half the coefficients are identical to an ideal sinc'.
Model: windowed sinc of duration T = 1,015,808 / 705,600 s (half of it, 719.8 ms, is the latency GoldenSound measured:
719 ms); |H(f)| = running integral of the window's transform; power-smoothed by the analyser's 0.673 Hz bins.
The fit is horizontal: the frequency at which each level is crossed, because the edge falls 30 dB in 1.5 Hz (a dB error there
only measures the digitising). A first version fitted in dB with a corner limit that clipped; its ranking was the same.
Usage: python3 wta_fit.py CSVDIR"""
import sys, numpy as np
from scipy.optimize import minimize
from scipy.special import i0, erfc
d = sys.argv[1]; T = 1015808 / 705600.
c = np.loadtxt(f"{d}/wta_transition.csv", delimiter=","); F, L = c[:, 0], c[:, 1]
pl = 10 * np.log10(np.mean(10**(L[F < 22040] / 10))); fl = 10 * np.log10(np.mean(10**(L[F > 22070] / 10))); L = L - pl; fl -= pl
print("plateau %.1f dBrA, floor %.1f dB below it" % (pl, -fl))
for a in (-6, -20, -40, -60, -80, -95): print("  measured %4d dB at %.1f Hz" % (a, F[np.nonzero((L < a) & (F > 22044))[0][0]]))
print("  measured level at 22050 Hz: %.1f dB" % np.interp(22050, F, L))
M, Z = 8192, 32
x = np.linspace(-1, 1, M + 1); ax = np.abs(x)
df = np.fft.rfftfreq(M * Z, T / M)[1]
def anwin(a):                                       # analyser window as cosine sum -> power kernel on the df grid
    kb = np.arange(-9, 9 + 1e-9, df / .6729)
    s = sum(v / 2 * (np.sinc(kb - k) + np.sinc(kb + k)) for k, v in enumerate(a)); return s**2 / (s**2).sum()
BH4 = anwin([.35875, -.48829, .14128, -.01168])
BH7 = anwin([.27105140069342, -.43329793923448, .21812299954311, -.06592544638803, .01081174209837, -.00077658482522, .00001388721735])
def resp(w):
    W = np.fft.rfft(np.r_[w[M // 2:], np.zeros(M * Z - M - 1), w[:M // 2]]).real
    tot = 2 * W.sum() - W[0]; n = int(60 / df); W = np.r_[W[n:0:-1], W[:n + 1]] / tot
    H = np.cumsum(W) - W / 2; H += (1 - H[-1] - H[0]) / 2          # symmetric: H(-f) + H(f) = 1
    return np.arange(-n, n + 1) * df, H[::-1]
def dB(P): return 10 * np.log10(np.maximum(P, 1e-30))
LV = np.arange(-6, -96, -3.)
def cross(f, y): return np.array([f[np.nonzero(y > a)[0][-1]] for a in LV])
Ls = L.copy(); MF = np.array([np.interp(-a, np.maximum.accumulate(-Ls[F > 22044]), F[F > 22044]) for a in LV])
def score(w, full=False, sh=BH4):
    f, H = resp(w); P = np.convolve(H**2, sh, "same") + 10**(fl / 10); y = dB(P); i = np.abs(f) < 58
    d = MF - cross(f[i], y[i]); fc = d.mean(); e = np.sqrt(np.mean((d - fc)**2))
    return ((e, fc), f, H) if full else e
def tuk(r): return np.where(ax < 1 - r, 1, .5 * (1 + np.cos(np.pi * np.clip((ax - 1 + r) / r, 0, 1))))
def planck(r):
    t = np.clip((1 - ax) / r, 1e-9, 1 - 1e-9); return np.where(ax < 1 - r, 1, 1 / (1 + np.exp(np.clip(1 / t - 1 / (1 - t), -700, 700))))
def kais(b): return i0(b * np.sqrt(np.clip(1 - x**2, 0, 1))) / i0(b)
def cosalpha(p): return np.cos(np.pi * x / 2)**p
def bump(r, k):                                     # flat centre 1-r of the half length, taper = running integral of bump k
    m = max(4, int(r * M / 2)); g = k(np.linspace(-1, 1, m)); g = g / g.sum()
    e = np.r_[0, np.cumsum(g)]; e = e[:m]; q = np.ones(M + 1); q[:m] = e; q[M + 1 - m:] = e[::-1]; return q
def rampcos(r, n): return bump(r, lambda t: np.cos(np.pi * t / 2)**n)
def kr(r, b): return bump(r, lambda t: i0(b * np.sqrt(np.clip(1 - t**2, 0, 1))))
def half(r, b):                                     # topic 02's 'Kaiser-half' taper: half a Kaiser window, not its integral
    return np.where(ax < 1 - r, 1, i0(b * np.sqrt(np.clip(1 - ((ax - 1 + r) / r)**2, 0, 1))) / i0(b))
def width(f, H, a): return f[np.nonzero(np.abs(H) > 10**(-a / 20))[0][-1]]
def frac(w, tol): return 100 * np.mean(np.abs(w / w.max() - 1) < tol)
print("%-46s %6s %6s %9s %7s %7s | %5s %5s %5s" % ("window", "HzBH4", "HzBH7", "-6dB Hz", "to-100", "@22050", "=1:16b", "1e-3", "1%"))
def report(name, w):
    (e, fc), f, H = score(w, True); a = 20 * np.log10(np.abs(H) + 1e-30)
    print("%-46s %6.3f %6.3f %9.2f %7.1f %7.1f | %5.1f %5.1f %5.1f" % (name, e, score(w, sh=BH7), fc, width(f, H, 100), np.interp(22050 - fc, f, a), frac(w, 2.**-16), frac(w, 1e-3), frac(w, 1e-2)))
def opt(name, fn, p0s, fmt, lo, hi):
    best = None; lo, hi = np.array(lo), np.array(hi)
    for p0 in p0s:
        r = minimize(lambda p: score(fn(*np.clip(p, lo, hi))) + 5 * np.sum(np.maximum(lo - p, 0) + np.maximum(p - hi, 0)), p0, method="Nelder-Mead", options=dict(xatol=1e-3, fatol=1e-4, maxiter=100))
        if best is None or r.fun < best.fun: best = r
    p = np.clip(best.x, lo, hi); report(name + " " + fmt % tuple(p), fn(*p)); return p
report("rectangle", np.ones(M + 1)); report("Hann (topic 02's match)", tuk(1.))
for r in (.75, .5, .25, .11): report("Tukey r=%.2f" % r, tuk(r))
for b in (10, 14, 20): report("Kaiser beta=%d" % b, kais(b))
z = np.loadtxt(f"{d}/wta_window.csv", delimiter=","); X, A = z[:, 0], z[:, 1]; N = 164000
sw = np.interp((x + 1) / 2 * N, X, np.clip(A, 0, 1), left=0, right=0); sw = (sw + sw[::-1]) / 2
report("forum reconstruction (image-39) stretched to T", sw)
print("--- best member of each family")
opt("Tukey", tuk, [[.5], [.9]], "r=%.3f", [.02], [1]); opt("Planck", planck, [[.5], [.9]], "r=%.3f", [.02], [1]); opt("Kaiser", kais, [[8], [20]], "beta=%.1f", [1], [200])
opt("cos^p", cosalpha, [[2], [5]], "p=%.2f", [.2], [40]); opt("half-Kaiser taper", half, [[.5, 8], [.9, 12]], "r=%.3f beta=%.1f", [.05, .5], [1, 60])
opt("integrated cos^n taper", rampcos, [[.5, 2], [.8, 4], [.95, 8]], "r=%.3f n=%.2f", [.05, .5], [1, 60])
q = opt("integrated Kaiser taper", kr, [[.4, 6], [.7, 10], [.95, 18]], "r=%.3f beta=%.1f", [.05, .5], [1, 80])
print("--- how flat can it be and still match? integrated Kaiser taper, best beta at each flat share")
for r in (.1, .15, .2, .25, .3, .35, .4, .5, .6, .75, 1.):
    r1 = minimize(lambda p: score(kr(r, np.clip(p[0], .5, 80))), [max(3, 14 * r)], method="Nelder-Mead", options=dict(xatol=.02, maxiter=40)); report("flat %3.0f %% beta=%.1f" % (100 - 100 * r, r1.x[0]), kr(r, r1.x[0]))
print("--- narrowest -100 dB width (Hz, bins of 1/T) with a given flat share, integrated Kaiser taper (no fit to the plot)")
for r in (.1, .15, .2, .25, .3, .35, .4, .5, .75, 1.):
    best = min((width(*resp(kr(r, b)), 100), b) for b in np.arange(2, 24, .25)); print("  flat %3.0f %%: %5.1f Hz = %5.1f bins at beta %.2f" % (100 - 100 * r, best[0], best[0] * T, best[1]))
np.savetxt(f"{d}/wta_bestfit.csv", np.c_[x, kr(*q)], fmt="%.6f", delimiter=",")
