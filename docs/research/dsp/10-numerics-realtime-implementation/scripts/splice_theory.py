# SPDX-License-Identifier: MIT
"""splice_theory.py: what exactly goes wrong when a modulator is cut in time, how far a splice-point search repairs it,
which modulators CAN be cut exactly, and how much of the binary32 penalty is the loop structure's.

Part 1. Loop: y = u + c s + e, s+ = A s + b e. If run B (state sB) replaces run A (state sA) at sample T, then
    y - u = NTF*(eA | eB) - c A^k d,  k = 0, 1, ... after T,  d = sA(T) - sB(T):
  the splice adds one short pulse p_k = -c A^k d (it dies with the NTF's poles, some tens of samples), whose in-band
  energy is the quadratic form d' Q d, Q = (1/pi) int_band g(w)^H g(w) dw, g(w) = c (I - A e^-jw)^-1.
  Checked against the measured in-band noise of spliced streams, then used to pick the best splice point in an overlap.
Part 2. The same NTF as a chain of integrators (CIFF) in binary32, plain and with the first integrators as float pairs.
Part 3. NTF = (1 - z^-1)^L with a multi-bit quantiser that does not clip: e is an L-fold prefix sum modulo 1 LSB, so the
  loop is exactly parallel in time, dither included. Checked bit for bit against the sequential loop.
Run: python3 splice_theory.py /path/to/splice_theory.so > splice_theory.out
"""
import ctypes
import sys
from math import comb

import numpy as np

lib = ctypes.CDLL(sys.argv[1])
D = ctypes.POINTER(ctypes.c_double)
I = ctypes.POINTER(ctypes.c_int64)
P = lambda a: a.ctypes.data_as(D)
PI = lambda a: a.ctypes.data_as(I)
lib.best_splice.restype = ctypes.c_long
lib.ciff_d.restype = lib.ciff_f.restype = ctypes.c_double
FS, N, NS = 11.2896e6, 1 << 22, 8
WIN = np.kaiser(N, 38.0)
WN = np.sum(WIN**2)
F = np.fft.rfftfreq(N, 1 / FS)
SEL = (F >= 20) & (F <= 20000)


def inband_db(e):
    E = np.fft.rfft(e * WIN)
    return 10 * np.log10(2 * np.sum(np.abs(E[SEL]) ** 2) / (WN * N) / 0.5)


def run(u, z=None, states=False):
    y = np.empty_like(u)
    z = np.zeros(NS) if z is None else z.copy()
    st = np.empty((u.size, NS)) if states else None
    lib.run_ef(P(u), P(y), ctypes.c_long(u.size), P(z), P(st) if states else None)
    return y, st, z


def system():
    A = np.zeros((NS, NS))
    for j in range(NS):
        z = np.zeros(NS); z[j] = 1
        lib.lin_update(P(z), ctypes.c_double(0.0)); A[:, j] = z
    c = np.zeros(NS); c[::2] = 1
    return A, c


def main():
    kf = round(1000.0 * N / FS)
    u = 0.25 * np.sin(2 * np.pi * kf / N * np.arange(N))
    A, c = system()
    print("# splice_theory.py: 7th-order 1-bit loop of modsplit.c, DSD256, 0.25-amplitude 1 kHz sine, 2^22 samples")
    print("# pole radii of the NTF: " + " ".join("%.3f" % r for r in sorted(np.abs(np.linalg.eigvals(A)))[-7:]))
    w = np.linspace(2 * np.pi * 20 / FS, 2 * np.pi * 20000 / FS, 401)
    G = np.array([np.linalg.solve((np.eye(NS) - A * np.exp(-1j * x)).T, c.astype(complex)) for x in w])
    dw = np.gradient(w)
    Q = np.real(np.einsum("ki,kj,k->ij", G.conj(), G, dw)) / np.pi
    Q = np.ascontiguousarray((Q + Q.T) / 2)
    y0, stA, _ = run(u, states=True)
    print("continuous: %.1f dB" % inband_db(y0 - u))
    print("\n## Part 1a: plain splice, measured against the pulse formula (warm-up 4096)")
    for S in (1 << 20, 1 << 18, 1 << 16):
        y = np.empty(N); en = 0.0; zend = None
        for s0 in range(0, N, S):
            a = max(0, s0 - 4096)
            ys, st, z = run(u[a:s0 + S].copy(), states=True)
            y[s0:s0 + S] = ys[s0 - a:]
            if s0:
                d = zend - st[s0 - a]; en += d @ Q @ d
            zend = z
        # window power at a splice varies with its position; the prediction uses the window's local weight
        print("segments 2^%d (%2d splices): measured %.1f dB, predicted (unweighted) %.1f dB"
              % (int(np.log2(S)), N // S - 1, inband_db(y - u), 10 * np.log10(en / N / 0.5)))
    print("\n## Part 1b: one splice at mid-file, run B started V samples early, splice point = argmin d'Qd over the V samples")
    print("# predicted in-band noise if there were one splice every 2^20 samples (92.9 ms), mean over 6 positions (best .. worst)")
    for lgV in (0, 8, 12, 16, 18, 20):
        V = 1 << lgV; res = []; meas = []
        for r in range(6):
            t0 = (1 << 20) + r * 333_333
            zs = run(u[t0 - 4096:t0].copy())[2]          # B: 4096 warm-up samples from zero state, then V overlapped samples
            yB, stB, _ = run(u[t0:t0 + V].copy(), z=zs, states=True)
            best = ctypes.c_double()
            k = lib.best_splice(P(stA[t0:t0 + V].copy()), P(stB), ctypes.c_long(V), P(Q), ctypes.byref(best))
            res.append(best.value)
            if lgV >= 12 and r < 2:
                T = t0 + k
                rest = run(u[T:].copy(), z=stB[k])[0]
                y = np.concatenate([y0[:T], rest])
                wt = WIN[T] ** 2 / (WN / N)
                meas.append(inband_db(y - u) - 10 * np.log10(best.value * wt / N / 0.5))
        r = 10 * np.log10(np.array(res) / (1 << 20) / 0.5)
        m10 = 10 * np.log10(np.mean(res) / (1 << 20) / 0.5)
        extra = ("   measured minus predicted for the real spliced stream: " + ", ".join("%+.1f dB" % m for m in meas)) if meas else ""
        print("overlap V = 2^%-2d: %.1f dB (%.1f .. %.1f)%s" % (lgV, m10, r.min(), r.max(), extra))
        sys.stdout.flush()
    ev = np.linalg.eigvalsh(Q)[::-1]
    print("eigenvalues of Q re the largest, dB: " + " ".join("%.0f" % (10 * np.log10(max(x, 1e-300) / ev[0])) for x in ev[:7]))
    del stA

    print("\n## Part 2: the same NTF as a CIFF integrator chain, in-band noise of y - u")
    from mpmath import mp, mpf, polyroots
    mp.prec = 200
    SOS = [(-0.83433764772127927, 0.0), (-1.6941671306887391, 0.72203039936096958),
           (-1.7699277079294824, 0.79903697959644926), (-1.892201937961562, 0.9233222035035481)]
    # D(z) in powers of x = z - 1:  z + a1 = x + (1 + a1);  z^2 + a1 z + a2 = x^2 + (2 + a1) x + (1 + a1 + a2)
    poly = [mpf(1)]
    for i, (a1, a2) in enumerate(SOS):
        f = [mpf(1), 1 + mpf(a1)] if i == 0 else [mpf(1), 2 + mpf(a1), 1 + mpf(a1) + mpf(a2)]
        new = [mpf(0)] * (len(poly) + len(f) - 1)
        for p, x in enumerate(poly):
            for q, yv in enumerate(f):
                new[p + q] += x * yv
        poly = new
    a = np.array([float(x) for x in poly[1:]])
    print("a_1..a_7 = " + " ".join("%.4g" % x for x in a))
    y = np.empty(N)
    vm = lib.ciff_d(P(u), P(y), ctypes.c_long(N), P(a))
    print("CIFF binary64                               : %7.1f dB  max|v| %.2f" % (inband_db(y - u), vm))
    for nd, pi_, name in ((0, 0, "CIFF binary32"), (0, 1, "CIFF binary32, input as a float pair"),
                          (1, 1, "  + 1st integrator float-float"), (2, 1, "  + first 2 float-float"),
                          (3, 1, "  + first 3 float-float"), (4, 1, "  + first 4 float-float"), (7, 1, "  + all 7 float-float")):
        vm = lib.ciff_f(P(u), P(y), ctypes.c_long(N), P(a), nd, pi_)
        print("%-44s: %7.1f dB  max|v| %.2f" % (name, inband_db(y - u), vm))
        sys.stdout.flush()

    print("\n## Part 3: NTF = (1 - z^-1)^L, 24-bit output, input with F = 24 fractional bits, TPDF dither: prefix sums mod 1 LSB")
    rng = np.random.default_rng(5)
    n, Fb = 1 << 20, 24
    t = np.arange(n)
    x = np.round(0.5 * np.sin(2 * np.pi * 997 / 705600 * t) * 2.0 ** (23 + Fb)).astype(np.int64)
    for L in (1, 2, 5, 9):
        cf = np.array([(-1) ** i * comb(L, i) for i in range(16)], dtype=np.int64)
        for dith in (0, 1):
            d = (rng.integers(-(1 << (Fb - 1)), 1 << (Fb - 1), n) + rng.integers(-(1 << (Fb - 1)), 1 << (Fb - 1), n)) * dith
            ys = np.empty(n, dtype=np.int64)
            lib.ef_int(PI(x), PI(d), PI(ys), ctypes.c_long(n), L, Fb, PI(cf))
            r = x.astype(np.uint64)
            for _ in range(L):
                r = np.cumsum(r, dtype=np.uint64)          # parallel prefix sum; wraps mod 2^64, a multiple of 2^F
            r = (np.uint64(0) - r) & np.uint64((1 << Fb) - 1)  # residue of e modulo 1 LSB
            lo = d - (1 << (Fb - 1))                         # e lies in (d - LSB/2, d + LSB/2]
            e = lo + 1 + ((r.astype(np.int64) - lo - 1) & ((1 << Fb) - 1))
            w = x.copy()
            for i in range(1, L + 1):
                w[i:] += cf[i] * e[:-i]
            yp = (w + e) >> Fb
            print("L = %d, dither %s: outputs that differ from the sequential loop: %d of %d" % (L, "TPDF" if dith else "none", np.sum(yp != ys), n))


if __name__ == "__main__":
    main()
