# SPDX-License-Identifier: MIT
"""modblock.py: speed and in-band noise of the block state-space ("look-ahead") form of a single-channel 1-bit
modulator (modblock.c) against the plain loop, at DSD256. Same NTF as modsplit.c / bench_kernels.c.

Build: gcc -O3 -march=x86-64-v3 -ffp-contract=off -shared -fPIC -o modblock.so modblock.c -lm
Run:   python3 modblock.py /path/to/modblock.so > modblock.out
"""
import ctypes
import sys
import time

import numpy as np

lib = ctypes.CDLL(sys.argv[1])
for fn in (lib.mod_plain, lib.mod_block, lib.mod_block8):
    fn.restype = ctypes.c_double
    fn.argtypes = [ctypes.POINTER(ctypes.c_double), ctypes.POINTER(ctypes.c_double), ctypes.c_long]
lib.block_setup.argtypes = [ctypes.c_int]

FS = 11.2896e6
N = 1 << 23
P = lambda a: a.ctypes.data_as(ctypes.POINTER(ctypes.c_double))
WIN = np.kaiser(N, 38.0)
WN = np.sum(WIN**2)


def inband_db(e):
    E = np.fft.rfft(e * WIN)
    f = np.fft.rfftfreq(N, 1 / FS)
    sel = (f >= 20) & (f <= 20000)
    return 10 * np.log10(2 * np.sum(np.abs(E[sel]) ** 2) / (WN * N) / 0.5)


def timed(fn, u):
    y = np.empty_like(u)
    best = 1e9
    for _ in range(3):
        t0 = time.perf_counter()
        vm = fn(P(u), P(y), u.size)
        best = min(best, time.perf_counter() - t0)
    return y, vm, best / u.size * 1e9


def main():
    k = round(1000.0 * N / FS)
    u = 0.25 * np.sin(2 * np.pi * k / N * np.arange(N))
    print("# modblock.py: plain loop vs block state-space form, 7th-order 1-bit, DSD256, 2^23 samples, one thread")
    y, vm, ns = timed(lib.mod_plain, u)
    print(f"plain loop          : {ns:6.2f} ns/sample  in-band {inband_db(y - u):7.1f} dB  max|v| {vm:.2f}")
    y0 = y.copy()
    for Pb in (4, 8, 16, 32):
        lib.block_setup(Pb)
        y, vm, ns = timed(lib.mod_block, u)
        same = np.mean(y == y0)
        first = int(np.argmax(y != y0)) if same < 1 else -1
        print(f"block form, P = {Pb:2d} : {ns:6.2f} ns/sample  in-band {inband_db(y - u):7.1f} dB  max|v| {vm:.2f}  "
              f"bits equal to plain: {100*same:.2f} %, first difference at sample {first}")
        sys.stdout.flush()
    lib.block_setup(8)
    y, vm, ns = timed(lib.mod_block8, u)
    same = np.mean(y == y0)
    print(f"block form, P =  8, unrolled in registers: {ns:6.2f} ns/sample  in-band {inband_db(y - u):7.1f} dB  "
          f"bits equal to plain: {100*same:.2f} %")


if __name__ == "__main__":
    main()
