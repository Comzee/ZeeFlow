# SPDX-License-Identifier: MIT
"""timesplit.py: can one channel's 1-bit modulator be cut in time after all?

modsplit.py cut the stream into segments started from the zero state and found 122-142 dB of extra in-band noise whatever the
warm-up. splice_theory.py shows why no choice of splice point helps: in integrator coordinates x_1 = sum(u - y), and y is +-1, so
the difference of two runs' states changes only by even integers: its fractional part is fixed for ever by the input and the
starting states. But that part is computable: modulo 2, x_i(k) is the i-fold prefix sum of u + 1, which needs no modulator
and is itself parallel. So start each segment in the RIGHT RESIDUE CLASS: x_i(t0) = that residue in [-1, 1). The state differences are
then even integers, the low integrators' differences (the ones that matter in band) hit exactly zero within a short overlap, and the
splice is made there.

Modulator: NTF = monic Butterworth highpass of order m with H_inf = 1.5, CIFF, integer states with F = 34 fractional bits.
Input 0.25-amplitude 1 kHz sine on the 2^-34 grid, DSD256 unless stated, 2^22 samples; in-band = y - u, 20 Hz-20 kHz, dB re full-scale sine.
Run: python3 timesplit.py /path/to/timesplit.so > timesplit.out
"""
import ctypes
import sys

import numpy as np
from mpmath import mp, mpc, mpf, tan, pi as mpi, polyroots, re as mre

lib = ctypes.CDLL(sys.argv[1])
lib.run.restype = ctypes.c_double
lib.overlap.restype = ctypes.c_long
Pt = lambda a: a.ctypes.data_as(ctypes.c_void_p)
cl, ci, cd = ctypes.c_long, ctypes.c_int, ctypes.c_double
N, F = 1 << 22, 34
WIN = np.kaiser(N, 38.0); WN = np.sum(WIN**2)
mp.prec = 200


def design(m, hinf=1.5):
    """monic Butterworth highpass NTF with peak gain hinf (reached at z = -1): returns a_i of 1/(1 + sum a_i/(z-1)^i)"""
    def poles(wc):
        t = tan(wc / 2); out = []
        for k in range(m):
            th = mpi * (2 * k + m + 1) / (2 * m)
            s = t * mpc(mp.cos(th), mp.sin(th))        # low-pass prototype scaled; the high-pass has the same Butterworth pole circle
            out.append((1 + s) / (1 - s))
        return out
    def peak(wc):
        g = mpf(1)
        for p in poles(wc): g *= 2 / abs(-1 - p)
        return g
    lo, hi = mpf('1e-6'), mpf(2)
    for _ in range(150):
        mid = (lo + hi) / 2
        if peak(mid) < hinf: lo = mid
        else: hi = mid
    poly = [mpc(1)]
    for p in poles(lo):                                 # prod (w + (1 - p)), w = z - 1
        new = [mpc(0)] * (len(poly) + 1)
        for i, c in enumerate(poly): new[i] += c; new[i + 1] += c * (1 - p)
        poly = new
    return np.array([float(mre(c)) for c in poly[1:]])


def weight(a, fs):
    """upper-triangular R with |R d|^2 = (1/pi) int_band |response of y - u to a state difference d|^2 dw"""
    m = a.size; w = np.linspace(2 * np.pi * 20 / fs, 2 * np.pi * 20000 / fs, 401); x = np.expm1(1j * w); z = np.exp(1j * w)
    den = x**m + sum(a[i] * x ** (m - 1 - i) for i in range(m))
    G = np.array([z * sum(a[i] * x ** (m - 1 - i + j) for i in range(j, m)) / den for j in range(m)]).T
    G = G * np.sqrt(np.gradient(w) / np.pi)[:, None]
    M = np.vstack([G.real, G.imag]); s = np.linalg.norm(M, axis=0)
    return np.ascontiguousarray(np.linalg.qr(M / s)[1] * s)


def inband(y, u, fs):
    e = y - u; E = np.fft.rfft(e * WIN); f = np.fft.rfftfreq(N, 1 / fs); sel = (f >= 20) & (f <= 20000)
    return 10 * np.log10(2 * np.sum(np.abs(E[sel]) ** 2) / (WN * N) / 0.5)


def split(u, a, R, S, V, W, amp, residue=True):
    """segments of S samples; run i+1 starts W samples before the segment boundary, the search uses V samples after it"""
    m = a.size; y = np.empty(N, dtype=np.int8); xa = np.zeros(m, dtype=np.int64); pos = 0; merged = 0; qs = []
    r = np.zeros(m, dtype=np.uint64); rpos = 0; cuts = 0
    for T in range(S, N, S):
        lib.run(Pt(u), Pt(y), cl(pos), cl(T - pos), Pt(xa), Pt(a), ci(m), ci(F), cd(amp))
        t0 = T - W
        lib.residues(Pt(u), cl(rpos), cl(t0 - rpos), Pt(r), ci(m), ci(F)); rpos = t0
        two = np.uint64((2 << F) - 1)
        xb = (r & two).astype(np.int64); xb = np.where(xb >= (1 << F), xb - (2 << F), xb) if residue else np.zeros(m, dtype=np.int64)
        lib.run(Pt(u), None, cl(t0), cl(W), Pt(xb), Pt(a), ci(m), ci(F), cd(amp))
        ya, yb = np.empty(max(V, 1), dtype=np.int8), np.empty(max(V, 1), dtype=np.int8); best, mg = cd(), cl()
        k = lib.overlap(Pt(u), cl(T), cl(V), Pt(xa), Pt(xb), Pt(a), ci(m), ci(F), cd(amp), Pt(R), Pt(ya), Pt(yb), ctypes.byref(best), ctypes.byref(mg))
        y[T:T + k] = ya[:k]; y[T + k:T + V] = yb[k:V]
        xa, pos = xb, T + V; merged += mg.value >= 0; qs.append(best.value); cuts += 1
    lib.run(Pt(u), Pt(y), cl(pos), cl(N - pos), Pt(xa), Pt(a), ci(m), ci(F), cd(amp))
    return y, merged, cuts, qs


def main():
    print("# timesplit.py: one channel cut into segments, each started in the residue class that the input fixes, spliced at the best point of the overlap")
    for m, fs, name in ((7, 11.2896e6, "DSD256"), (7, 45.1584e6, "DSD1024"), (5, 11.2896e6, "DSD256"), (3, 11.2896e6, "DSD256"), (2, 11.2896e6, "DSD256")):
        a = design(m); R = weight(a, fs); kf = round(1000.0 * N / fs)
        u = np.round(0.25 * np.sin(2 * np.pi * kf / N * np.arange(N)) * 2.0**F).astype(np.int64); uf = u / 2.0**F
        for amp in ((0.0, 0.3) if m == 7 and name == "DSD256" else (0.0,)):
            y = np.empty(N, dtype=np.int8); x = np.zeros(m, dtype=np.int64)
            mx = lib.run(Pt(u), Pt(y), cl(0), cl(N), Pt(x), Pt(a), ci(m), ci(F), cd(amp))
            ref = inband(y, uf, fs)
            print("\n## order %d, %s, %s: continuous %.1f dB  (largest |x_%d| %.3g, limit %.3g)" % (m, name, "RPDF +-0.15 in the loop" if amp else "no dither", ref, m, mx, 2.0 ** (63 - F)))
            S = 1 << 18
            ys, mg, nc, qs = split(u, a, R, S, 0, 4096, amp, residue=False)
            print("zero-state starts, no search                : %7.1f dB" % inband(ys, uf, fs))
            ys, mg, nc, qs = split(u, a, R, S, 1 << 16, 4096, amp, residue=False)
            print("zero-state starts, search over 2^16         : %7.1f dB" % inband(ys, uf, fs))
            for lg in (0, 8, 10, 12, 14, 16, 17):
                V = (1 << lg) if lg else 0
                ys, mg, nc, qs = split(u, a, R, S, V, 4096, amp)
                pr = 10 * np.log10(max(np.sum(qs), 1e-300) / N / 0.5)
                print("residue starts, search over V = %7d      : %7.1f dB   splice error alone %7.1f dB   exact merges %d of %d   overhead %.1f %%"
                      % (V, inband(ys, uf, fs), pr, mg, nc, 100 * (V + 4096) / S))
                sys.stdout.flush()


def inputs():
    """the same splice for other signals and segment lengths; "naive cut" (zero-state starts) is the control"""
    fs, m = 11.2896e6, 7; a = design(m); R = weight(a, fs); n = np.arange(N); rng = np.random.default_rng(3)
    sp = np.zeros(N // 2 + 1, complex); f = np.fft.rfftfreq(N, 1 / fs); sel = (f >= 20) & (f <= 20000)
    sp[sel] = (rng.normal(size=sel.sum()) + 1j * rng.normal(size=sel.sum())) / np.sqrt(f[sel])
    pink = np.fft.irfft(sp, N); pink *= 0.35 / np.max(np.abs(pink))
    k = lambda hz: round(hz * N / fs)
    sigs = (("silence", np.zeros(N)), ("DC 0.1", np.full(N, 0.1)), ("1 kHz at -60 dBFS", 1e-3 * np.sin(2 * np.pi * k(1000) / N * n)),
            ("19 + 20 kHz, 0.15 each", 0.15 * (np.sin(2 * np.pi * k(19000) / N * n) + np.sin(2 * np.pi * k(20000) / N * n))),
            ("pink noise, 20 Hz-20 kHz, peak 0.35", pink))
    print("# timesplit.py inputs: order 7, DSD256, RPDF +-0.15 in the loop, residue starts, warm-up 4096; in-band noise of y - u")
    print("# %-38s %11s %11s | %s" % ("input", "continuous", "naive cut", "  ".join("S=2^%d V=2^%d" % c for c in ((18, 14), (18, 16), (20, 16), (20, 18)))))
    for name, v in sigs:
        u = np.round(v * 2.0**F).astype(np.int64); uf = u / 2.0**F
        y = np.empty(N, dtype=np.int8); x = np.zeros(m, dtype=np.int64)
        lib.run(Pt(u), Pt(y), cl(0), cl(N), Pt(x), Pt(a), ci(m), ci(F), cd(0.3)); ref = inband(y, uf, fs)
        nv = inband(split(u, a, R, 1 << 18, 0, 4096, 0.3, residue=False)[0], uf, fs)
        r = [inband(split(u, a, R, 1 << s, 1 << v2, 4096, 0.3)[0], uf, fs) for s, v2 in ((18, 14), (18, 16), (20, 16), (20, 18))]
        print("  %-38s %11.1f %11.1f | %s" % (name, ref, nv, "  ".join("%13.1f" % q for q in r))); sys.stdout.flush()


if __name__ == "__main__":
    inputs() if len(sys.argv) > 2 and sys.argv[2] == "inputs" else main()
