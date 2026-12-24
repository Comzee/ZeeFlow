# SPDX-License-Identifier: MIT
"""Minimum-phase FIR construction: every practical method compared on the same targets, and the |H|^2 vs |H|
length question.  Run: python3 minphase_methods.py   (writes minphase_methods.out)

Methods:
  roots   : design G = |H|^2 (linear phase, lifted to be >= 0), find its 2M-2 roots, keep one of each reciprocal
            pair (inside / on the unit circle), rebuild the polynomial.  (Herrmann-Schuessler 1970 route.)
  cep-G   : the same G, but its spectral factor by the real cepstrum of 0.5*log G (Kolmogorov / Hilbert route).
  bauer   : Cholesky factor of the (n x n) Toeplitz autocorrelation matrix of G; last row -> factor (Bauer 1955).
  wilson  : Newton iteration on h * h_rev = r (Wilson 1969; the scheme Orchard-Willson 2003 refine).
  cep-H   : real cepstrum of log|H| of an ordinary linear-phase H of length N, truncated back to N taps
            (scipy minimum_phase(half=False) / SoX lsx_fir_to_phase).
"""
import time
import numpy as np
from scipy.signal import remez, freqz
from scipy.linalg import toeplitz, cholesky, solve


def lp_equiripple(N, fp, fs_, wstop=1.0):
    return remez(N, [0, fp, fs_, 0.5], [1, 0], weight=[1, wstop], fs=1.0, maxiter=200)


def mag_db(h, n=1 << 16):
    w, H = freqz(h, worN=n, fs=1.0)
    return w, 20 * np.log10(np.maximum(np.abs(H), 1e-300))


def spec(h, fp, fs_, n=1 << 16):
    w, d = mag_db(h, n)
    pb = d[w <= fp]
    sb = d[w >= fs_]
    return pb.max() - pb.min(), sb.max()


def design_G(M, fp, fs_, wstop, kaiser=False):
    """Linear-phase G of length 2M-1 lifted so that min over f of G = 0 exactly (double zeros on circle)."""
    if kaiser:
        from scipy.signal import firwin
        N = 2 * M - 1
        A = min(14.36 * (fs_ - fp) * (N - 1) + 7.95, 300.0)
        beta = 0.1102 * (A - 8.7)
        g = firwin(N, (fp + fs_) / 2, window=("kaiser", beta), fs=1.0)
    else:
        g = lp_equiripple(2 * M - 1, fp, fs_, wstop)
    w, H = freqz(g, worN=1 << 16, fs=1.0)
    # zero-phase amplitude: remove the linear phase
    A = np.real(H * np.exp(1j * 2 * np.pi * w * (M - 1)))
    lift = -A.min()
    g = g.copy()
    g[M - 1] += lift * 1.0000001
    g /= (g.sum())  # unit DC
    return g


def fac_roots(g):
    r = np.roots(g)
    inside = r[np.abs(r) < 1 - 1e-9]
    near = r[np.abs(np.abs(r) - 1) <= 1e-9]
    # near-unit-circle roots come in (nearly) double pairs: keep every second by angle
    near = near[np.argsort(np.angle(near))][::2]
    keep = np.concatenate([inside, near])
    h = np.real(np.poly(keep))
    return h / h.sum()


def fac_cep(g, M, nfft):
    G = np.abs(np.fft.fft(g, nfft))
    logH = 0.5 * np.log(np.maximum(G, 1e-30))
    c = np.fft.ifft(logH).real
    u = np.zeros(nfft)
    u[0] = 1
    u[1:nfft // 2] = 2
    u[nfft // 2] = 1
    h = np.fft.ifft(np.exp(np.fft.fft(c * u))).real[:M]
    return h / h.sum()


def fac_bauer(g, M, n):
    r = g[M - 1:]  # autocorrelation lags 0..M-1
    rr = np.zeros(n)
    rr[:M] = r
    T = toeplitz(rr)
    Lc = cholesky(T, lower=True)
    h = Lc[-1, ::-1][:M]
    return h / h.sum()


def fac_wilson(g, M, iters=60):
    r = g[M - 1:]
    h = np.zeros(M)
    h[0] = np.sqrt(r[0])
    h0 = np.zeros(M)
    # start: a safe minimum-phase guess (a short decaying exponential)
    h = np.sqrt(r[0]) * 0.5 ** np.arange(M)
    for it in range(iters):
        # residual: autocorr(h) - r for lags 0..M-1
        ac = np.correlate(h, h, "full")[M - 1:]
        res = ac - r
        if np.max(np.abs(res)) < 1e-15 * r[0]:
            break
        # Jacobian of ac_k = sum_n h_n h_{n+k} w.r.t. h_j: h_{j+k} + h_{j-k}
        J = np.zeros((M, M))
        for k in range(M):
            J[k, :M - k] += h[k:]
            J[k, k:] += h[:M - k]
        h = h - solve(J, res)
        h0 = h
    return h / h.sum(), it


def compare(h, g, fp, fs_):
    """error of |H|^2 against G, and the realised specs"""
    w, Hh = freqz(h, worN=1 << 15, fs=1.0)
    w, Gg = freqz(g, worN=1 << 15, fs=1.0)
    Ga = np.abs(Gg)
    err = np.max(np.abs(np.abs(Hh) ** 2 - Ga)) / Ga.max()
    pr, sb = spec(h, fp, fs_)
    # minimum-phase check: all zeros inside or on circle (only for short)
    return err, pr, sb


def main():
    L = []
    P = L.append
    P("# minphase_methods.py output (computed here)")
    # Normalised to the 2x stage of a 44.1k upsampler: fs = 88.2k, passband 20k, stopband 22.05k
    fs = 88200.0
    fp, fst = 20000 / fs, 22050 / fs
    P(f"\n## A. Spectral-factor methods on G = |H|^2 (fp={fp:.4f}, fs={fst:.4f} cycles/sample)")
    P("M = length of the minimum-phase factor h; G has 2M-1 taps. err = max | |H|^2 - G | / max G")
    for M in (32, 64, 128, 256, 512, 1024):
        g = design_G(M, fp, fst, 10.0, kaiser=True)
        prG, sbG = spec(g, fp, fst)
        P(f"\nM={M}: G stopband {sbG:.1f} dB, G passband ripple {prG:.4f} dB")
        res = {}
        if M <= 512:
            t = time.time()
            try:
                h = fac_roots(g)
                if h.size != M:
                    P(f"  roots : wrong length {h.size} (unit-circle pairing failed)")
                else:
                    e, pr, sb = compare(h, g, fp, fst)
                    P(f"  roots : err {e:.2e}  ripple {pr:.4f} dB  stopband {sb:.1f} dB  ({time.time()-t:.2f} s)")
            except Exception as ex:
                P(f"  roots : failed {ex}")
        for nf in (16 * M, 64 * M, 256 * M, 4096 * M):
            if nf > (1 << 23):
                continue
            t = time.time()
            h = fac_cep(g, M, nf)
            e, pr, sb = compare(h, g, fp, fst)
            P(f"  cep-G nfft={nf//M}xM: err {e:.2e}  ripple {pr:.4f} dB  stopband {sb:.1f} dB  ({time.time()-t:.2f} s)")
        if M <= 256:
            for n in (2 * M, 8 * M, 32 * M):
                if n > 4096:
                    continue
                t = time.time()
                try:
                    h = fac_bauer(g, M, n)
                    e, pr, sb = compare(h, g, fp, fst)
                    P(f"  bauer n={n//M}xM: err {e:.2e}  ripple {pr:.4f} dB  stopband {sb:.1f} dB  ({time.time()-t:.2f} s)")
                except Exception as ex:
                    P(f"  bauer n={n//M}xM: failed ({type(ex).__name__}: Toeplitz matrix not numerically positive definite)")
        if M <= 512:
            t = time.time()
            h, it = fac_wilson(g, M)
            e, pr, sb = compare(h, g, fp, fst)
            P(f"  wilson: {it} Newton steps, err {e:.2e}  ripple {pr:.4f} dB  stopband {sb:.1f} dB  ({time.time()-t:.2f} s)")

    P("\n## B. Lengths: minimum phase through |H|^2 against an ordinary linear-phase design, same specs")
    P("target: passband ripple <= rp dB (peak-to-peak), stopband <= -A dB, fp=0.20, fs=0.25 cycles/sample")
    P("(wider than section A so that remez converges on G; the ratio, not the length, is the result)")
    fpA, fstA = fp, fst
    fp, fst = 0.20, 0.25
    for rp, A in ((0.1, 60), (0.1, 80), (0.01, 80), (0.05, 90), (0.01, 100)):
        dp = (10 ** (rp / 20) - 1) / (10 ** (rp / 20) + 1)
        ds = 10 ** (-A / 20)
        def ok_lin(N):
            try:
                h = lp_equiripple(N, fp, fst, dp / ds)
            except Exception:
                return False
            pr, sb = spec(h, fp, fst)
            return pr <= rp and sb <= -A

        def ok_min(M):
            try:
                g = design_G(M, fp, fst, (4 * dp) / (ds * ds))
            except Exception:
                return False
            h = fac_cep(g, M, 1 << 17)
            pr, sb = spec(h, fp, fst)
            return pr <= rp and sb <= -A

        est = int((A - 7.95) / (14.36 * (fst - fp)))
        Nlin = next((n for n in range(int(est * 0.6) | 1, 4 * est, 2) if ok_lin(n)), None)
        Mmin = next((m for m in range(int(est * 0.3), 4 * est) if ok_min(m)), None)
        ratio = f"{Mmin/Nlin:.3f}" if (Mmin and Nlin) else "n/a (remez did not converge on G: weight 4dp/ds^2 = %.1e)" % (4 * dp / ds ** 2)
        P(f"  rp {rp} dB, A {A} dB: linear-phase N = {Nlin}; min-phase via |H|^2: M = {Mmin}; ratio {ratio}")

    fp, fst = fpA, fstA
    P("\n## C. The |H| route (cepstrum of an ordinary design) and its truncation")
    N = 255
    h = lp_equiripple(N, fp, fst, 100.0)
    pr0, sb0 = spec(h, fp, fst)
    P(f"linear-phase N={N}: ripple {pr0:.4f} dB, stopband {sb0:.1f} dB")
    for nf in (1 << 10, 1 << 12, 1 << 14, 1 << 16, 1 << 20):
        H = np.abs(np.fft.fft(h, nf))
        c = np.fft.ifft(np.log(np.maximum(H, 1e-15))).real
        u = np.zeros(nf); u[0] = 1; u[1:nf // 2] = 2; u[nf // 2] = 1
        hm_full = np.fft.ifft(np.exp(np.fft.fft(c * u))).real
        tail = np.sum(hm_full[N:] ** 2) / np.sum(hm_full ** 2)
        hm = hm_full[:N]
        pr, sb = spec(hm, fp, fst)
        P(f"  nfft={nf} ({nf//N}xN): truncated to N: ripple {pr:.4f} dB stopband {sb:.1f} dB; energy beyond N: {10*np.log10(max(tail,1e-300)):.1f} dB")
    # energy compaction: min phase puts most energy first (partial energy)
    P("  partial energy E(n)/E of linear vs min phase (n in samples): ")
    H = np.abs(np.fft.fft(h, 1 << 18))
    c = np.fft.ifft(np.log(np.maximum(H, 1e-15))).real
    nf = 1 << 18
    u = np.zeros(nf); u[0] = 1; u[1:nf // 2] = 2; u[nf // 2] = 1
    hm = np.fft.ifft(np.exp(np.fft.fft(c * u))).real[:N]
    for n in (2, 5, 10, 20, 50, 127):
        P(f"    n={n}: linear {np.sum(h[:n]**2)/np.sum(h**2):.4f}  min {np.sum(hm[:n]**2)/np.sum(hm**2):.4f}")
    out = "\n".join(L)
    print(out)
    open(__file__.replace(".py", ".out"), "w").write(out + "\n")


if __name__ == "__main__":
    main()
