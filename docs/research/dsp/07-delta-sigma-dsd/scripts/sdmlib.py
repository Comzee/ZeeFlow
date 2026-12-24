# SPDX-License-Identifier: MIT
"""sdmlib.py - NTF design, simulation and measurement helpers for 07-delta-sigma-dsd (computed here).

The C core (sdmcore.c) is compiled on first use into /tmp/dsd-build/ (never into the git tree).
Conventions: the 1-bit output is +-1; amplitude A = 1 is 100 % modulation; SACD "0 dB" is A = 0.5 (50 %).
Run the scripts that import it with python3 from this folder.
"""
import ctypes, os, subprocess
import numpy as np
from scipy import signal

HERE = os.path.dirname(os.path.abspath(__file__))
BUILD = "/tmp/dsd-build"
SO = os.path.join(BUILD, "sdmcore.so")


def _lib():
    src = os.path.join(HERE, "sdmcore.c")
    if not os.path.exists(SO) or os.path.getmtime(SO) < os.path.getmtime(src):
        os.makedirs(BUILD, exist_ok=True)
        subprocess.check_call(["gcc", "-O2", "-shared", "-fPIC", "-o", SO, src, "-lm"])
    lib = ctypes.CDLL(SO)
    dp = ctypes.POINTER(ctypes.c_double)
    lib.sdm_run.restype = ctypes.c_long
    lib.sdm_run.argtypes = [dp, ctypes.c_int, dp, ctypes.c_long, ctypes.c_int, ctypes.c_int, ctypes.c_double,
                            ctypes.c_double, ctypes.c_int, ctypes.c_uint64, dp, dp, dp]
    lib.pt_run.restype = ctypes.c_long
    lib.pt_run.argtypes = [dp, ctypes.c_int, dp, ctypes.c_long, ctypes.c_int, ctypes.c_double, dp, dp]
    return lib


LIB = _lib()
DSD = {"DSD64": 64 * 44100, "DSD128": 128 * 44100, "DSD256": 256 * 44100, "DSD512": 512 * 44100,
       "DSD1024": 1024 * 44100}


def _p(a):
    return a.ctypes.data_as(ctypes.POINTER(ctypes.c_double))


# ---------------------------------------------------------------- NTF design
def opt_zero_freqs(order, fb):
    """Zero frequencies (Hz, >= 0) minimising in-band noise of a pure-zero NTF over [0, fb] in the small-angle
    approximation: the roots of the Legendre polynomial P_order scaled to fb (Schreier's ds_optzeros table)."""
    r, _ = np.polynomial.legendre.leggauss(order)
    return np.sort(np.abs(r[r >= -1e-12])) * fb


def zeros_from_freqs(freqs, fs):
    z = []
    for f in freqs:
        if f < 1e-9:
            z.append(1.0 + 0j)
        else:
            w = 2 * np.pi * f / fs
            z += [np.exp(1j * w), np.exp(-1j * w)]
    return np.array(z)


def ntf_butter(order, fc, fs, zero_freqs=None):
    """High-pass Butterworth poles (corner fc), NTF zeros at zero_freqs (default all at DC), monic (h0 = 1)."""
    _, p, _ = signal.butter(order, fc / (fs / 2), "high", output="zpk")
    z = np.ones(order, complex) if zero_freqs is None else zeros_from_freqs(zero_freqs, fs)
    assert len(z) == order
    return z, p


def ntf_cheby2(order, fb, fs, rs):
    """Inverse-Chebyshev (type 2) high-pass NTF: equiripple stop band (the signal band 0..fb, rs dB down), monic."""
    z, p, _ = signal.cheby2(order, rs, fb / (fs / 2), "high", output="zpk")
    return z, p


def ntf_resp(z, p, f, fs):
    zz = np.exp(2j * np.pi * np.asarray(f) / fs)
    h = np.ones_like(zz)
    for a in z:
        h *= (zz - a)
    for b in p:
        h /= (zz - b)
    return h


def hinf(z, p, fs, n=1 << 15):
    f = np.linspace(0, fs / 2, n)
    return np.abs(ntf_resp(z, p, f, fs)).max()


def impulse(z, p, n=4096):
    b = np.real(np.poly(z)); a = np.real(np.poly(p))
    x = np.zeros(n); x[0] = 1
    return signal.lfilter(b, a, x)


def butter_for_hinf(order, target, fs, zero_freqs=None, lo=1e3, hi=None):
    """Bisect the Butterworth corner so that max|NTF| = target."""
    hi = hi or 0.45 * fs
    for _ in range(80):
        mid = np.sqrt(lo * hi)
        z, p = ntf_butter(order, mid, fs, zero_freqs)
        if hinf(z, p, fs) > target:
            hi = mid
        else:
            lo = mid
    return ntf_butter(order, lo, fs, zero_freqs) + (lo,)


def cheby2_for_hinf(order, target, fb, fs):
    lo, hi = 1.0, 400.0
    for _ in range(80):
        mid = 0.5 * (lo + hi)
        z, p = ntf_cheby2(order, fb, fs, mid)
        if hinf(z, p, fs) > target:   # more in-band attenuation costs more out-of-band gain
            hi = mid
        else:
            lo = mid
    z, p = ntf_cheby2(order, fb, fs, lo)
    return z, p, lo


def to_sos(z, p):
    """Monic second-order sections (b1, b2, a1, a2), pairing each zero pair with a pole pair."""
    zc = list(np.asarray(z, complex))
    pc = list(np.asarray(p, complex))

    def groups(r):
        out, i = [], 0
        rr = sorted(r, key=lambda c: (abs(c.imag) < 1e-12, -abs(c)))
        cpx = [c for c in rr if abs(c.imag) > 1e-12]
        rea = [c for c in rr if abs(c.imag) <= 1e-12]
        for c in cpx:
            if c.imag > 0:
                out.append([c, np.conj(c)])
        while len(rea) >= 2:
            out.append([rea.pop(0), rea.pop(0)])
        if rea:
            out.append([rea.pop(0)])
        return out

    zg, pg = groups(zc), groups(pc)
    S = max(len(zg), len(pg))
    zg += [[]] * (S - len(zg)); pg += [[]] * (S - len(pg))
    sos = []
    for a, b in zip(zg, pg):
        nb = np.real(np.poly(a)) if a else np.array([1.0])
        na = np.real(np.poly(b)) if b else np.array([1.0])
        nb = np.concatenate([nb, [0, 0, 0]])[:3]
        na = np.concatenate([na, [0, 0, 0]])[:3]
        sos.append([nb[1], nb[2], na[1], na[2]])
    return np.ascontiguousarray(np.array(sos, float))


# ---------------------------------------------------------------- simulation
def run_sdm(sos, u, nlev=2, mode=0, vlim=1e3, dith=0.0, tpdf=False, seed=1, want_v=False):
    u = np.ascontiguousarray(u, float)
    y = np.zeros_like(u)
    st = np.zeros(4)
    v = np.zeros_like(u) if want_v else None
    bad = LIB.sdm_run(_p(sos), len(sos), _p(u), len(u), nlev, mode, vlim, dith, int(tpdf), seed, _p(y), _p(st),
                      _p(v) if want_v else None)
    return (y, bad, st, v) if want_v else (y, bad, st)


def run_pt(sos, u, M, vlim=1e3):
    u = np.ascontiguousarray(u, float)
    y = np.zeros_like(u)
    st = np.zeros(4)
    bad = LIB.pt_run(_p(sos), len(sos), _p(u), len(u), M, vlim, _p(y), _p(st))
    return y, bad, st


def sine(N, fs, f0, amp, coherent=True):
    if coherent:
        f0 = round(f0 * N / fs) * fs / N
        # make the cycle count odd so the tone does not alias onto itself with a harmonic
    n = np.arange(N)
    return amp * np.sin(2 * np.pi * f0 * n / fs), f0


# ---------------------------------------------------------------- measurement
def spectrum(y, fs, beta=38.0):
    """One-sided power per bin, normalised so that a white process of variance s2 reads s2 * (fs/N) per bin,
    i.e. sum over bins in a band = power in that band. Kaiser(beta=38) window: sidelobes far below -250 dB,
    main lobe about +-13 bins."""
    N = len(y)
    w = np.kaiser(N, beta)
    X = np.fft.rfft(y * w)
    P = 2 * np.abs(X) ** 2 / (N * np.sum(w ** 2))
    P[0] /= 2
    f = np.arange(len(P)) * fs / N
    return f, P


def measure(y, fs, f0, band=(20.0, 20000.0), guard=16, nharm=9):
    """Returns dict: signal power, in-band noise (excluding the tone and harmonics), THD, SNR, SINAD (dB)."""
    f, P = spectrum(y, fs)
    df = fs / len(y)
    k0 = int(round(f0 / df))
    inb = (f >= band[0]) & (f <= band[1])
    sig = P[max(k0 - guard, 0):k0 + guard + 1].sum()
    mask = inb.copy()
    mask[max(k0 - guard, 0):k0 + guard + 1] = False
    harm = 0.0
    for h in range(2, nharm + 1):
        kh = h * k0
        if f[min(kh, len(f) - 1)] > band[1]:
            break
        harm += P[kh - guard:kh + guard + 1].sum()
        mask[kh - guard:kh + guard + 1] = False
    nbins = mask.sum()
    noise = P[mask].sum() * inb.sum() / max(nbins, 1)   # scale the excluded bins back in
    db = lambda x: 10 * np.log10(max(x, 1e-300))
    return {"sig_db": db(sig), "noise_db": db(noise), "thd_db": db(harm) - db(sig) if harm > 0 else -999,
            "snr": db(sig) - db(noise), "sinad": db(sig) - db(noise + harm)}


def band_power(y, fs, f1, f2):
    f, P = spectrum(y, fs, beta=20.0)
    m = (f >= f1) & (f < f2)
    return 10 * np.log10(P[m].sum())
