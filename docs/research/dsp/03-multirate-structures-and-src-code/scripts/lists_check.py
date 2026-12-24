#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""lists_check.py: three reports from forums and trackers, checked on the code itself.
 1 libsoxr's 16-bit dither with a 32-bit `unsigned long`: its own rint-clip.h compiled twice (drivers/soxr_dither.c)
 2 libsoxr's variable-rate mode (system library 0.1.3) when the ratio goes above the one given to soxr_create
 3 the -3 dB point of libsamplerate's three shipped tables, and what the design script's line 59 makes of it
Run: python3 lists_check.py > lists_check.out
"""
import ctypes as C, importlib.util, re, subprocess
import numpy as np
sp = importlib.util.spec_from_file_location("m", __file__.replace("lists_check.py", "measure_src.py")); m = importlib.util.module_from_spec(sp); sp.loader.exec_module(m)
db = lambda v: 20 * np.log10(v + 1e-300)
print("1 libsoxr 16-bit dither, 2^18 samples; x87/SSE branch and portable branch")
N = 1 << 18; n = np.arange(N); k = round(1000 / 44100 * N)
def dither(x, b): return np.frombuffer(subprocess.run([f"{m.BUILD}/soxr-dither/d{b}"], input=x.tobytes(), capture_output=True, check=True).stdout, np.int16).astype(float)
for b in ("64", "32", "64p", "32p"):
    c = 0.5 * np.ones(N); e = dither(c, b).reshape(-1, 16); print(f"   unsigned long {b:4s} error power per place in the block of 16, constant input 0.5 LSB: " + " ".join(f"{v:.2f}" for v in e.var(0)))
    for a in (.4, 2.3, 10.3):
        S = np.abs(np.fft.rfft(dither(a * np.sin(2 * np.pi * k * n / N), b))) / (N / 2); fl = np.sqrt(np.median(S[1:] ** 2) / np.log(2))
        print(f"      1 kHz sine, {a:4.1f} LSB peak: level error {db(S[k]/a):+6.2f} dB, harmonics 3 5 7 " + " ".join(f"{db(S[h*k]/S[k]):6.1f}" for h in (3, 5, 7)) + f", noise per bin {db(fl/S[k]):6.1f} dB")
print("2 libsoxr SOXR_VR, 1 kHz sine at 48 kHz, ratio slewed in blocks of 480; largest departure from a smooth sine")
L = m.soxr; L.soxr_create.restype = C.c_void_p; L.soxr_create.argtypes = [C.c_double, C.c_double, C.c_uint, C.c_void_p, C.c_void_p, C.POINTER(m.QS), C.c_void_p]
L.soxr_set_io_ratio.restype = C.c_char_p; L.soxr_set_io_ratio.argtypes = [C.c_void_p, C.c_double, C.c_size_t]; L.soxr_delete.argtypes = [C.c_void_p]
L.soxr_process.restype = C.c_char_p; L.soxr_process.argtypes = [C.c_void_p, C.c_void_p, C.c_size_t, C.POINTER(C.c_size_t), C.c_void_p, C.c_size_t, C.POINTER(C.c_size_t)]
def vr(create, ratios, first):
    q = L.soxr_quality_spec(4, 32); er = C.c_char_p(); s = L.soxr_create(create, 1., 1, C.byref(er), None, C.byref(q), None); assert s, er.value
    x = (.5 * np.sin(2 * np.pi * 1000 * np.arange(480 * (len(ratios) + 60) * 2) / 48000)).astype(np.float32); pos = 0; out = []
    e = L.soxr_set_io_ratio(s, first, 0); assert not e, e
    for r in ratios:
        L.soxr_set_io_ratio(s, r, 480); got = 0
        while got < 480:
            y = np.zeros(480 - got, np.float32); i, o = C.c_size_t(), C.c_size_t(); blk = np.ascontiguousarray(x[pos:pos + 480])
            e = L.soxr_process(s, blk.ctypes.data, len(blk), C.byref(i), y.ctypes.data, len(y), C.byref(o)); assert not e, e
            pos += i.value; got += o.value; out.append(y[:o.value])
    L.soxr_delete(s); return np.concatenate(out)
def clicks(y, ratio=1.):
    w = 2 * np.pi * 1000 / 48000; d = y[2:] - 2 * np.cos(w) * y[1:-1] + y[:-2]; d = np.abs(d[2400:]).astype(float); return db(d.max() / .5), int(np.sum(d > .5 * 10 ** (-60 / 20))), db(np.sqrt(np.mean(d ** 2)) / .5)
T = np.arange(1000)
for lab, r in (("1.0 -> 1.0001 and held", 1 + 1e-4 * np.minimum(T / 200, 1)), ("wandering +-100 ppm about 1", 1 + 1e-4 * np.sin(2 * np.pi * T / 250)), ("1.0 -> 0.9999 and held", 1 - 1e-4 * np.minimum(T / 200, 1)), ("1.0 -> 1.01 and held", 1 + 1e-2 * np.minimum(T / 200, 1))):
    for c in (1., 1.001, 2., 100.):
        p, q, a = clicks(vr(c, r, 1.)); print(f"   ratio {lab:30s} created at {c:7.3f}:1  peak {p:7.1f} dB, rms {a:7.1f} dB, samples above -60 dB: {q}")
print("3 libsamplerate shipped tables: -3 dB point from the coefficients (unit of the header: 2 = Nyquist)")
for nm in ("fastest", "mid_qual", "high_qual"):
    t = open(f"{m.BUILD}/../code/libsamplerate/src/{nm}_coeffs.h").read(); hdr = re.search(r"band width *: *([\d.]+)\s*\n.*half", t).group(1); inc = int(re.search(r"\{\s*(\d+),\s*\{", t).group(1))
    c = np.array([float(v) for v in re.findall(r"-?\d\.\d+e[-+]\d+", t)]); f = np.concatenate([c[:0:-1], c]) / inc
    g = lambda u: abs(np.cos(2 * np.pi * u * np.arange(len(c)) / inc) @ np.r_[c[0], 2 * c[1:]]) / inc
    lo, hi = .2, .55
    for _ in range(50): mid = (lo + hi) / 2; lo, hi = (mid, hi) if g(mid) > g(0.) * 10 ** (-3 / 20) else (lo, mid)
    msg = f"   {nm:10s} header {hdr}, table {4*lo:.4f} = {lo*44.1:.2f} kHz at 44.1 kHz"
    if nm == "fastest":
        M = 400000; S = db(np.abs(np.fft.rfft(f, M)))[:M // 2]; fn = next(i for i in range(1, len(S) - 1) if S[i] < -.8 * 100.3 and S[i-1] > S[i] < S[i+1]); st = S[fn:].max()
        j = next(i for i in range(fn) if S[i] > -3 and S[i + 1] < -3)
        for lab, tg in (("line 59 as published", st), ("line 59 with -3.0", -3.)):
            for q in (j, j - 1): v = q + (tg - S[q]) / (S[q + 1] - S[q]); msg += f"\n      {lab}, bracket {'right' if q == j else 'one bin low, as the script has it'}: {v/M*4*inc:.4f}"
    print(msg)
