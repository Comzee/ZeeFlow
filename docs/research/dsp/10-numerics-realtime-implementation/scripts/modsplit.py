# SPDX-License-Identifier: MIT
"""modsplit.py: (1) does a 7th-order 1-bit modulator need binary64, and (2) can one channel's modulator be run
on several cores by cutting the time axis into segments, each started early ("warm-up") from zero state, and
splicing the bitstreams?

Modulator: modsplit.c (NTF = monic 7th-order Butterworth highpass, H_inf = 1.5, error-feedback form, STF = 1).
Rate: DSD256 (11.2896 MHz), 2^23 samples (0.74 s). Input: 0.25-amplitude (-12 dB re the modulator's +-1) sine
at about 1 kHz (bin-centred). Metric: power of y - u (the shaped noise; the input passes with STF = 1) in
20 Hz - 20 kHz, from a Kaiser(beta = 38) windowed FFT, in dB re a full-scale (amplitude 1) sine.

Build the library first:  gcc -O2 -shared -fPIC -ffp-contract=off -o modsplit.so modsplit.c -lm
Run: python3 modsplit.py /path/to/modsplit.so > modsplit.out
"""
import ctypes
import sys

import numpy as np

lib = ctypes.CDLL(sys.argv[1])
for fn in (lib.mod_d, lib.mod_f):
    fn.restype = ctypes.c_double
    fn.argtypes = [ctypes.POINTER(ctypes.c_double), ctypes.POINTER(ctypes.c_double), ctypes.c_long,
                   ctypes.c_double, ctypes.c_uint64]

FS = 11.2896e6
N = 1 << 23
P = lambda a: a.ctypes.data_as(ctypes.POINTER(ctypes.c_double))


def run(fn, u, dith=0.0, seed=1):
    y = np.empty_like(u)
    vm = fn(P(u), P(y), u.size, dith, seed)
    return y, vm


WIN = np.kaiser(N, 38.0)
WN = np.sum(WIN**2)


def inband_db(e, f1=20.0, f2=20000.0):
    E = np.fft.rfft(e * WIN)
    f = np.fft.rfftfreq(N, 1 / FS)
    sel = (f >= f1) & (f <= f2)
    pw = 2 * np.sum(np.abs(E[sel]) ** 2) / (WN * N)  # one-sided power of e in the band
    return 10 * np.log10(pw / 0.5)


def spliced(fn, u, S, W, dith=0.0):
    y = np.empty_like(u)
    for s0 in range(0, N, S):
        a = max(0, s0 - W)
        seg = np.ascontiguousarray(u[a: s0 + S])
        ys, _ = run(fn, seg, dith, seed=s0 + 7)
        y[s0: s0 + S] = ys[s0 - a:]
    return y


QUICK = len(sys.argv) > 2 and sys.argv[2] == "quick"


def main():
    k = round(1000.0 * N / FS)
    u = 0.25 * np.sin(2 * np.pi * k / N * np.arange(N))
    print("# modsplit.py: 7th-order 1-bit modulator at DSD256, 0.25-amplitude sine at %.1f Hz, 2^23 samples" % (k * FS / N))
    print("# in-band (20 Hz-20 kHz) noise of y - u, dB re full-scale sine")
    for dith in (0.0, 0.3):
        print("\n## dither %s" % ("none" if dith == 0 else "uniform, peak %.2f, inside the loop" % (dith / 2)))
        y64, vm = run(lib.mod_d, u, dith)
        ref = inband_db(y64 - u)
        print("binary64, continuous              : %8.1f dB   (max|v| %.2f)" % (ref, vm))
        y32, vm = run(lib.mod_f, u, dith)
        print("binary32, continuous              : %8.1f dB   (max|v| %.2f)" % (inband_db(y32 - u), vm))
        u32 = u.astype(np.float32).astype(np.float64)
        y, _ = run(lib.mod_d, u32, dith)
        print("binary64 loop, input rounded to binary32: %8.1f dB" % inband_db(y - u))
        y64b, _ = run(lib.mod_d, u, dith, seed=99)
        print("binary64, other dither seed       : %8.1f dB" % inband_db(y64b - u))
        if QUICK:
            continue
        for S in (1 << 20, 1 << 18, 1 << 16):
            for W in (0, 256, 4096, 65536):
                y = spliced(lib.mod_d, u, S, W, dith)
                print("binary64, segments %8d (%5.1f ms), warm-up %6d: %8.1f dB  (%+.1f dB)"
                      % (S, S / FS * 1e3, W, inband_db(y - u), inband_db(y - u) - ref))
                sys.stdout.flush()


if __name__ == "__main__":
    main()
