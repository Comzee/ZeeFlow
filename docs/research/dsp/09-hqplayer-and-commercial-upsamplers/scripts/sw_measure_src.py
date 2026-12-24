#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Measure the system's resampler libraries at 44.1k -> 352.8k (8x) and 44.1k -> 48k.

Computed here (2026-12-21). Uses the installed shared libraries only
(libsoxr.so.0, libsamplerate.so.0) through ctypes, and the ffmpeg / sox command-line tools.

For each configuration:
  * impulse response: one 1.0 sample at input index N0 in zeros -> output h[n]
  * frequency response of h (zero-padded FFT), normalised so DC = 0 dB
  * f(-0.1 dB), f(-3 dB), level at 20 kHz and 22.05 kHz, worst level at or above 24.1 kHz
    (where the first image of a 20 kHz tone lands), and the lowest frequency above which the
    response stays below -100 / -140 dB
  * pre/post ringing span: output samples before/after the peak with |h| > peak * 10^(-120/20),
    given in input-sample periods
  * a 997 Hz sine at -1 dBFS: residual after a least-squares fit of a sine at 997 Hz
    (removes gain and delay), reported as SINAD-like dB (rms residual vs rms signal),
    edges excluded.

usage: python3 sw_measure_src.py [outfile]
"""
import ctypes, ctypes.util, numpy as np, subprocess, tempfile, os, sys

FI = 44100.0
L = 8
FO = FI * L
N_IN = 16384
N0 = 8192


# ---------------------------------------------------------------- libsoxr
class QSpec(ctypes.Structure):
    _fields_ = [("precision", ctypes.c_double), ("phase_response", ctypes.c_double),
                ("passband_end", ctypes.c_double), ("stopband_begin", ctypes.c_double),
                ("e", ctypes.c_void_p), ("flags", ctypes.c_ulong)]


class IOSpec(ctypes.Structure):
    _fields_ = [("itype", ctypes.c_int), ("otype", ctypes.c_int), ("scale", ctypes.c_double),
                ("e", ctypes.c_void_p), ("flags", ctypes.c_ulong)]


soxr = ctypes.CDLL("libsoxr.so.0")
soxr.soxr_quality_spec.restype = QSpec
soxr.soxr_quality_spec.argtypes = [ctypes.c_ulong, ctypes.c_ulong]
soxr.soxr_io_spec.restype = IOSpec
soxr.soxr_io_spec.argtypes = [ctypes.c_int, ctypes.c_int]
soxr.soxr_oneshot.restype = ctypes.c_char_p
soxr.soxr_oneshot.argtypes = [ctypes.c_double, ctypes.c_double, ctypes.c_uint,
                              ctypes.c_void_p, ctypes.c_size_t, ctypes.POINTER(ctypes.c_size_t),
                              ctypes.c_void_p, ctypes.c_size_t, ctypes.POINTER(ctypes.c_size_t),
                              ctypes.POINTER(IOSpec), ctypes.POINTER(QSpec), ctypes.c_void_p]
soxr.soxr_version.restype = ctypes.c_char_p


def run_soxr(x, fi, fo, recipe, flags=0, tweak=None):
    q = soxr.soxr_quality_spec(recipe, flags)
    if tweak:
        for k, v in tweak.items():
            setattr(q, k, v)
    io = soxr.soxr_io_spec(1, 1)  # FLOAT64_I in and out
    x = np.ascontiguousarray(x, dtype=np.float64)
    olen = int(len(x) * fo / fi) + 64
    y = np.zeros(olen)
    idone, odone = ctypes.c_size_t(), ctypes.c_size_t()
    err = soxr.soxr_oneshot(fi, fo, 1, x.ctypes.data, len(x), ctypes.byref(idone),
                            y.ctypes.data, olen, ctypes.byref(odone), ctypes.byref(io),
                            ctypes.byref(q), None)
    if err:
        raise RuntimeError(err)
    return y[:odone.value], q


# ---------------------------------------------------------------- libsamplerate
class SRCData(ctypes.Structure):
    _fields_ = [("data_in", ctypes.POINTER(ctypes.c_float)), ("data_out", ctypes.POINTER(ctypes.c_float)),
                ("input_frames", ctypes.c_long), ("output_frames", ctypes.c_long),
                ("input_frames_used", ctypes.c_long), ("output_frames_gen", ctypes.c_long),
                ("end_of_input", ctypes.c_int), ("src_ratio", ctypes.c_double)]


lsr = ctypes.CDLL("libsamplerate.so.0")
lsr.src_simple.argtypes = [ctypes.POINTER(SRCData), ctypes.c_int, ctypes.c_int]
lsr.src_get_version.restype = ctypes.c_char_p


def run_lsr(x, fi, fo, conv):
    x = np.ascontiguousarray(x, dtype=np.float32)
    olen = int(len(x) * fo / fi) + 64
    y = np.zeros(olen, dtype=np.float32)
    d = SRCData(x.ctypes.data_as(ctypes.POINTER(ctypes.c_float)), y.ctypes.data_as(ctypes.POINTER(ctypes.c_float)),
                len(x), olen, 0, 0, 1, fo / fi)
    e = lsr.src_simple(ctypes.byref(d), conv, 1)
    if e:
        raise RuntimeError(e)
    return y[:d.output_frames_gen].astype(np.float64)


# ---------------------------------------------------------------- ffmpeg / sox CLI
def run_cli(x, fi, fo, kind, opts):
    with tempfile.TemporaryDirectory() as td:
        fin, fout = os.path.join(td, "in.raw"), os.path.join(td, "out.raw")
        np.asarray(x, dtype="<f8").tofile(fin)
        if kind == "ffmpeg":
            cmd = ["ffmpeg", "-v", "error", "-y", "-f", "f64le", "-ar", str(int(fi)), "-ac", "1", "-i", fin,
                   "-af", f"aresample={int(fo)}:{opts}", "-f", "f64le", "-ar", str(int(fo)), fout]
        else:
            cmd = ["sox", "-V1", "-r", str(int(fi)), "-e", "floating-point", "-b", "64", "-c", "1", "-t", "raw", fin,
                   "-e", "floating-point", "-b", "64", "-t", "raw", fout, "rate"] + opts.split() + [str(int(fo))]
        subprocess.run(cmd, check=True)
        return np.fromfile(fout, dtype="<f8")


# ---------------------------------------------------------------- r8brain-free-src (compiled driver r8b_imp.cpp)
R8B = os.environ.get("R8B_IMP", "./r8b_imp")


def run_r8b(x, fi, fo, tb, at, ph):
    kind = "imp" if np.count_nonzero(x) == 1 else "sine"
    r = subprocess.run([R8B, str(fi), str(fo), str(tb), str(at), str(ph), kind], capture_output=True, check=True)
    return np.frombuffer(r.stdout, dtype=np.float64)


# ---------------------------------------------------------------- analysis
def first_cross(f, mag_db, level):
    i = np.where(mag_db < level)[0]
    return f[i[0]] if len(i) else float("nan")


def stays_below(f, mag_db, level):
    above = np.where(mag_db >= level)[0]
    return f[above[-1] + 1] if len(above) and above[-1] + 1 < len(f) else (f[0] if not len(above) else float("nan"))


def analyse(h, fo, fi, ratio):
    nfft = 1 << 21
    H = np.fft.rfft(h, nfft)
    f = np.fft.rfftfreq(nfft, 1 / fo)
    mag = np.abs(H) / ratio
    db = 20 * np.log10(np.maximum(mag, 1e-30))
    db -= db[0]
    nyq_in = min(fi, fo) / 2
    sel = f <= fo / 2
    f, db = f[sel], db[sel]
    pb = f <= 20000
    r = {}
    r["ripple_0_20k_dB"] = db[pb].max() - db[pb].min()
    r["at_20k_dB"] = np.interp(20000, f, db)
    r["f_-0.1dB_Hz"] = first_cross(f, db, -0.1)
    r["f_-3dB_Hz"] = first_cross(f, db, -3.0)
    r["at_nyq_in_dB"] = np.interp(nyq_in, f, db)
    img = f >= (fi - 20000 if fo > fi else 1e9)
    r["worst_ge_24.1k_dB"] = db[img].max() if img.any() else float("nan")
    r["below_-100_from_Hz"] = stays_below(f, db, -100)
    r["below_-140_from_Hz"] = stays_below(f, db, -140)
    pk = int(np.argmax(np.abs(h)))
    thr = np.abs(h[pk]) * 10 ** (-120 / 20)
    idx = np.where(np.abs(h) > thr)[0]
    r["pre_ring_in_periods"] = (pk - idx[0]) / ratio
    r["post_ring_in_periods"] = (idx[-1] - pk) / ratio
    r["peak_index_out"] = pk
    return r


def sine_resid(y, fo, f0=997.0, edge=0.1):
    n = np.arange(len(y))
    a, b = int(len(y) * edge), int(len(y) * (1 - edge))
    t = n[a:b] / fo
    A = np.stack([np.sin(2 * np.pi * f0 * t), np.cos(2 * np.pi * f0 * t), np.ones_like(t)], 1)
    c, *_ = np.linalg.lstsq(A, y[a:b], rcond=None)
    res = y[a:b] - A @ c
    sig = np.sqrt(0.5 * (c[0] ** 2 + c[1] ** 2))
    return 20 * np.log10(sig / np.sqrt(np.mean(res ** 2)))


def main():
    out = open(sys.argv[1], "w") if len(sys.argv) > 1 else sys.stdout
    imp = np.zeros(N_IN); imp[N0] = 1.0
    ns = np.arange(int(FI * 2)); sine = 10 ** (-1 / 20) * np.sin(2 * np.pi * 997 * ns / FI)
    print(f"libsoxr {soxr.soxr_version().decode()}  libsamplerate {lsr.src_get_version().decode()}", file=out)
    print(subprocess.run(["ffmpeg", "-version"], capture_output=True, text=True).stdout.splitlines()[0], file=out)
    print(subprocess.run(["sox", "--version"], capture_output=True, text=True).stdout.strip(), file=out)
    cfgs = []
    names = {0: "QQ", 1: "LQ", 2: "MQ", 3: "16bit", 4: "HQ(20bit)", 5: "24bit", 6: "VHQ(28bit)", 7: "32bit"}
    for rec in range(1, 8):
        cfgs.append((f"soxr {names[rec]} linear", lambda x, fi, fo, rec=rec: run_soxr(x, fi, fo, rec)[0]))
    cfgs.append(("soxr VHQ steep linear", lambda x, fi, fo: run_soxr(x, fi, fo, 6 | 0x40)[0]))
    cfgs.append(("soxr VHQ intermediate", lambda x, fi, fo: run_soxr(x, fi, fo, 6 | 0x10)[0]))
    cfgs.append(("soxr VHQ minimum", lambda x, fi, fo: run_soxr(x, fi, fo, 6 | 0x30)[0]))
    cfgs.append(("soxr 32bit steep linear", lambda x, fi, fo: run_soxr(x, fi, fo, 7 | 0x40)[0]))
    cfgs.append(("soxr VHQ pb=0.91 sb=1.0 (squeezelite-like)",
                 lambda x, fi, fo: run_soxr(x, fi, fo, 6, tweak={"passband_end": 0.91, "stopband_begin": 1.0})[0]))
    cfgs.append(("soxr VHQ pb=0.99 sb=1.0",
                 lambda x, fi, fo: run_soxr(x, fi, fo, 6, tweak={"passband_end": 0.99, "stopband_begin": 1.0})[0]))
    cfgs.append(("soxr VHQ pb=0.95 sb=1.1 (alias-allowing)",
                 lambda x, fi, fo: run_soxr(x, fi, fo, 6, tweak={"passband_end": 0.95, "stopband_begin": 1.1})[0]))
    for c, nm in [(0, "SRC_SINC_BEST"), (1, "SRC_SINC_MEDIUM"), (2, "SRC_SINC_FASTEST"), (4, "SRC_LINEAR")]:
        cfgs.append((f"libsamplerate {nm} (float32)", lambda x, fi, fo, c=c: run_lsr(x, fi, fo, c)))
    for nm, o in [("ffmpeg swr default", "resampler=swr"),
                  ("ffmpeg swr fs=64 ps=10 cutoff=0.97", "resampler=swr:filter_size=64"),
                  ("ffmpeg swr fs=256 ps=12 cutoff=0.99 beta=12", "resampler=swr:filter_size=256:phase_shift=12:cutoff=0.99:kaiser_beta=12"),
                  ("ffmpeg swr bh filter_type", "resampler=swr:filter_type=blackman_nuttall"),
                  ("ffmpeg resampler=soxr precision=28", "resampler=soxr:precision=28"),
                  ("ffmpeg resampler=soxr precision=33 cheby", "resampler=soxr:precision=33:cheby=1")]:
        cfgs.append((nm, lambda x, fi, fo, o=o: run_cli(x, fi, fo, "ffmpeg", o)))
    for nm, o in [("sox rate -v", "-v"), ("sox rate -v -s", "-v -s"), ("sox rate -v -I", "-v -I"),
                  ("sox rate -v -M", "-v -M"), ("sox rate -v -b 90", "-v -b 90"), ("sox rate -v -a", "-v -a")]:
        cfgs.append((nm, lambda x, fi, fo, o=o: run_cli(x, fi, fo, "sox", o)))
    for tb, at, ph, nm in [(2.0, 206.91, 0, "default CDSPResampler"), (2.0, 180.15, 0, "CDSPResampler24"),
                           (2.0, 136.45, 0, "CDSPResampler16"), (0.5, 218, 0, "tb 0.5% 218 dB"),
                           (26.0, 180.15, 0, "tb 26% (74% bw) 180 dB"), (2.0, 206.91, 1, "default, min phase"),
                           (10.0, 120, 0, "tb 10% 120 dB")]:
        cfgs.append((f"r8brain 7.7 {nm}", lambda x, fi, fo, tb=tb, at=at, ph=ph: run_r8b(x, fi, fo, tb, at, ph)))
    only = os.environ.get("ONLY")
    if only:
        cfgs = [c for c in cfgs if c[0].startswith(only)]
    keys = None
    for nm, fn in cfgs:
        try:
            h = fn(imp, FI, FO)
            r = analyse(h, FO, FI, L)
            y = fn(sine, FI, FO)
            r["sine997_resid_dB"] = sine_resid(y, FO)
            y48 = fn(sine, FI, 48000.0)
            r["sine997_44k1to48k_resid_dB"] = sine_resid(y48, 48000.0)
        except Exception as e:
            print(f"{nm}: ERROR {e}", file=out); continue
        if keys is None:
            keys = list(r.keys())
            print("| config | " + " | ".join(keys) + " |", file=out)
            print("|---" * (len(keys) + 1) + "|", file=out)
        print(f"| {nm} | " + " | ".join(f"{r[k]:.4g}" if isinstance(r[k], float) else str(r[k]) for k in keys) + " |", file=out)
        out.flush()


if __name__ == "__main__":
    main()
