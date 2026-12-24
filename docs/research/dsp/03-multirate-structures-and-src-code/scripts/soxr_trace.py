#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""soxr_trace.py LIBSOXR_TRACE.so : print libsoxr's own stage plan for each quality recipe and rate pair.

Needs a libsoxr built with WITH_DEV_TRACE=1 (the stock Ubuntu build has it off). The trace lines come from
lsx_debug() in cr.c/filter.c: the stage plan ">>shr preL/preM arbL/arbM postL/postM", each FIR's length, DFT length,
Fp/Fs/att, the poly-phase table size and the coefficient-interpolation order. Run with SOXR_TRACE=2 for more.
Usage: SOXR_TRACE=1 python3 -I soxr_trace.py /path/libsoxr-trace.so  2> trace.txt
"""
import ctypes as C, os, sys

lib = C.CDLL(sys.argv[1])
class Q(C.Structure): _fields_ = [("precision", C.c_double), ("phase_response", C.c_double), ("passband_end", C.c_double),
                                  ("stopband_begin", C.c_double), ("e", C.c_void_p), ("flags", C.c_ulong)]
class IO(C.Structure): _fields_ = [("itype", C.c_int), ("otype", C.c_int), ("scale", C.c_double), ("e", C.c_void_p), ("flags", C.c_ulong)]
class RT(C.Structure): _fields_ = [("log2_min_dft_size", C.c_uint), ("log2_large_dft_size", C.c_uint), ("coef_size_kbytes", C.c_uint),
                                   ("num_threads", C.c_uint), ("e", C.c_void_p), ("flags", C.c_ulong)]
lib.soxr_quality_spec.restype = Q; lib.soxr_quality_spec.argtypes = [C.c_ulong, C.c_ulong]
lib.soxr_io_spec.restype = IO; lib.soxr_io_spec.argtypes = [C.c_int, C.c_int]
lib.soxr_runtime_spec.restype = RT; lib.soxr_runtime_spec.argtypes = [C.c_uint]
lib.soxr_create.restype = C.c_void_p
lib.soxr_create.argtypes = [C.c_double, C.c_double, C.c_uint, C.POINTER(C.c_char_p), C.POINTER(IO), C.POINTER(Q), C.POINTER(RT)]
lib.soxr_delete.argtypes = [C.c_void_p]
lib.soxr_engine.restype = C.c_char_p; lib.soxr_engine.argtypes = [C.c_void_p]

RECIPES = {"QQ": 0, "LQ": 1, "MQ": 2, "HQ(20b)": 4, "24b": 5, "VHQ(28b)": 6, "32b": 7}
PAIRS = [(44100, 48000), (48000, 44100), (44100, 88200), (44100, 176400), (44100, 352800), (44100, 705600),
         (48000, 768000), (96000, 44100), (192000, 44100), (44100, 768000), (176400, 44100)]

def run(fin, fout, recipe, flags=0, label=None, prec=None, pb=None):
    q = lib.soxr_quality_spec(recipe, flags)
    if prec is not None: q.precision = prec
    if pb is not None: q.passband_end = pb
    io = lib.soxr_io_spec(1, 1)          # float64 in/out
    rt = lib.soxr_runtime_spec(1)
    err = C.c_char_p()
    sys.stderr.write(f"\n=== {fin}->{fout} {label or recipe} precision={q.precision:g} passband_end={q.passband_end:.6f} "
                     f"phase={q.phase_response:g} flags={q.flags:#x}\n"); sys.stderr.flush()
    h = lib.soxr_create(fin, fout, 1, C.byref(err), C.byref(io), C.byref(q), C.byref(rt))
    if not h:
        sys.stderr.write(f"error: {err.value}\n"); return
    sys.stderr.write(f"engine={lib.soxr_engine(h).decode()}\n"); sys.stderr.flush()
    lib.soxr_delete(h)

if __name__ == "__main__":
    for fin, fout in PAIRS:
        for name, r in RECIPES.items():
            run(fin, fout, r, label=name)
    # steep, intermediate and minimum phase on the cases that matter to us
    for fin, fout in [(44100, 705600), (44100, 48000), (96000, 44100)]:
        run(fin, fout, 6 | 0x40, label="VHQ steep (-s)")
        run(fin, fout, 6 | 0x10, label="VHQ intermediate (-I)")
        run(fin, fout, 6 | 0x30, label="VHQ minimum (-M)")
        run(fin, fout, 7 | 0x40, label="32b steep")
