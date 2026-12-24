#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""measure_real.py: the REAL libraries that the first version had only rebuilt from their source, on the
same x16 yardstick as measure_src.py, and every library on a ratio with no common factor (44100 -> 47999), where
coefficient interpolation and position arithmetic are really exercised.
Drivers: scripts/drivers/*_run.* (raw f64 stdin -> stdout), built as in drivers/BUILD.md.
Run: python3 measure_real.py x16 | irr | silk | libdsp
"""
import ctypes as C, os, subprocess, sys, tempfile
import numpy as np
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import measure_src as M
B = M.BUILD

def drv(x, *args, env=None):
    e = dict(os.environ); e.update(env or {})
    p = subprocess.run([f"{B}/{args[0]}", *map(str, args[1:])], input=np.asarray(x, "<f8").tobytes(), capture_output=True, env=e)
    if p.returncode: raise RuntimeError(p.stderr.decode()[-200:])
    return np.frombuffer(p.stdout, "<f8").copy()

def rubato(x, fi, fo, prof, prec="f64"):
    with tempfile.TemporaryDirectory() as d:
        a, b = d + "/a", d + "/b"; np.asarray(x, "<f8").tofile(a)
        r = "FftFixedInput" if prof == "fft" else "SincFixedInput"
        p = subprocess.run([f"{B}/rubato_run", a, b, str(int(fi)), str(int(fo)), "-r", r, "-c", "1", "-p", prec],
                           env={**os.environ, "PROFILE": prof}, capture_output=True)
        if p.returncode: raise RuntimeError(p.stderr.decode()[-200:])
        return np.fromfile(b, "<f8")

SSRC = {"lightning": (8, 96, 1, "f"), "fast": (10, 96, 1, "f"), "short": (12, 96, 1, "f"), "standard": (14, 145, 2, "f"),
        "long": (15, 145, 4, "d"), "high": (16, 170, 4, "d"), "insane": (18, 200, 8, "d")}
def ssrc(x, fi, fo, prof, minph=0):
    l, a, g, r = SSRC[prof]; return drv(x, "ssrc_run", int(fi), int(fo), l, a, g, r, minph)

def x16():
    fi, fo = 44100, 705600
    x = M.impulse(8192, 4096); xl = M.impulse(32768, 16384)
    T = [(f"r8brain 7.7 {a} as shipped", lambda a=a: drv(x, "r8b_run", fi, fo, 2, a, 0)) for a in (206.91, 180.15, 136.45)]
    T += [(f"r8brain 7.7 {a} PATCHED", lambda a=a: drv(x, "r8b_run_patched", fi, fo, 2, a, 0)) for a in (206.91, 180.15, 136.45)]
    T += [(f"rubato {p} f64", lambda p=p: rubato(x, fi, fo, p)) for p in ("veryfast", "fast", "balanced", "accurate", "fft")]
    T += [("rubato accurate f32", lambda: rubato(x, fi, fo, "accurate", "f32"))]
    T += [(f"SSRC {p}", lambda p=p: ssrc(xl, fi, fo, p)) for p in SSRC]
    T += [("SSRC insane minphase", lambda: ssrc(xl, fi, fo, "insane", 1))]
    T += [(f"KFR7 {n}", lambda q=q: drv(xl, "kfr_run", fi, fo, q)) for n, q in (("low", 6), ("normal", 8), ("high", 10), ("perfect", 12))]
    T += [(f"PipeWire q{q} {n}", lambda q=q, w=w: drv(x, "pw_run", fi, fo, q, w)) for q, w, n in ((4, 0, "exp (default)"), (10, 0, "exp"), (14, 0, "exp"), (14, 2, "kaiser"))]
    T += [("WebRTC SincResampler", lambda: drv(x, "webrtc_run", fi, fo)), ("speex q1 (PulseAudio default)", lambda: M.run_speex(x, fi, fo, 1))]
    T += [(f"Android {n}", lambda a=a: drv(x, "android_gen", *a)) for n, a in (("DYN_MED s16", (16, 84, 1.03, "s16")), ("DYN_MED float", (16, 84, 1.03, "f32")),
          ("DYN_LOW float", (8, 80, 1.05, "f32")), ("DYN_HIGH float", (32, 98, 1.0, "f32")))]
    T += [("libDSP FFT auto", lambda: drv(xl, "libdsp_run", 16, 0, "fft")), ("libDSP FFT 8192 (Cheb)", lambda: drv(xl, "libdsp_run", 16, 8192, "fft")),
          ("libDSP Rec FFT 1024", lambda: drv(xl, "libdsp_run", 16, 1024, "recfft")), ("libDSP Rec FIR", lambda: drv(xl, "libdsp_run", 16, 1024, "recfir"))]
    for nm, fn in T:
        try:
            y = fn()
            print(M.analyse(y, 16, float(fo), nm))
        except Exception as e: print(nm, "ERROR", e)
        sys.stdout.flush()

def resid(y, fs, f, skip):
    y = y[skip:-skip]; n = np.arange(len(y)); w = 2 * np.pi * f / fs * n
    # t*cos and t*sin columns absorb a constant ratio (frequency) error: a drift, not a distortion; it is reported apart
    t = n / len(y) - .5; A = np.stack([np.cos(w), np.sin(w), np.ones(len(y)), t * np.cos(w), t * np.sin(w)], 1); c, *_ = np.linalg.lstsq(A, y, rcond=None)
    a = np.hypot(c[0], c[1]); phi = (c[0] * c[4] - c[1] * c[3]) / a ** 2          # radians of phase drift over the segment
    ppb = -phi / (2 * np.pi * f * len(y) / fs) * 1e9
    return 20 * np.log10(np.sqrt(np.mean((y - A @ c) ** 2)) / (a / np.sqrt(2)) + 1e-30), 20 * np.log10(a / .5), ppb

def irr(fo=47999):
    fi = 44100; n = np.arange(1 << 16)
    T = [("soxr HQ", lambda x: M.run_soxr(x, fi, fo, 4)), ("soxr VHQ", lambda x: M.run_soxr(x, fi, fo, 6)), ("soxr 32-bit", lambda x: M.run_soxr(x, fi, fo, 7)),
         ("soxr VHQ + HI_PREC_CLOCK", lambda x: M.run_soxr(x, fi, fo, 6, 8)), ("soxr 32-bit + HI_PREC_CLOCK", lambda x: M.run_soxr(x, fi, fo, 7, 8)),
         ("soxr VR engine", lambda x: M.run_soxr(x, fi, fo, 6, 32)),
         ("r8brain default 206.91", lambda x: drv(x, "r8b_run", fi, fo, 2, 206.91, 0)), ("r8brain 180.15", lambda x: drv(x, "r8b_run", fi, fo, 2, 180.15, 0)),
         ("libsamplerate BEST", lambda x: M.run_lsr(x, fi, fo, 0)), ("libsamplerate MEDIUM", lambda x: M.run_lsr(x, fi, fo, 1)),
         ("speex q10", lambda x: M.run_speex(x, fi, fo, 10)), ("speex q3", lambda x: M.run_speex(x, fi, fo, 3)),
         ("swr default", lambda x: M.run_ffmpeg(x, fi, fo, "")), ("swr 256/ps12/b12", lambda x: M.run_ffmpeg(x, fi, fo, "filter_size=256:phase_shift=12:kaiser_beta=12")),
         ("swr default, linear_interp=0", lambda x: M.run_ffmpeg(x, fi, fo, "linear_interp=0:exact_rational=0"))]
    T += [(f"rubato {p} f64", lambda x, p=p: rubato(x, fi, fo, p)) for p in ("veryfast", "fast", "balanced", "accurate")]
    T += [("rubato accurate f32", lambda x: rubato(x, fi, fo, "accurate", "f32")),
          ("PipeWire q4", lambda x: drv(x, "pw_run", fi, fo, 4)), ("PipeWire q14 exp", lambda x: drv(x, "pw_run", fi, fo, 14)), ("WebRTC", lambda x: drv(x, "webrtc_run", fi, fo)),
          ("KFR7 normal (47999 phases)", lambda x: drv(x, "kfr_run", fi, fo, 8))]
    print(f"#### {fi} -> {fo} (coprime): residual after least-squares removal of the tone and of a constant ratio error, dB re the tone (gain in dB)")
    fs = (997.0, 6000.0, 15000.0, 19000.0, 20000.0)
    for nm, fn in T:
        row = []
        for f in fs:
            try:
                y = fn(0.5 * np.sin(2 * np.pi * f / fi * n)); r, g, ppb = resid(y, fo, f, 8192); row.append(f"{f/1e3:6.3f}k {r:7.1f} ({g:+7.3f})")
            except Exception as e: row.append("ERR " + str(e)[:60])
        print(f"{nm:30s} " + " ".join(row) + f"  ratio error {ppb:+.4f} ppb"); sys.stdout.flush()

def silk():
    print("#### Opus SILK silk_resampler, 16-bit: tones at -1 dBFS; gain of the tone and worst other component (dB re tone)")
    for fi, fo, enc in ((8000, 16000, 0), (16000, 48000, 0), (12000, 48000, 0), (48000, 16000, 1), (24000, 16000, 1)):
        n = np.arange(fi // 100 * 400); out = []
        lo = min(fi, fo) / 2
        for frac in (0.05, 0.5, 0.8, 0.9, 0.95):
            f = round(frac * lo / 25) * 25.0
            y = drv(0.89 * np.sin(2 * np.pi * f / fi * n), "silk_run", fi, fo, enc); y = y[4800:-4800]; y = y[: 1 << int(np.log2(len(y)))]
            Y = np.abs(np.fft.rfft(y * np.kaiser(len(y), 20))) ; k = int(round(f * len(y) / fo)); W = np.kaiser(len(y), 20).sum() / 2
            g = 20 * np.log10(Y[k-2:k+3].max() / W / 0.89); Z = Y.copy(); Z[max(0, k-12):k+13] = 0; j = int(np.argmax(Z))
            out.append(f"{f/1e3:.2f}k {g:+6.2f} / {20*np.log10(Z[j]/Y[k-2:k+3].max()):6.1f}@{j*fo/len(y)/1e3:.2f}k")
        if fi > fo:
            for frac in (1.1, 1.3):
                f = frac * lo; y = drv(0.89 * np.sin(2 * np.pi * f / fi * n), "silk_run", fi, fo, enc)[4800:-4800]
                out.append(f"alias of {f/1e3:.2f}k {20*np.log10(np.sqrt(np.mean(y**2))*2**.5/.89+1e-12):6.1f}")
        print(f"{fi}->{fo}: " + " | ".join(out)); sys.stdout.flush()

def libdsp():
    """libDSP 5.0.2's own compiled clFilter (double) against exact linear convolution by its own designed filter."""
    rng = np.random.default_rng(1)
    for L, size in ((2, 0), (16, 0), (2, 1024), (16, 8192)):
        x = rng.standard_normal(1 << 17)
        with tempfile.TemporaryDirectory() as d:
            y = drv(x, "libdsp_run", L, size, "filt", d + "/H"); H = np.fromfile(d + "/H", "<f8")
        N = size or (1024 if L == 2 else 8192); H = H[: N + 2 : 2] + 1j * H[1 : N + 2 : 2]        # the full complex coefficient spectrum
        h = np.roll(np.fft.irfft(H, N), N // 2)
        n = 1 << 19; ref = np.fft.irfft(np.fft.rfft(x, n) * np.fft.rfft(h, n), n)
        # ref delay N/2 ; ols delay lOldSize/2 = 3N/8 behind the block start: find the lag by correlation
        a = y[4 * N: 4 * N + 65536]; best = max(((np.dot(a, ref[4 * N + g: 4 * N + g + 65536]), g) for g in range(-N, N + 1)))[1]
        r = ref[4 * N + best: 4 * N + best + 65536]; e = 10 * np.log10(np.mean((a - r) ** 2) / np.mean(r ** 2))
        F = np.abs(np.fft.rfft(h, 1 << 20)); f = np.arange(len(F)) / (len(F) - 1); sb = 20 * np.log10(F[f >= 1.05 / L].max() / F[0])
        # tones, full scale, in the passband
        tl = []
        for fr in (0.1, 0.5, 0.9):
            t = np.arange(1 << 17); y2 = drv(np.sin(np.pi * fr / L * t), "libdsp_run", L, size, "filt"); tl.append(resid(y2, 2.0, fr / L, 4 * N)[0])
        print(f"libDSP clFilter L={L} N={N} {'Kaiser(auto)' if not size else 'Dolph-Chebyshev'}: stopband from 1.05 corner {sb:7.1f} dB; "
              f"block error on white noise {e:7.1f} dB; tone residual at 0.1/0.5/0.9 of the corner {tl[0]:.1f} {tl[1]:.1f} {tl[2]:.1f} dB (lag {best})"); sys.stdout.flush()

if __name__ == "__main__":
    for k in sys.argv[1:] or ["x16", "irr", "silk", "libdsp"]: globals()[k]()
