#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""measure_src.py: impulse-response measurement of open-source resamplers at 44.1k -> 705.6k (x16) and 44.1k -> 88.2k (x2),
plus an alias test at 96k -> 44.1k. Run: python3 measure_src.py [x16|x2|alias|all] > out.txt

For an integer up-ratio L every converter here is LTI at the output rate, so an input impulse returns the composite
prototype h (all stages, the coefficient interpolation and the arithmetic precision included). Metrics:
  ripple 0-20k (max-min dB), gain at 20k/21k/22.05k, -3 dB point, the first frequency at which the response stays below
  -100 dB, the worst image gain above 22.05k / 24.1k / 26k up to fs_out/2, the impulse span above -140 dB re peak
  (total and before the peak), the peak position (latency) in output samples.
Libraries: system libsoxr, libsamplerate, libspeexdsp (ctypes), ffmpeg's swresample (CLI), r8brain and zita-resampler
(drivers compiled from source: scripts/drivers/*.cpp, binaries in the sources build folder).
"""
import ctypes as C, os, subprocess, sys, tempfile
import numpy as np

BUILD = "build"
LIBDIR = "/usr/lib/x86_64-linux-gnu"

# ---------------------------------------------------------------- converters: each returns the output for input x (float64)
soxr = C.CDLL(f"{LIBDIR}/libsoxr.so.0")
class QS(C.Structure): _fields_ = [("precision", C.c_double), ("phase_response", C.c_double), ("passband_end", C.c_double),
                                   ("stopband_begin", C.c_double), ("e", C.c_void_p), ("flags", C.c_ulong)]
class IOS(C.Structure): _fields_ = [("itype", C.c_int), ("otype", C.c_int), ("scale", C.c_double), ("e", C.c_void_p), ("flags", C.c_ulong)]
class RTS(C.Structure): _fields_ = [("log2_min_dft_size", C.c_uint), ("log2_large_dft_size", C.c_uint), ("coef_size_kbytes", C.c_uint),
                                    ("num_threads", C.c_uint), ("e", C.c_void_p), ("flags", C.c_ulong)]
soxr.soxr_quality_spec.restype = QS; soxr.soxr_quality_spec.argtypes = [C.c_ulong, C.c_ulong]
soxr.soxr_io_spec.restype = IOS; soxr.soxr_io_spec.argtypes = [C.c_int, C.c_int]
soxr.soxr_runtime_spec.restype = RTS; soxr.soxr_runtime_spec.argtypes = [C.c_uint]
soxr.soxr_oneshot.restype = C.c_char_p
soxr.soxr_oneshot.argtypes = [C.c_double, C.c_double, C.c_uint, C.c_void_p, C.c_size_t, C.POINTER(C.c_size_t), C.c_void_p,
                              C.c_size_t, C.POINTER(C.c_size_t), C.POINTER(IOS), C.POINTER(QS), C.POINTER(RTS)]

def run_soxr(x, fi, fo, recipe, flags=0):
    q = soxr.soxr_quality_spec(recipe, flags); io = soxr.soxr_io_spec(1, 1); rt = soxr.soxr_runtime_spec(1)
    olen = int(len(x) * fo / fi) + 16
    y = np.zeros(olen); od = C.c_size_t(); idn = C.c_size_t()
    x = np.ascontiguousarray(x, dtype=np.float64)
    e = soxr.soxr_oneshot(fi, fo, 1, x.ctypes.data, len(x), C.byref(idn), y.ctypes.data, olen, C.byref(od), C.byref(io), C.byref(q), C.byref(rt))
    if e: raise RuntimeError(e)
    return y[:od.value]

lsr = C.CDLL(f"{LIBDIR}/libsamplerate.so.0")
class SRCDATA(C.Structure): _fields_ = [("data_in", C.POINTER(C.c_float)), ("data_out", C.POINTER(C.c_float)), ("input_frames", C.c_long),
                                        ("output_frames", C.c_long), ("input_frames_used", C.c_long), ("output_frames_gen", C.c_long),
                                        ("end_of_input", C.c_int), ("src_ratio", C.c_double)]
lsr.src_simple.argtypes = [C.POINTER(SRCDATA), C.c_int, C.c_int]

def run_lsr(x, fi, fo, conv):
    xi = np.ascontiguousarray(x, dtype=np.float32); olen = int(len(x) * fo / fi) + 16; y = np.zeros(olen, dtype=np.float32)
    d = SRCDATA(xi.ctypes.data_as(C.POINTER(C.c_float)), y.ctypes.data_as(C.POINTER(C.c_float)), len(xi), olen, 0, 0, 1, fo / fi)
    r = lsr.src_simple(C.byref(d), conv, 1)
    if r: raise RuntimeError(f"src_simple {r}")
    return y[:d.output_frames_gen].astype(np.float64)

spx = C.CDLL(f"{LIBDIR}/libspeexdsp.so.1")
spx.speex_resampler_init.restype = C.c_void_p
spx.speex_resampler_init.argtypes = [C.c_uint32, C.c_uint32, C.c_uint32, C.c_int, C.POINTER(C.c_int)]
spx.speex_resampler_process_float.argtypes = [C.c_void_p, C.c_uint32, C.c_void_p, C.POINTER(C.c_uint32), C.c_void_p, C.POINTER(C.c_uint32)]
spx.speex_resampler_destroy.argtypes = [C.c_void_p]

def run_speex(x, fi, fo, q):
    err = C.c_int(); st = spx.speex_resampler_init(1, int(fi), int(fo), q, C.byref(err))
    xi = np.ascontiguousarray(np.concatenate([x, np.zeros(4096)]), dtype=np.float32)
    olen = int(len(xi) * fo / fi) + 16; y = np.zeros(olen, dtype=np.float32)
    il = C.c_uint32(len(xi)); ol = C.c_uint32(olen)
    spx.speex_resampler_process_float(st, 0, xi.ctypes.data, C.byref(il), y.ctypes.data, C.byref(ol))
    spx.speex_resampler_destroy(st)
    return y[:ol.value].astype(np.float64)

def run_bin(args, x_unused=None):
    out = subprocess.run(args, capture_output=True, check=True).stdout
    return np.frombuffer(out, dtype=np.float64).copy()

def run_ffmpeg(x, fi, fo, opts):
    with tempfile.TemporaryDirectory() as d:
        fin, fout = os.path.join(d, "i.raw"), os.path.join(d, "o.raw")
        np.asarray(x, dtype="<f8").tofile(fin)
        af = f"aresample={int(fo)}:internal_sample_fmt=dblp" + (":" + opts if opts else "")
        subprocess.run(["ffmpeg", "-hide_banner", "-loglevel", "error", "-f", "f64le", "-ar", str(int(fi)), "-ac", "1", "-i", fin,
                        "-af", af, "-f", "f64le", "-ac", "1", fout], check=True)
        return np.fromfile(fout, dtype="<f8")

# ---------------------------------------------------------------- analysis
def analyse(y, L, fs_out, name):
    y = np.asarray(y, dtype=np.float64)
    pk = int(np.argmax(np.abs(y)))
    thr = np.abs(y[pk]) * 1e-7                     # -140 dB re peak
    idx = np.nonzero(np.abs(y) > thr)[0]
    a, b = idx[0], idx[-1]
    nz = np.nonzero(y)[0]                          # FFT the whole non-zero response, never a truncated one
    h = y[nz[0]: nz[-1] + 1]
    n = 1 << max(20, int(np.ceil(np.log2(len(h) * 16))))
    n = min(n, 1 << 22)
    H = np.fft.rfft(h, n); f = np.arange(len(H)) * fs_out / n
    mag = np.abs(H); dc = mag[0]
    if dc == 0: return f"{name}: zero output"
    db = 20 * np.log10(np.maximum(mag / dc, 1e-30))
    pb = db[f <= 20000]
    def at(fr): return db[int(round(fr * n / fs_out))]
    m3 = f[np.argmax(db < -3)]
    above = np.nonzero(db >= -100)[0]; f100 = f[above[-1] + 1] if above[-1] + 1 < len(f) else float("nan")
    # first frequency after which it never comes back above -100 dB within the first image band (to 2*fs_in)
    def worst(lo): sel = np.nonzero(f >= lo)[0]; k = sel[np.argmax(db[sel])]; return db[k]
    def worstf(lo): sel = np.nonzero(f >= lo)[0]; k = sel[np.argmax(db[sel])]; return f[k]
    span_ms = (b - a + 1) / fs_out * 1e3; pre_ms = (pk - a) / fs_out * 1e3
    return (f"{name:34s} rip0-20k={pb.max()-pb.min():9.2e}dB g20k={at(20000):8.3f} g21k={at(21000):8.3f} g22.05k={at(22050):8.2f} "
            f"f-3dB={m3:8.0f} worst>22.05k={worst(22050):7.1f} >24.1k={worst(24100):7.1f} >26k={worst(26000):7.1f} "
            f"(@{worstf(24100)/1e3:.1f}k) span={span_ms:7.3f}ms pre={pre_ms:7.3f}ms taps(>-140dB)={b-a+1}")

def impulse(nin, pos):
    x = np.zeros(nin); x[pos] = 1.0; return x

def case_up(fi, fo, nin=8192, pos=4096):
    L = int(round(fo / fi)); x = impulse(nin, pos); res = []
    S = []
    for nm, r in [("LQ", 1), ("MQ", 2), ("HQ", 4), ("VHQ", 6), ("32b", 7)]:
        S.append((f"soxr {nm}", lambda r=r: run_soxr(x, fi, fo, r)))
    S += [("soxr VHQ steep", lambda: run_soxr(x, fi, fo, 6 | 0x40)), ("soxr VHQ minphase", lambda: run_soxr(x, fi, fo, 6 | 0x30)),
          ("soxr VHQ intermediate", lambda: run_soxr(x, fi, fo, 6 | 0x10))]
    for nm, c in [("SINC_BEST", 0), ("SINC_MEDIUM", 1), ("SINC_FASTEST", 2)]:
        S.append((f"libsamplerate {nm}", lambda c=c: run_lsr(x, fi, fo, c)))
    for q in [3, 5, 8, 10]:
        S.append((f"speex q{q}", lambda q=q: run_speex(x, fi, fo, q)))
    S += [("swr default (32,kaiser9,lin)", lambda: run_ffmpeg(x, fi, fo, "")),
          ("swr fs=64 beta=12 cutoff=.97", lambda: run_ffmpeg(x, fi, fo, "filter_size=64:kaiser_beta=12:cutoff=0.97")),
          ("swr->soxr precision=28", lambda: run_ffmpeg(x, fi, fo, "resampler=soxr:precision=28"))]
    for tb, at, ph in [(2, 206.91, 0), (2, 180.15, 0), (2, 136.45, 0), (4, 206.91, 0), (2, 206.91, 1)]:
        S.append((f"r8brain tb={tb} att={at}{' min' if ph else ''}",
                  lambda tb=tb, at=at, ph=ph: run_bin([f"{BUILD}/r8b_ir", str(fi), str(fo), str(tb), str(at), str(ph), str(nin), str(pos)])))
    for hl in [16, 32, 48, 96]:
        S.append((f"zita hlen={hl}", lambda hl=hl: run_bin([f"{BUILD}/zita_ir", str(int(fi)), str(int(fo)), str(hl), str(nin), str(pos)])))
    print(f"\n#### {fi:g} -> {fo:g} (L={L}), impulse at input {pos} of {nin}")
    for nm, fn in S:
        try:
            print(analyse(fn(), L, fo, nm)); sys.stdout.flush()
        except Exception as e:
            print(f"{nm}: ERROR {e}")

# ---------------------------------------------------------------- alias test 96k -> 44.1k
def tone_level(y, fs, f0):
    n = len(y); w = np.kaiser(n, 38.0); Y = np.fft.rfft(y * w); fr = np.arange(len(Y)) * fs / n
    k = int(round(f0 * n / fs)); seg = np.abs(Y[max(0, k - 40): k + 41]).max()
    return 20 * np.log10(seg / (w.sum() / 2) + 1e-30)

def case_alias(fi=96000, fo=44100, A=0.5):
    n = 1 << 17; t = np.arange(n) / fi
    tests = [(1000, 1000), (21000, 21000), (23000, fo - 23000), (25000, fo - 25000), (30000, fo - 30000), (40000, 44100 - 40000)]
    convs = [("soxr VHQ", lambda x: run_soxr(x, fi, fo, 6)), ("soxr HQ", lambda x: run_soxr(x, fi, fo, 4)),
             ("libsamplerate BEST", lambda x: run_lsr(x, fi, fo, 0)), ("speex q10", lambda x: run_speex(x, fi, fo, 10)),
             ("swr default", lambda x: run_ffmpeg(x, fi, fo, ""))]
    print(f"\n#### alias test {fi} -> {fo}: tone amplitude {A}; level of the output component (dB re the tone), Kaiser(38) FFT")
    for nm, fn in convs:
        row = []
        for f_in, f_out in tests:
            x = A * np.sin(2 * np.pi * f_in * t)
            y = fn(x); y = y[4096: 4096 + (1 << 15)]
            row.append(f"{f_in/1000:g}k->{f_out/1000:g}k:{tone_level(y, fo, f_out) - 20*np.log10(A):7.1f}")
        print(f"{nm:20s} " + " ".join(row)); sys.stdout.flush()

if __name__ == "__main__":
    what = sys.argv[1] if len(sys.argv) > 1 else "all"
    if what in ("x16", "all"): case_up(44100.0, 705600.0)
    if what in ("x2", "all"): case_up(44100.0, 88200.0, nin=16384, pos=8192)
    if what in ("alias", "all"): case_alias()
