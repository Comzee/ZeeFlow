# SPDX-License-Identifier: MIT
"""Low-delay ('linear in the passband only') interpolation filters, designed and compared (computed here).
Target: AKM's published 'low-dispersion short delay' specification at 1x: pass 0.418 fs +-0.05 dB, stop 0.582 fs 80 dB,
delay 10/fs with +-0.035/fs of group-delay ripple; and the same idea for a sharp filter (pass 0.4535, stop 0.5465 fs, 100 dB).
Method: complex Chebyshev approximation by Lawson-weighted least squares, x2 stage (rate 2 fs): minimise the weighted maximum of
|H(f) - exp(-j 2 pi f D)| over the passband and |H(f)| over the stopband; the transition band is free, which is where the phase bends.
Also the same length made linear and minimum phase.   Run: python3 low_delay.py
"""
import numpy as np
from scipy.signal import remez
OUT = []
def P(s):
    print(s, flush=True); OUT.append(s)
db = lambda x: 20 * np.log10(np.maximum(np.abs(x), 1e-300))
UP = 16                                       # time resolution for ring and overshoot figures


def design(N, D, fp, fs_, wr, it=150):
    """f in units of the 2x rate; D in samples of it; wr = passband weight / stopband weight"""
    fb = np.concatenate([np.linspace(0, fp, 8 * N // 2), np.linspace(fs_, .5, 8 * N // 2)])
    pb = fb <= fp
    E = np.exp(-2j * np.pi * np.outer(fb, np.arange(N)))
    d = np.where(pb, np.exp(-2j * np.pi * fb * D), 0)
    base = np.where(pb, wr, 1.0); w = np.ones(fb.size) / fb.size
    A = np.vstack([E.real, E.imag]); b = np.concatenate([d.real, d.imag])
    best = None
    for _ in range(it):
        s = np.sqrt(np.concatenate([w, w])) * np.concatenate([base, base])
        h = np.linalg.lstsq(A * s[:, None], b * s, rcond=None)[0]
        e = np.abs(E @ h - d) * base
        m = e.max()
        if best is None or m < best[0]: best = (m, h)
        w = w * e; w /= w.sum()
    return best[1]


def minph(h):
    M = 1 << 18; H = np.abs(np.fft.rfft(h, M)); st = 1e-7
    c = np.fft.irfft(.5 * np.log(H ** 2 + st ** 2), M); c[1:M // 2] *= 2; c[M // 2 + 1:] = 0
    return np.fft.irfft(np.exp(np.fft.rfft(c)), M)[: h.size]


def report(nm, h, fp, fs_):
    M = 1 << 16; H = np.fft.rfft(h, M); f = np.arange(H.size) / M
    pb, sb = f <= fp, f >= fs_
    gd = np.real(np.fft.rfft(h * np.arange(h.size), M) / np.where(np.abs(H) > 1e-12, H, 1))
    y = np.fft.irfft(np.concatenate([H, np.zeros(M * UP // 2 - M // 2)]), M * UP) * UP     # band-limited view of the taps
    y = np.roll(y, 64 * UP); a = np.abs(y); k = int(a.argmax()); us = 1e6 / 88200 / UP
    r = []
    for th in (-40, -60, -80):
        i = np.nonzero(a[: k + h.size * 2 * UP] > a[k] * 10 ** (th / 20))[0]; r.append(f"{(k-i[0])*us/1e3:.2f}/{(i[-1]-k)*us/1e3:.2f}")
    s = np.cumsum(h); s /= s[-1]
    ff = f * 88200
    g = lambda x: gd[np.argmin(np.abs(ff - x))] / 2
    P(f"  {nm:34s} {h.size:4d} taps: ripple {db(H[pb]).max():+.3f}/{db(H[pb]).min():+.3f} dB, stop {db(H[sb]).max():6.1f} dB | delay (1/fs) at 1k {g(1000):6.2f}, 10k {g(10000):6.2f}, 15k {g(15000):6.2f}, 18k {g(18000):6.2f}, "
      f"20k {g(20000):6.2f}; spread to pass edge {(gd[pb].max()-gd[pb].min())/2:.3f} | peak at {(k/UP-64)/2:5.2f}/fs | before/after > -40/-60/-80 dB: {'  '.join(r)} ms | step over {100*(s.max()-1):4.1f} under {-100*s.min():4.1f} %")
    return db(H[sb]).max()


def main():
    P("# low_delay.py output (computed here); 44.1k source, x2 stage at 88.2k; delays in input samples (1/fs = 22.7 us)")
    P("\n## A. AKM 'low dispersion short delay' numbers: pass 18.4 kHz, stop 25.7 kHz, 80 dB, +-0.05 dB, delay 10/fs +-0.035")
    fp, fs_ = .418 / 2, .582 / 2
    hl = remez(41, [0, fp, fs_, .5], [1, 0], weight=[1, 57], maxiter=200); report("linear phase, equiripple", hl, fp, fs_)
    report("  same, minimum phase", minph(hl), fp, fs_)
    for N, D in ((41, 20), (41, 16), (41, 12), (41, 10), (49, 20), (49, 14), (49, 10), (57, 20), (57, 12), (65, 20)):
        report(f"passband-linear, delay {D/2:g}/fs", design(N, D, fp, fs_, 1 / 57), fp, fs_)
    P("\n## B. A sharp 1x filter: pass 20.0 kHz, stop 24.1 kHz, +-0.005 dB class; how the delay can be bought down")
    fp, fs_ = .4535 / 2, .5465 / 2
    hl = remez(103, [0, fp, fs_, .5], [1, 0], weight=[1, 58], maxiter=300); report("linear phase, equiripple", hl, fp, fs_)
    report("  same, minimum phase", minph(hl), fp, fs_)
    for N, D in ((103, 51), (103, 40), (103, 30), (103, 20), (103, 14), (127, 30), (127, 20)):
        report(f"passband-linear, delay {D/2:g}/fs", design(N, D, fp, fs_, 1 / 58, 80), fp, fs_)
    P("\n## C. A 44.1k apodizer: pass 20.0 kHz, stop 22.05 kHz, about 100 dB; the pre-response can never be longer than the delay")
    fp, fs_ = 20000 / 88200, .25
    hl = remez(207, [0, fp, fs_, .5], [1, 0], weight=[1, 58], maxiter=400); report("linear phase, equiripple", hl, fp, fs_)
    report("  same, minimum phase", minph(hl), fp, fs_)
    for N, D in ((207, 60), (207, 40), (255, 60), (255, 40), (255, 24)):
        report(f"passband-linear, delay {D/2:g}/fs", design(N, D, fp, fs_, 1 / 58, 60), fp, fs_)
    open(__file__.replace(".py", ".out"), "w").write("\n".join(OUT) + "\n")


if __name__ == "__main__":
    main()
